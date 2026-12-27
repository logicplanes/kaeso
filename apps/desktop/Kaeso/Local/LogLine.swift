import Foundation

// One line of `kaeso --json logs`. The services log JSON, plain text or a bit of both; a person reads the message first.
struct LogLine: Equatable, Sendable {
    enum Level: Equatable, Sendable { case plain, warning, error }

    let service: String
    let time: String
    let text: String
    let level: Level
    let raw: String

    private struct Entry: Decodable {
        let service: String?
        let line: String
    }

    private static let decoder = JSONDecoder()
    private static let errors: Set = ["ERROR", "FATAL", "PANIC", "CRITICAL"]
    private static let warnings: Set = ["WARN", "WARNING"]

    init?(_ data: Data, zone: TimeZone = .current) {
        guard let entry = try? Self.decoder.decode(Entry.self, from: data) else { return nil }
        service = entry.service ?? ""
        let (stamp, rest) = Self.parted(entry.line)
        time = stamp.map { Self.clock($0, in: zone) } ?? ""
        raw = entry.line
        // A Regex takes most of the time a line needs, and most lines have no colour.
        let clean = rest.utf8.contains(0x1B) ? rest.replacing(/\u{1B}\[[0-9;]*[A-Za-z]/, with: "") : rest
        let said = Self.fields(clean)
        text = said?.text ?? clean
        level = said?.level ?? Self.level(in: clean)
    }

    // Docker puts the time in front of each line, in UTC and to the nanosecond.
    private static func parted(_ line: String) -> (Date?, String) {
        guard let space = line.firstIndex(of: " "), line.distance(from: line.startIndex, to: space) >= 20 else { return (nil, line) }
        guard let date = try? Date(line.prefix(19) + "Z", strategy: .iso8601) else { return (nil, line) }
        return (date, String(line[line.index(after: space)...]))
    }

    private static func clock(_ date: Date, in zone: TimeZone) -> String {
        let second = Int(date.timeIntervalSince1970) + zone.secondsFromGMT(for: date)
        let ofDay = ((second % 86_400) + 86_400) % 86_400
        return [ofDay / 3600, ofDay / 60 % 60, ofDay % 60].map { $0 < 10 ? "0\($0)" : "\($0)" }.joined(separator: ":")
    }

    private static func fields(_ line: String) -> (text: String, level: Level)? {
        guard line.hasPrefix("{"), let object = try? JSONSerialization.jsonObject(with: Data(line.utf8)) as? [String: Any] else { return nil }
        guard let message = (object["message"] ?? object["msg"]) as? String else { return nil }
        let level = (object["level"] as? String ?? "").uppercased()
        let known: Set = ["message", "msg", "level", "timestamp", "ts", "time", "target", "logger"]
        let rest = object.filter { !known.contains($0.key) }.sorted { $0.key < $1.key }.map { "\($0.key)=\(written($0.value))" }
        let shown = level.isEmpty || level == "INFO" ? [message] : [level, message]
        return ((shown + rest).joined(separator: "  "), self.level(named: level))
    }

    // A list or an object as JSON on the same line; what JSONSerialization makes of them prints itself over several.
    private static func written(_ value: Any) -> String {
        guard value is [Any] || value is [String: Any], let data = try? JSONSerialization.data(withJSONObject: value, options: [.sortedKeys, .withoutEscapingSlashes]) else { return "\(value)" }
        return String(decoding: data, as: UTF8.self)
    }

    private static func level(named word: String) -> Level {
        errors.contains(word) ? .error : warnings.contains(word) ? .warning : .plain
    }

    // Only a line that has the letters needs the Regex, which knows where a word ends: "ERRORS" names no level.
    private static func level(in text: String) -> Level {
        if errors.contains(where: { text.contains($0) }), text.contains(/\b(ERROR|FATAL|PANIC|CRITICAL)\b/) { return .error }
        return text.contains("WARN") && text.contains(/\b(WARN|WARNING)\b/) ? .warning : .plain
    }
}
