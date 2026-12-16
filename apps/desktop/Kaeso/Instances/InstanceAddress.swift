import Foundation

enum InstanceAddress {
    enum Problem: Error, Equatable, Sendable {
        case empty
        case invalid
        case insecure
    }

    // https unless the host is on this Mac or the local network, where an install often answers over plain http.
    static func normalize(_ raw: String) throws(Problem) -> URL {
        let text = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !text.isEmpty else { throw .empty }
        let hasScheme = text.range(of: "^[A-Za-z][A-Za-z0-9+.-]*://", options: .regularExpression) != nil
        guard var parts = URLComponents(string: hasScheme ? text : "placeholder://\(text)") else { throw .invalid }
        guard let host = parts.host?.lowercased(), !host.isEmpty, !host.contains(" ") else { throw .invalid }
        let local = isLocal(host)
        let scheme = hasScheme ? (parts.scheme ?? "").lowercased() : (local ? "http" : "https")
        guard scheme == "https" || scheme == "http" else { throw .invalid }
        guard scheme == "https" || local else { throw .insecure }
        if let port = parts.port, !(1...65_535).contains(port) { throw .invalid }
        parts.scheme = scheme
        parts.host = host
        parts.user = nil
        parts.password = nil
        parts.path = ""
        parts.query = nil
        parts.fragment = nil
        if parts.port == defaultPort(scheme) { parts.port = nil }
        guard let url = parts.url else { throw .invalid }
        return url
    }

    static func label(for url: URL) -> String {
        guard let bare = url.host() else { return url.absoluteString }
        let host = bare.contains(":") ? "[\(bare)]" : bare
        if let port = url.port, port != defaultPort(url.scheme ?? "") { return "\(host):\(port)" }
        return host
    }

    // As a page's `location.origin` writes it: the scheme, the host with an IPv6 address in brackets, and a port that isn't
    // the scheme's own.
    static func origin(of url: URL) -> String {
        let scheme = url.scheme?.lowercased() ?? ""
        guard let bare = url.host()?.lowercased() else { return "null" }
        let host = bare.contains(":") ? "[\(bare)]" : bare
        if let port = url.port, port != defaultPort(scheme) { return "\(scheme)://\(host):\(port)" }
        return "\(scheme)://\(host)"
    }

    // The part of an instance's address that the console's router reads: path, query and fragment, as they are encoded.
    static func path(of url: URL) -> String {
        var path = url.path(percentEncoded: true)
        if path.isEmpty { path = "/" }
        if let query = url.query(percentEncoded: true) { path += "?" + query }
        if let fragment = url.fragment(percentEncoded: true) { path += "#" + fragment }
        return path
    }

    // A readable name for a new instance: the organization's part of the host, so a row isn't the host twice.
    static func suggestedName(for url: URL) -> String {
        guard let host = url.host()?.lowercased(), !host.isEmpty else { return label(for: url) }
        let labels = host.split(separator: ".").map(String.init)
        if host.contains(":") || labels.count == 4 && labels.allSatisfy({ Int($0) != nil }) || host == "localhost" || host.hasSuffix(".localhost") {
            return label(for: url)
        }
        var meaningful = labels
        if meaningful.first == "www" { meaningful.removeFirst() }
        let name: String
        switch meaningful.count {
        case 0: return label(for: url)
        case 1: name = meaningful[0]
        default:
            let pair = meaningful.suffix(2).joined(separator: ".")
            let secondLevel = meaningful.count >= 3 && shortSuffixes.contains(pair)
            name = meaningful[meaningful.count - (secondLevel ? 3 : 2)]
        }
        return name
            .split(whereSeparator: { $0 == "-" || $0 == "_" })
            .map { $0.prefix(1).uppercased() + $0.dropFirst() }
            .joined(separator: " ")
    }

    // Two-part public suffixes under which the organization's name is the third label from the end.
    private static let shortSuffixes: Set<String> = [
        "co.uk", "org.uk", "ac.uk", "gov.uk", "com.au", "net.au", "org.au", "co.nz", "co.jp", "ne.jp", "or.jp",
        "com.br", "com.cn", "net.cn", "org.cn", "com.tw", "com.hk", "co.in", "co.kr", "co.za", "com.mx", "com.tr",
    ]

    static func sameOrigin(_ a: URL, _ b: URL) -> Bool {
        guard let schemeA = a.scheme?.lowercased(), let schemeB = b.scheme?.lowercased(),
              let hostA = a.host()?.lowercased(), let hostB = b.host()?.lowercased()
        else { return false }
        return schemeA == schemeB && hostA == hostB && (a.port ?? defaultPort(schemeA)) == (b.port ?? defaultPort(schemeB))
    }

    // The origin of a page that never loaded, such as an install that doesn't answer, has no scheme, and URLComponents
    // traps on one, so the parts are compared as they are.
    static func sameOrigin(scheme: String, host: String, port: Int, as url: URL) -> Bool {
        let brackets = CharacterSet(charactersIn: "[]")
        let scheme = scheme.lowercased()
        guard !scheme.isEmpty, scheme == url.scheme?.lowercased(), let other = url.host()?.lowercased() else { return false }
        return host.lowercased().trimmingCharacters(in: brackets) == other.trimmingCharacters(in: brackets)
            && (port == 0 ? defaultPort(scheme) : port) == (url.port ?? defaultPort(scheme))
    }

    static func isLocal(_ host: String) -> Bool {
        let name = host.trimmingCharacters(in: CharacterSet(charactersIn: "[]")).lowercased()
        if name == "localhost" || name.hasSuffix(".localhost") || name.hasSuffix(".local") || name.hasSuffix(".internal") { return true }
        if !name.contains(".") && !name.contains(":") { return true }
        if name == "::1" || name.hasPrefix("fe80:") || name.hasPrefix("fd") && name.contains(":") { return true }
        let octets = name.split(separator: ".").compactMap { Int($0) }
        guard octets.count == 4, name.split(separator: ".").count == 4, octets.allSatisfy({ (0...255).contains($0) }) else { return false }
        switch (octets[0], octets[1]) {
        case (10, _), (127, _), (192, 168), (169, 254): return true
        case (172, let b) where (16...31).contains(b): return true
        case (100, let b) where (64...127).contains(b): return true
        default: return false
        }
    }

    private static func defaultPort(_ scheme: String) -> Int? {
        switch scheme {
        case "https": 443
        case "http": 80
        default: nil
        }
    }
}
