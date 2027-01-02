import AppKit
import Combine

// What a person can do with an install on this Mac, wherever its menu opens.
enum LocalCommand: Hashable {
    case start, stop, restart
    case update(String)
    case whatsNew(String)
    case updateAutomatically
    case reachServers(LocalInstall.Servers, restarts: Bool)
    case showLogs, copyAPIAddress, showInFinder, delete

    var title: String {
        switch self {
        case .start: String(localized: "Start")
        case .stop: String(localized: "Stop")
        case .restart: String(localized: "Restart")
        case .update(let version): String(localized: "Update to \(version)")
        case .whatsNew(let version): String(localized: "What’s New in \(version)")
        case .updateAutomatically: String(localized: "Install Updates Automatically")
        case .reachServers: String(localized: "Reach Servers on This Mac")
        case .showLogs: String(localized: "Show Logs")
        case .copyAPIAddress: String(localized: "Copy API Address")
        case .showInFinder: String(localized: "Show in Finder")
        case .delete: String(localized: "Delete…")
        }
    }

    // What a person has to know before they choose it.
    var remark: String? {
        switch self {
        case .reachServers(.byHand, _): String(localized: "Set by hand in compose.override.yaml, in its folder. Change it there.")
        case .updateAutomatically, .reachServers(_, restarts: true): String(localized: "Kaeso restarts for this, and running requests end.")
        default: nil
        }
    }

    var canBeChosen: Bool {
        if case .reachServers(.byHand, _) = self { false } else { true }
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
    var notices: LocalNotices?
    var show: (Place) -> Void = { _ in }
    // The instance the window shows, and whether it shows the page that sets one up.
    var shown: () -> UUID? = { nil }
    var showsSetup: () -> Bool = { false }
    // The install whose own page stands in the window, with no console on its way.
    var halted: () -> UUID? = { nil }
    var forget: (Instance) -> Void = { _ in }
    var showLogs: (Instance) -> Void = { _ in }
    var confirmDelete: (Instance, @escaping @MainActor () -> Void) -> Void = { _, _ in }
    var confirmServers: (Instance, _ restarts: Bool, @escaping @MainActor () -> Void) -> Void = { _, _, _ in }
    // The install someone agreed to delete isn't the one that is there now.
    var nothingDeleted: (Instance) -> Void = { _ in }
    var openURL: (URL) -> Void = { NSWorkspace.shared.open($0) }
    var pasteboard = NSPasteboard.general
    private let store: InstanceStore
    // The installs the command had no setup link for, so a page that needs one doesn't ask forever.
    private var linkless: Set<InstallName> = []
    private var subscription: AnyCancellable?

    init(store: InstanceStore, host: LocalHost) {
        self.store = store
        self.host = host
        setup = SetupModel(host: host)
        host.began = { [weak self] work in self?.began(work) }
        host.finished = { [weak self] work, result in self?.finished(work, result) }
        host.stopped = { [weak self] work in self?.stopped(work) }
        host.failed = { [weak self] work, failure in self?.failed(work, failure) }
        host.notRemoved = { [weak self] install in self?.notRemoved(install) }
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
        // Someone started it elsewhere, such as in a terminal.
        if let id = halted(), let name = store[id]?.install, host.works[name] == nil, host.troubles[name] == nil, installs.contains(where: { $0.name == name && $0.state.answers }) {
            show(.console(id, nil))
        }
    }

    func place(for id: UUID, starting: Bool) -> Place {
        guard let name = store[id]?.install else { return .console(id, nil) }
        if host.works[name] != nil || host.troubles[name] != nil { return .install(id) }
        guard let install = host[name], !install.state.answers else { return .console(id, nil) }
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

    // Nobody has an account on it yet, and its page asks for the link that makes the first one. The app keeps no link: the
    // command gives a new one with every start, and an install that runs already is started at once.
    func needsSetupLink(_ id: UUID) {
        guard let name = store[id]?.install, host[name]?.state.answers == true, host.works[name] == nil, linkless.insert(name).inserted else { return }
        host.open(name)
    }

    private func began(_ work: LocalWork) {
        guard work.kind != .setUp, let instance = store.instance(of: work.name), shown() == instance.id else { return }
        show(.install(instance.id))
    }

    private func finished(_ work: LocalWork, _ result: LocalResult) {
        if work.kind == .setUp, let url = result.url { store.join(work.name, at: url) }
        guard let instance = store.instance(of: work.name) else { return }
        if result.setup != nil { linkless.remove(work.name) }
        open(instance, after: work, result.setup)
        notices?.finished(work, called: instance.name, hasAccount: result.setup == nil)
    }

    private func open(_ instance: Instance, after work: LocalWork, _ link: SetupLink?) {
        switch work.kind {
        case .setUp:
            if showsSetup(), setup.current == work.name { setup.finish() } else if shown() != instance.id { return }
            show(.console(instance.id, link))
        case .remove:
            forget(instance)
        case .stop:
            if shown() == instance.id { show(.install(instance.id)) }
        case .start, .open, .restart, .update:
            if shown() == instance.id { show(.console(instance.id, link)) }
        // One that is stopped stays so.
        case .servers:
            goBack(from: work)
        }
    }

    private func failed(_ work: LocalWork, _ failure: LocalFailure) {
        linkless.remove(work.name)
        if work.kind == .setUp { setup.ended(work) }
        // An update that began by itself and changed nothing asks nobody anything; the list still says that there is one.
        if work.isAutomatic, !failure.reason.leavesAnInstallChanged {
            host.forgetTrouble(of: work.name)
            return goBack(from: work)
        }
        let instance = store.instance(of: work.name)
        let place = FailureWords.Place(name: instance?.name ?? work.name.title, isNew: work.kind == .setUp, address: instance?.host ?? "localhost", engine: host.check?.engine)
        notices?.failed(work, FailureWords(failure, at: place))
    }

    // Someone cancelled it. Its page may ask for a setup link again at once, and that would begin what was just cancelled.
    private func stopped(_ work: LocalWork) {
        if work.kind == .setUp { return setup.wasStopped(work) }
        goBack(from: work)
    }

    // Its work took the place of the console, so the window goes back to what is there now.
    private func goBack(from work: LocalWork) {
        guard let instance = store.instance(of: work.name), shown() == instance.id else { return }
        show(place(for: instance.id, starting: false))
    }

    private func notRemoved(_ install: LocalInstall) {
        guard let instance = store.instance(of: install.name) ?? store.instance(for: install.url) else { return }
        nothingDeleted(instance)
        if halted() == instance.id { show(place(for: instance.id, starting: false)) }
    }

    func status(of name: InstallName) -> LocalStatus {
        if let work = host.works[name] {
            let text = switch work.kind {
            case .setUp: String(localized: "Setting up…")
            case .start, .open: String(localized: "Starting…")
            case .stop: String(localized: "Stopping…")
            case .restart: String(localized: "Restarting…")
            case .update: String(localized: "Updating…")
            case .servers: String(localized: "Changing…")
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
        let isUp = install.state.answers || install.state == .starting
        let runs: [LocalCommand] = isUp ? [.stop, .restart] : [.start]
        let updates = (install.update.map { [LocalCommand.update($0), .whatsNew($0)] } ?? []) + (install.updater == true ? [] : [.updateAutomatically])
        let servers = install.servers.map { [LocalCommand.reachServers($0, restarts: isUp)] } ?? []
        return [runs, updates + servers, looks, [.delete]].filter { !$0.isEmpty }
    }

    // What the install's own console may set and ask for here. One with an updater of its own is in its console's hands.
    func install(of id: UUID) -> ShellInstall? {
        guard let instance = store[id], let name = instance.install, let install = host[name], install.updater != true else { return nil }
        return ShellInstall(automatic: instance.updatesItself == true)
    }

    func updates(_ id: UUID, automatically automatic: Bool) {
        if install(of: id) != nil { store.setUpdatesItself(id, automatic) }
    }

    // The newest release, which the command looks for anew: the console may know of one before the list here does.
    func update(_ id: UUID) {
        guard install(of: id) != nil, let name = store[id]?.install, host.works[name] == nil else { return }
        host.update(name)
    }

    // Nil for what is no switch.
    func isOn(_ command: LocalCommand, for instance: Instance) -> Bool? {
        switch command {
        case .updateAutomatically: instance.updatesItself == true
        case .reachServers(let servers, _): servers == .on
        default: nil
        }
    }

    func perform(_ command: LocalCommand, on instance: Instance) {
        guard let name = instance.install else { return }
        switch command {
        case .start: host.start(name)
        case .stop: host.stop(name)
        case .restart: host.restart(name)
        case .update: host.update(name)
        case .whatsNew(let version): openURL(Self.notes(of: version))
        case .updateAutomatically: store.setUpdatesItself(instance.id, instance.updatesItself != true)
        case .reachServers(.off, let restarts): 
            // The yes is for the install the question named, and by then another can have its name.
            let url = host[name]?.url
            confirmServers(instance, restarts) { [weak self] in
                if let self, host[name]?.url == url { host.reachServers(name, true) }
            }
        case .reachServers(.on, _): host.reachServers(name, false)
        case .reachServers(.byHand, _): break
        case .showLogs: showLogs(instance)
        case .copyAPIAddress: copy(instance.url.appending(path: "v1").absoluteString)
        case .showInFinder: host.reveal(name)
        case .delete:
            guard let install = host[name] else { return }
            confirmDelete(instance) { [weak self] in self?.host.remove(install) }
        }
    }

    func copy(_ text: String) {
        pasteboard.clearContents()
        pasteboard.setString(text, forType: .string)
    }

    private static let releases = URL(link: "https://github.com/logicplanes/kaeso/releases/tag")

    private static func notes(of version: String) -> URL { releases.appending(path: "v\(version)") }
}
