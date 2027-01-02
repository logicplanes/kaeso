import Foundation

// Everything the app can ask its helper for. The helper alone knows which command stands behind a request; none carries a
// path, an argument or an environment.
enum HelperRequest: Codable, Equatable, Sendable {
    case check
    case list
    case up(InstallName, port: InstallPort?, localServers: Bool = false)
    case down(InstallName)
    case restart(InstallName)
    case update(InstallName, stepsByHandDone: Bool)
    // Whether the install reaches servers on this Mac.
    case localServers(InstallName, on: Bool)
    case remove(InstallName)
    case logs(InstallName)
    case reveal(InstallName)
}

struct HelperCall: Codable, Equatable, Sendable {
    enum Language: String, Codable, Sendable { case en, de, zh }

    var request: HelperRequest
    var language: Language

    static let largest = 4096
}

// The rule of `kaeso` for a local install's name. It holds on both sides, since the helper decodes what the app sent.
struct InstallName: Codable, Hashable, Sendable, CustomStringConvertible {
    let text: String

    static let longest = 32
    static let usual = InstallName(unchecked: "local")

    init?(_ text: String) {
        guard Self.fits(text) else { return nil }
        self.text = text
    }

    private init(unchecked text: String) { self.text = text }

    init(from decoder: Decoder) throws {
        let container = try decoder.singleValueContainer()
        guard let name = try Self(container.decode(String.self)) else {
            throw DecodingError.dataCorruptedError(in: container, debugDescription: "not an install's name")
        }
        self = name
    }

    func encode(to encoder: Encoder) throws {
        var container = encoder.singleValueContainer()
        try container.encode(text)
    }

    var description: String { text }

    // Compared byte by byte: a letter with a combining mark is one Character that isn't ASCII, but some code points that look
    // like nothing would pass a check of what the eye sees.
    private static func fits(_ text: String) -> Bool {
        let bytes = Array(text.utf8)
        guard (1...longest).contains(bytes.count), bytes.first != hyphen, bytes.last != hyphen else { return false }
        return bytes.allSatisfy { (0x61...0x7A).contains($0) || (0x30...0x39).contains($0) || $0 == hyphen }
    }

    private static let hyphen = UInt8(ascii: "-")
}

struct InstallPort: Codable, Hashable, Sendable {
    let number: UInt16

    static let first = InstallPort(number: 8080)

    // Ports below 1024 need rights the command never has.
    static let range: ClosedRange<UInt16> = 1024...65_535

    init?(_ number: Int) {
        guard let number = UInt16(exactly: number), Self.range.contains(number) else { return nil }
        self.number = number
    }

    private init(number: UInt16) { self.number = number }

    init(from decoder: Decoder) throws {
        let container = try decoder.singleValueContainer()
        guard let port = try Self(container.decode(Int.self)) else {
            throw DecodingError.dataCorruptedError(in: container, debugDescription: "not a port")
        }
        self = port
    }

    func encode(to encoder: Encoder) throws {
        var container = encoder.singleValueContainer()
        try container.encode(number)
    }
}
