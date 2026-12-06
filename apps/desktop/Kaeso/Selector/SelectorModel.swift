import AppKit
import Foundation

@MainActor
final class SelectorModel: ObservableObject {
    enum Row: Identifiable, Equatable {
        case instance(Instance)
        case add(URL)
        case demo

        var id: String {
            switch self {
            case .instance(let instance): instance.id.uuidString
            case .add: "add"
            case .demo: "demo"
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
        }
    }
    @Published var selection: String?
    @Published private(set) var returnTo: UUID?
    @Published private(set) var checking: URL?
    @Published private(set) var problem: Problem?
    @Published var renaming: Instance?
    @Published var removing: Instance?

    static let demo = URL(string: "https://demo.kaeso.app")!
    static let installGuide = URL(string: "https://docs.kaeso.app/self-hosting/installation")!

    let store: InstanceStore
    var probe = InstanceProbe()
    var open: (UUID) -> Void = { _ in }
    private var check: Task<Void, Never>?

    init(store: InstanceStore) {
        self.store = store
    }

    func prepare(returnTo id: UUID?) {
        cancelCheck()
        query = ""
        problem = nil
        returnTo = id.flatMap { store[$0] }?.id
        let recent = store.instances.max { ($0.lastOpenedAt ?? .distantPast) < ($1.lastOpenedAt ?? .distantPast) }
        selection = (returnTo ?? recent?.id)?.uuidString ?? rows.first?.id
    }

    var rows: [Row] {
        let text = query.trimmingCharacters(in: .whitespacesAndNewlines)
        if text.isEmpty {
            return store.instances.isEmpty ? [.demo] : store.instances.map(Row.instance)
        }
        let matches = store.instances.filter { $0.name.localizedCaseInsensitiveContains(text) || $0.host.localizedCaseInsensitiveContains(text) }
        var rows = matches.map(Row.instance)
        if let url = try? InstanceAddress.normalize(text), store.instance(for: url) == nil,
           matches.isEmpty || text.contains(where: { ".:/".contains($0) }) {
            rows.append(.add(url))
        }
        return rows
    }

    var showsDemoLink: Bool {
        !store.instances.isEmpty && store.instance(for: Self.demo) == nil
    }

    func move(_ delta: Int) {
        let list = rows
        guard !list.isEmpty else { return }
        let index = list.firstIndex { $0.id == selection } ?? (delta > 0 ? -1 : list.count)
        selection = list[max(0, min(list.count - 1, index + delta))].id
    }

    func activateSelection() {
        guard let row = rows.first(where: { $0.id == selection }) ?? rows.first else { return }
        activate(row)
    }

    func activate(_ row: Row) {
        switch row {
        case .instance(let instance): open(instance.id)
        case .demo: openDemo()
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

    func openInstallGuide() {
        NSWorkspace.shared.open(Self.installGuide)
    }

    func remove(_ instance: Instance) {
        if returnTo == instance.id { returnTo = nil }
        store.remove(instance.id)
        InstancePage.forgetData(of: instance.id)
        if !rows.contains(where: { $0.id == selection }) { selection = rows.first?.id }
    }

    private func cancelCheck() {
        check?.cancel()
        check = nil
        checking = nil
    }

    var problemText: String? {
        switch problem {
        case nil: nil
        case .notKaeso: String(localized: "No Kaeso install answers at this address.")
        case .unreachable(let reason): String(localized: "Can't reach this address: \(reason)")
        }
    }
}
