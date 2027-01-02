import Foundation

// What `kaeso --json local check` answers.
struct DockerCheck: Equatable, Sendable, Decodable {
    enum State: String, Decodable, Sendable {
        case running, stopped, missing
        case notAllowed = "not_allowed"
    }

    struct Docker: Equatable, Sendable, Decodable {
        var state: State
        var engine: String?
        var version: String?
        var compose: String?
    }

    struct Problem: Equatable, Sendable, Decodable {
        var reason: String?
    }

    var docker: Docker
    var problems: [Problem]
    var port: Int
    // Which servers on this Mac a new install could be allowed to reach. A command that doesn't know the choice says nothing.
    var localServers: String?

    private enum CodingKeys: String, CodingKey {
        case docker, problems, port
        case localServers = "local_servers"
    }

    var engine: DockerEngine? { docker.engine.flatMap(DockerEngine.init) }
    var hasLittleMemory: Bool { problems.contains { $0.reason == "memory_low" } }
}

// One install of `kaeso --json local list`.
struct LocalInstall: Equatable, Sendable, Decodable {
    enum State: String, Decodable, Sendable {
        case running, starting, degraded, stopped, unknown

        init(from decoder: Decoder) throws {
            self = try State(rawValue: decoder.singleValueContainer().decode(String.self)) ?? .unknown
        }

        // Without Docker nothing runs, and the command then can't say more than that it doesn't know.
        var answers: Bool { self == .running || self == .degraded }
    }

    // Whether it reaches servers on this Mac. By hand, its file says so in a way only its owner can change.
    enum Servers: String, Sendable {
        case off, on
        case byHand = "by_hand"
    }

    var name: InstallName
    var state: State
    var url: URL
    var version: String?
    var update: String?
    // Its own updater, which its console is in charge of.
    var updater: Bool?
    // Nothing before its first start, which decides it.
    var localServers: String?

    private enum CodingKeys: String, CodingKey {
        case name, state, url, version, update, updater
        case localServers = "local_servers"
    }

    var servers: Servers? { localServers.flatMap(Servers.init) }
}

struct LocalList: Equatable, Sendable, Decodable {
    var installs: [LocalInstall]
}
