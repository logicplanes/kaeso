import Combine
import Foundation

@MainActor
final class InstanceStore: ObservableObject {
    @Published private(set) var instances: [Instance]
    @Published private(set) var location: Location

    private let defaults: UserDefaults
    private let now: () -> Date

    private enum Key {
        static let instances = "instances"
        static let location = "location"
        static let unreadable = "instances.unreadable"
    }

    private struct Entry: Decodable {
        let instance: Instance?
        init(from decoder: Decoder) throws { instance = try? Instance(from: decoder) }
    }

    init(defaults: UserDefaults = .standard, now: @escaping () -> Date = Date.init) {
        self.defaults = defaults
        self.now = now
        let saved = Self.read(defaults)
        instances = saved
        let last = defaults.string(forKey: Key.location).flatMap(UUID.init(uuidString:))
        location = last.flatMap { id in saved.contains { $0.id == id } ? .instance(id) : nil } ?? .selector
    }

    // One entry that a newer version or a broken write left unreadable must not cost the others, and the next save must not
    // erase it: the list as it was stays under its own key until someone looks at it.
    private static func read(_ defaults: UserDefaults) -> [Instance] {
        guard let data = defaults.data(forKey: Key.instances) else { return [] }
        let entries = try? JSONDecoder().decode([Entry].self, from: data)
        let readable = entries?.compactMap(\.instance) ?? []
        if readable.count != entries?.count, defaults.data(forKey: Key.unreadable) == nil {
            defaults.set(data, forKey: Key.unreadable)
        }
        return readable
    }

    subscript(id: UUID) -> Instance? { instances.first { $0.id == id } }

    var current: Instance? {
        guard case .instance(let id) = location else { return nil }
        return self[id]
    }

    func instance(for url: URL) -> Instance? { instances.first { $0.owns(url) } }

    @discardableResult
    func add(url: URL, name: String? = nil) -> Instance {
        if let known = instance(for: url) { return known }
        let trimmed = name?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        let instance = Instance(id: UUID(), name: trimmed.isEmpty ? InstanceAddress.suggestedName(for: url) : trimmed, url: url, addedAt: now(), lastOpenedAt: nil)
        instances.append(instance)
        save()
        return instance
    }

    func instance(of install: InstallName) -> Instance? { instances.first { $0.install == install } }

    // An install found on this Mac becomes an instance of its own, or belongs to the one that already has its address.
    func join(_ install: InstallName, at url: URL) {
        if let index = instances.firstIndex(where: { $0.install == install }) {
            guard !instances[index].owns(url) else { return }
            instances[index].url = url
        } else if let index = instances.firstIndex(where: { $0.owns(url) }) {
            instances[index].install = install
            if instances[index].detail == nil { instances[index].name = install.title }
        } else {
            instances.append(Instance(id: UUID(), name: install.title, url: url, addedAt: now(), lastOpenedAt: nil, install: install))
        }
        save()
    }

    // The install is gone from this Mac; what is left is an address, which a person may still want.
    func leave(_ id: UUID) {
        guard let index = instances.firstIndex(where: { $0.id == id }), instances[index].install != nil else { return }
        instances[index].install = nil
        instances[index].updatesItself = nil
        save()
    }

    func setUpdatesItself(_ id: UUID, _ automatic: Bool) {
        guard let index = instances.firstIndex(where: { $0.id == id }) else { return }
        instances[index].updatesItself = automatic
        save()
    }

    func rename(_ id: UUID, to name: String) {
        let trimmed = name.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty, let index = instances.firstIndex(where: { $0.id == id }) else { return }
        instances[index].name = trimmed
        save()
    }

    func remove(_ id: UUID) {
        instances.removeAll { $0.id == id }
        if location == .instance(id) { location = .selector }
        save()
    }

    func move(from source: IndexSet, to destination: Int) {
        instances.move(fromOffsets: source, toOffset: destination)
        save()
    }

    func open(_ id: UUID) {
        guard let index = instances.firstIndex(where: { $0.id == id }) else { return }
        instances[index].lastOpenedAt = now()
        location = .instance(id)
        save()
    }

    func showSelector() {
        location = .selector
        save()
    }

    private func save() {
        if let data = try? JSONEncoder().encode(instances) { defaults.set(data, forKey: Key.instances) }
        switch location {
        case .selector: defaults.removeObject(forKey: Key.location)
        case .instance(let id): defaults.set(id.uuidString, forKey: Key.location)
        }
    }
}
