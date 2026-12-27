import AppKit
import Combine

// What a person can do with an install on this Mac, wherever its menu opens.
enum LocalCommand: Hashable {
    case start, stop, restart
    case update(String)
    case whatsNew(String)
    case showLogs, copyAPIAddress, showInFinder, delete

    var title: String {
        switch self {
        case .start: String(localized: "Start")
        case .stop: String(localized: "Stop")
        case .restart: String(localized: "Restart")
        case .update(let version): String(localized: "Update to \(version)")
        case .whatsNew(let version): String(localized: "What’s New in \(version)")
        case .showLogs: String(localized: "Show Logs")
        case .copyAPIAddress: String(localized: "Copy API Address")
        case .showInFinder: String(localized: "Show in Finder")
        case .delete: String(localized: "Delete…")
        }
    }
}

struct LocalStatus: Equatable {
    enum Mark: Equatable { case running, busy, stopped }

    var mark: Mark
    var text: String
}

// Joins the installs on this Mac with the app's instances: finds the ones that are there, and says what the window shows for one.
@MainActor
final class LocalInstances {
    enum Place: Equatable {
        case setUp
        case install(UUID)
        case console(UUID, SetupLink?)
    }

    let host: LocalHost
    let setup: SetupModel
    var show: (Place) -> Void = { _ in }
    // The instance the window shows, and whether it shows the page that sets one up.
    var shown: () -> UUID? = { nil }
    var showsSetup: () -> Bool = { false }
    var forget: (Instance) -> Void = { _ in }
    var showLogs: (Instance) -> Void = { _ in }
    var confirmDelete: (Instance) -> Void = { _ in }
    var openURL: (URL) -> Void = { NSWorkspace.shared.open($0) }
    var pasteboard = NSPasteboard.general
    private let store: InstanceStore
    // Until the new install's page opens; nothing else keeps them.
    private var links: [InstallName: SetupLink] = [:]
    private var subscription: AnyCancellable?

    init(store: InstanceStore, host: LocalHost) {
        self.store = store
        self.host = host
        setup = SetupModel(host: host)
        host.began = { [weak self] work in self?.began(work) }
        host.finished = { [weak self] work, result in self?.finished(work, result) }
        host.stopped = { [weak self] work in self?.stopped(work) }
        subscription = host.$installs.dropFirst().sink { [weak self] installs in self?.join(installs) }
    }

    private func join(_ installs: [LocalInstall]) {
        for install in installs where host.works[install.name]?.kind != .setUp {
            store.join(install.name, at: install.url)
        }
        let names = Set(installs.map(\.name))
        for instance in store.instances {
            if let name = instance.install, !names.contains(name), host.works[name] == nil { store.leave(instance.id) }
        }
    }

    func place(for id: UUID, starting: Bool) -> Place {
        guard let name = store[id]?.install else { return .console(id, nil) }
        if host.works[name] != nil || host.troubles[name] != nil { return .install(id) }
        guard let install = host[name], !install.state.answers else { return .console(id, links.removeValue(forKey: name)) }
        if starting { host.start(name) }
        return .install(id)
    }

    // A console that can't be reached may belong to an install that was stopped somewhere else.
    func reconsider(_ id: UUID) async {
        guard store[id]?.install != nil else { return }
        await host.look()
        guard shown() == id else { return }
        let place = place(for: id, starting: false)
        if case .install = place { show(place) }
    }

    private func began(_ work: LocalWork) {
        guard work.kind != .setUp, let instance = store.instance(of: work.name), shown() == instance.id else { return }
        show(.install(instance.id))
    }

    private func finished(_ work: LocalWork, _ result: LocalResult) {
        if work.kind == .setUp, let url = result.url { store.join(work.name, at: url) }
        guard let instance = store.instance(of: work.name) else { return }
        links[work.name] = result.setup
        switch work.kind {
        case .setUp:
            guard showsSetup(), setup.current == work.name else { return }
            setup.finish()
            show(.console(instance.id, links.removeValue(forKey: work.name)))
        case .remove:
            forget(instance)
        case .stop:
            if shown() == instance.id { show(.install(instance.id)) }
        case .start, .restart, .update:
            if shown() == instance.id { show(.console(instance.id, links.removeValue(forKey: work.name))) }
        }
    }

    // Someone cancelled it: the window goes back to what is there now.
    private func stopped(_ work: LocalWork) {
        if work.kind == .setUp { return setup.wasStopped() }
        guard let instance = store.instance(of: work.name), shown() == instance.id else { return }
        show(place(for: instance.id, starting: false))
    }

    func status(of name: InstallName) -> LocalStatus {
        if let work = host.works[name] {
            let text = switch work.kind {
            case .setUp: String(localized: "Setting up…")
            case .start: String(localized: "Starting…")
            case .stop: String(localized: "Stopping…")
            case .restart: String(localized: "Restarting…")
            case .update: String(localized: "Updating…")
            case .remove: String(localized: "Deleting…")
            }
            return LocalStatus(mark: .busy, text: text)
        }
        guard let install = host[name] else { return LocalStatus(mark: .stopped, text: String(localized: "Stopped")) }
        switch install.state {
        case .running:
            return LocalStatus(mark: .running, text: install.update == nil ? String(localized: "Running") : String(localized: "Running, update available"))
        case .degraded: return LocalStatus(mark: .running, text: String(localized: "Partly running"))
        case .starting: return LocalStatus(mark: .busy, text: String(localized: "Starting…"))
        case .stopped, .unknown: return LocalStatus(mark: .stopped, text: String(localized: "Stopped"))
        }
    }

    // In groups, as a menu parts them. While something is under way only what can't get in its way is offered.
    func commands(for instance: Instance) -> [[LocalCommand]] {
        guard let name = instance.install, let install = host[name] else { return [] }
        let looks: [LocalCommand] = [.showLogs, .copyAPIAddress, .showInFinder]
        guard host.works[name] == nil else { return [looks] }
        var runs: [LocalCommand] = install.state.answers || install.state == .starting ? [.stop, .restart] : [.start]
        if let version = install.update { runs += [.update(version), .whatsNew(version)] }
        return [runs, looks, [.delete]]
    }

    func perform(_ command: LocalCommand, on instance: Instance) {
        guard let name = instance.install else { return }
        switch command {
        case .start: host.start(name)
        case .stop: host.stop(name)
        case .restart: host.restart(name)
        case .update: host.update(name)
        case .whatsNew(let version): openURL(Self.notes(of: version))
        case .showLogs: showLogs(instance)
        case .copyAPIAddress: copy(instance.url.appending(path: "v1").absoluteString)
        case .showInFinder: host.reveal(name)
        case .delete: confirmDelete(instance)
        }
    }

    func copy(_ text: String) {
        pasteboard.clearContents()
        pasteboard.setString(text, forType: .string)
    }

    private static let releases = URL(link: "https://github.com/logicplanes/kaeso/releases/tag")

    private static func notes(of version: String) -> URL { releases.appending(path: "v\(version)") }
}
