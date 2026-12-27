import AppKit
import Foundation

@MainActor
final class SelectorModel: ObservableObject {
    enum Row: Identifiable, Equatable {
        case instance(Instance)
        case settingUp(InstallName)
        case add(URL)
        case demo
        case runHere
        case connect

        var id: String {
            switch self {
            case .instance(let instance): instance.id.uuidString
            case .settingUp: "setting-up"
            case .add: "add"
            case .demo: "demo"
            case .runHere: "run-here"
            case .connect: "connect"
            }
        }
    }

    enum Problem: Equatable {
        case notKaeso
        case unreachable(String)
    }

    @Published var query = "" {
        didSet {
            guard query != oldValue else { return }
            cancelCheck()
            problem = nil
            selection = rows.first?.id
            anchorPointer()
        }
    }
    @Published var selection: String?
    @Published private(set) var returnTo: UUID?
    // Whether a window lies under the panel that a click beside it goes back to.
    private(set) var canReturn = false
    // Before the first instance: whether the person has chosen to connect to one, which takes an address.
    @Published private(set) var connects = false
    @Published private(set) var checking: URL?
    @Published private(set) var problem: Problem?
    @Published var renaming: Instance?
    @Published var removing: Instance?

    static let demo = URL(link: "https://demo.kaeso.app")

    let store: InstanceStore
    let locals: LocalInstances
    var probe = InstanceProbe()
    var open: (UUID) -> Void = { _ in }
    var setUpHere: () -> Void = {}
    var pointerLocation: () -> NSPoint = { NSEvent.mouseLocation }
    private var check: Task<Void, Never>?
    private var pointer: NSPoint?

    init(store: InstanceStore, locals: LocalInstances) {
        self.store = store
        self.locals = locals
    }

    func prepare(returnTo id: UUID?, overWindow: Bool? = nil) {
        cancelCheck()
        query = ""
        problem = nil
        connects = false
        returnTo = id.flatMap { store[$0] }?.id
        canReturn = overWindow ?? (returnTo != nil)
        let recent = store.instances.max { ($0.lastOpenedAt ?? .distantPast) < ($1.lastOpenedAt ?? .distantPast) }
        selection = (returnTo ?? recent?.id)?.uuidString ?? rows.first?.id
        anchorPointer()
    }

    var rows: [Row] {
        let text = query.trimmingCharacters(in: .whitespacesAndNewlines)
        if text.isEmpty {
            let settingUp = settingUp.map { [Row.settingUp($0)] } ?? []
            guard store.instances.isEmpty else { return store.instances.map(Row.instance) + settingUp }
            return connects ? [.demo] : (settingUp.isEmpty ? [.runHere] : settingUp) + [.connect]
        }
        let matches = store.instances.filter { $0.name.localizedCaseInsensitiveContains(text) || $0.host.localizedCaseInsensitiveContains(text) }
        var rows = matches.map(Row.instance)
        guard let url = try? InstanceAddress.normalize(text) else { return rows }
        if let known = store.instance(for: url) {
            if !matches.contains(where: { $0.id == known.id }) { rows.insert(.instance(known), at: 0) }
        } else if matches.isEmpty || text.contains(where: { ".:/".contains($0) }) {
            rows.append(.add(url))
        }
        return rows
    }

    // A new install has no instance yet, but whoever left its page finds the way back here.
    private var settingUp: InstallName? {
        locals.host.works.values.first { $0.kind == .setUp && store.instance(of: $0.name) == nil }?.name
    }

    // An address the app can't add says why, instead of only finding no instance by that name.
    var addressNote: String? {
        let text = query.trimmingCharacters(in: .whitespacesAndNewlines)
        guard text.contains(where: { ".:/".contains($0) }) else { return nil }
        do {
            _ = try InstanceAddress.normalize(text)
            return nil
        } catch .insecure {
            return String(localized: "Addresses on the internet need https://.")
        } catch {
            return String(localized: "Enter a web address, such as kaeso.example.com.")
        }
    }

    var returnHint: String? {
        switch selectedRow ?? rows.first {
        case nil: nil
        case .add: problem == nil ? String(localized: "Add") : String(localized: "Try Again")
        case .demo: String(localized: "Open the demo")
        case .instance(let instance): isStopped(instance) ? String(localized: "Start") : String(localized: "Open")
        case .settingUp: String(localized: "Show")
        case .runHere, .connect: String(localized: "Continue")
        }
    }

    private func isStopped(_ instance: Instance) -> Bool {
        instance.install.map { locals.status(of: $0).mark == .stopped } ?? false
    }

    var showsDemoLink: Bool {
        store.instance(for: Self.demo) == nil && !rows.contains(.demo)
    }

    // The choice between the two ways to begin has no field; everything after it does.
    var asksHowToBegin: Bool { store.instances.isEmpty && !connects }

    var selectedRow: Row? {
        rows.first { $0.id == selection }
    }

    func move(_ delta: Int) {
        let list = rows
        guard !list.isEmpty else { return }
        let index = list.firstIndex { $0.id == selection } ?? (delta > 0 ? -1 : list.count)
        selection = list[max(0, min(list.count - 1, index + delta))].id
        anchorPointer()
    }

    // Rows slide under a resting pointer when the list changes or the panel resizes; only a pointer that moved takes the selection from the keyboard.
    func point(at row: Row) {
        let location = pointerLocation()
        guard location != pointer else { return }
        pointer = location
        selection = row.id
    }

    private func anchorPointer() {
        pointer = pointerLocation()
    }

    // Escape steps back one thing at a time, as in Spotlight: a running check, then the typed text; false when there is nothing left but to close.
    func cancel() -> Bool {
        if checking != nil {
            cancelCheck()
            return true
        }
        if !query.isEmpty {
            query = ""
            return true
        }
        guard connects else { return false }
        connects = false
        selection = Row.connect.id
        return true
    }

    func activateSelection() {
        guard let row = rows.first(where: { $0.id == selection }) ?? rows.first else { return }
        activate(row)
    }

    func activate(_ row: Row) {
        switch row {
        case .instance(let instance): open(instance.id)
        case .demo: openDemo()
        case .runHere, .settingUp: setUpHere()
        case .connect:
            connects = true
            selection = rows.first?.id
        case .add(let url):
            cancelCheck()
            check = Task { await verify(url) }
        }
    }

    func addAnyway() {
        for case .add(let url) in rows { return add(url) }
    }

    func open(at index: Int) {
        let instances = store.instances
        guard instances.indices.contains(index) else { return }
        open(instances[index].id)
    }

    func verify(_ url: URL) async {
        checking = url
        problem = nil
        let result = await probe.check(url)
        guard !Task.isCancelled, checking == url else { return }
        checking = nil
        switch result {
        case .kaeso: add(url)
        case .notKaeso: problem = .notKaeso
        case .unreachable(let reason): problem = .unreachable(reason)
        }
    }

    func add(_ url: URL) {
        cancelCheck()
        let id = store.add(url: url).id
        query = ""
        open(id)
    }

    func openDemo() {
        open(store.add(url: Self.demo, name: String(localized: "Kaeso demo")).id)
    }

    func remove(_ instance: Instance) {
        if returnTo == instance.id {
            returnTo = nil
            canReturn = false
        }
        store.remove(instance.id)
        InstancePage.forgetData(of: instance.id)
        if !rows.contains(where: { $0.id == selection }) { selection = rows.first?.id }
    }

    private func cancelCheck() {
        check?.cancel()
        check = nil
        checking = nil
    }

    var problemTitle: String? {
        switch problem {
        case nil: nil
        case .notKaeso: String(localized: "No Kaeso install answers at this address.")
        case .unreachable: String(localized: "Can’t reach this address.")
        }
    }

    var problemDetail: String? {
        switch problem {
        case nil: nil
        case .notKaeso: String(localized: "Check the address, or add it anyway.")
        case .unreachable(let reason): reason.isEmpty ? nil : reason
        }
    }

    var problemIcon: ImageResource {
        if case .unreachable = problem { .warning16 } else { .help16 }
    }
}
