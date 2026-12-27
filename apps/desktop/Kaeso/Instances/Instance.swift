import Foundation

struct Instance: Codable, Identifiable, Hashable, Sendable {
    let id: UUID
    var name: String
    var url: URL
    var addedAt: Date
    var lastOpenedAt: Date?
    // The name `kaeso` knows it by when it runs on this Mac and the app can start and stop it.
    var install: InstallName?
    // Whether the app installs new releases on it by itself; only someone's choice turns that on.
    var updatesItself: Bool?

    var host: String { InstanceAddress.label(for: url) }

    var detail: String? { name.caseInsensitiveCompare(host) == .orderedSame ? nil : host }

    func owns(_ other: URL) -> Bool { InstanceAddress.sameOrigin(url, other) }
}

enum Location: Equatable, Sendable {
    case selector
    case instance(UUID)
}
