import Foundation

enum LocalStep: String, Equatable, Sendable {
    case docker, release, images, settings, databases, gateway, answer, stop, delete
}

struct LocalAmount: Equatable, Sendable {
    enum Unit: String, Sendable { case bytes, images }

    var done: Int64
    var total: Int64
    var unit: Unit

    var isWhole: Bool { done >= total }
}

enum DockerEngine: String, Sendable {
    case dockerDesktop = "docker_desktop"
    case orbstack, colima, engine, podman

    var name: String {
        switch self {
        case .dockerDesktop: "Docker Desktop"
        case .orbstack: "OrbStack"
        case .colima: "Colima"
        case .engine: "Docker"
        case .podman: "Podman"
        }
    }
}

// One line of `kaeso --json --events`. What this version of the app doesn't know is no event, so a newer command can say more.
enum LocalEvent: Equatable, Sendable {
    case hello([LocalStep])
    case running(LocalStep, LocalAmount?)
    case finished(LocalStep)
    case note(LocalNote)
    case done(LocalResult)
    case failed(LocalFailure)

    init?(line: Data) {
        guard let object = try? JSONSerialization.jsonObject(with: line) as? [String: Any], let event = object["event"] as? String else { return nil }
        switch event {
        case "hello":
            self = .hello((object["steps"] as? [String] ?? []).compactMap(LocalStep.init))
        case "step":
            guard let step = (object["step"] as? String).flatMap(LocalStep.init) else { return nil }
            switch object["state"] as? String {
            case "running": self = .running(step, LocalAmount(object))
            case "done": self = .finished(step)
            default: return nil
            }
        case "note":
            self = .note(LocalNote(object))
        case "done":
            self = .done(LocalResult(object["data"] as? [String: Any] ?? [:]))
        case "failed":
            self = .failed(LocalFailure(object["error"] as? [String: Any] ?? [:]))
        default:
            return nil
        }
    }

    var isLast: Bool {
        switch self {
        case .done, .failed: true
        default: false
        }
    }
}

private extension LocalAmount {
    init?(_ object: [String: Any]) {
        guard let done = object["done"] as? Int64, let total = object["total"] as? Int64, total > 0, done >= 0,
              let unit = (object["unit"] as? String).flatMap(Unit.init)
        else { return nil }
        self.init(done: min(done, total), total: total, unit: unit)
    }
}

struct LocalNote: Equatable, Sendable {
    var reason: String?
    var message: String
    var engine: DockerEngine?

    init(reason: String?, message: String, engine: DockerEngine? = nil) {
        self.reason = reason
        self.message = message
        self.engine = engine
    }

    init(_ object: [String: Any]) {
        reason = object["reason"] as? String
        message = object["message"] as? String ?? ""
        engine = ((object["details"] as? [String: Any])?["engine"] as? String).flatMap(DockerEngine.init)
    }
}

struct LocalResult: Equatable, Sendable {
    var url: URL?
    var version: String?
    var setup: SetupLink?

    init(_ data: [String: Any]) {
        url = (data["url"] as? String).flatMap(URL.init(string:))
        version = data["version"] as? String
        setup = url.flatMap { SetupLink(data["setup_url"] as? String, of: $0) }
    }
}

// The link's token makes its holder the first user of the install. It says nothing about itself in a log, an error or a debugger's
// description, and nothing keeps it but the page it opens.
struct SetupLink: Equatable, Sendable, CustomStringConvertible, CustomDebugStringConvertible, CustomReflectable {
    let url: URL

    init?(_ text: String?, of install: URL) {
        guard let url = text.flatMap(URL.init(string:)), InstanceAddress.sameOrigin(url, install), url.path() == "/setup" else { return nil }
        self.url = url
    }

    var description: String { "a setup link" }
    var debugDescription: String { description }
    var customMirror: Mirror { Mirror(self, children: []) }
}

struct LocalFailure: Error, Equatable, Sendable {
    enum Reason: Equatable, Sendable {
        case dockerMissing
        case dockerStopped
        case dockerNotAllowed
        case dockerOld
        // The install's data is in another Docker than the one that answers.
        case otherDocker(holds: DockerEngine?, answers: DockerEngine?)
        case composeMissing
        case composeOld
        case architecture
        case diskFull(needed: Int64?, free: Int64?)
        case portTaken(Int?)
        case nameInvalid
        case releaseUnreachable
        case releaseUnknown
        case imageUnreachable
        case didNotStart(service: String?)
        case noAnswer
        case stepsByHand(version: String?, notes: URL?)
        case neverBack
        case updateRunning
        case cancelled
        case commandLost
        case other

        // Everything else is found out before anything is stopped.
        var leavesAnInstallChanged: Bool {
            switch self {
            case .didNotStart, .noAnswer, .neverBack, .commandLost, .other: true
            default: false
            }
        }
    }

    var reason: Reason
    // The command's name for it, also when the app doesn't know it.
    var name: String?
    var message: String
    var hint: String?

    // What the command says about it, for a person to read.
    var said: String? {
        let lines = [message, hint ?? ""].filter { !$0.isEmpty }
        return lines.isEmpty ? nil : lines.joined(separator: "\n")
    }

    init(_ reason: Reason, message: String = "", hint: String? = nil) {
        self.reason = reason
        self.message = message
        self.hint = hint
    }

    init(_ error: [String: Any]) {
        let details = error["details"] as? [String: Any] ?? [:]
        message = error["message"] as? String ?? ""
        hint = error["hint"] as? String
        name = error["reason"] as? String
        reason = switch name {
        case "docker_missing": .dockerMissing
        case "docker_stopped": .dockerStopped
        case "docker_not_allowed": .dockerNotAllowed
        case "docker_old": .dockerOld
        case "other_docker": .otherDocker(holds: Self.engine(details["holds"]), answers: Self.engine(details["answers"]))
        case "compose_missing": .composeMissing
        case "compose_old": .composeOld
        case "architecture": .architecture
        case "disk_full": .diskFull(needed: details["needed"] as? Int64, free: details["free"] as? Int64)
        case "port_taken": .portTaken(details["port"] as? Int)
        case "name_invalid": .nameInvalid
        case "release_unreachable": .releaseUnreachable
        case "release_unknown": .releaseUnknown
        case "image_unreachable": .imageUnreachable
        case "did_not_start": .didNotStart(service: details["service"] as? String)
        case "no_answer": .noAnswer
        case "steps_by_hand": .stepsByHand(version: details["version"] as? String, notes: (details["notes"] as? String).flatMap(Self.releaseNotes))
        case "never_back": .neverBack
        case "update_running": .updateRunning
        case "cancelled": .cancelled
        default: .other
        }
    }

    private static func engine(_ docker: Any?) -> DockerEngine? {
        ((docker as? [String: Any])?["engine"] as? String).flatMap(DockerEngine.init)
    }

    // The button opens it in the browser, so it only ever leads to a web page.
    private static func releaseNotes(_ text: String) -> URL? {
        URL(string: text).flatMap { $0.scheme == "https" ? $0 : nil }
    }
}
