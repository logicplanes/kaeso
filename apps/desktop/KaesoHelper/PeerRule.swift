import Foundation
import Security

// Who may talk to the helper, as a code signing requirement: the app it belongs to, signed by the same team as the helper itself.
enum PeerRule {
    static let suffix = ".helper"

    static func requirement() -> String? {
        guard let own = Signature.own, own.identifier.hasSuffix(suffix) else { return nil }
        let app = String(own.identifier.dropLast(suffix.count))
        #if AD_HOC_SIGNED
        // An ad hoc signature names no team, so the exact app around this helper is the only one let in. Only Debug builds
        // and scripts/package.sh without an identity compile this rule.
        return Signature(at: enclosingApp).flatMap { adHoc(app: app, hash: $0.hash) }
        #else
        return own.team.flatMap { sameTeam(app: app, team: $0) }
        #endif
    }

    static func sameTeam(app: String, team: String) -> String? {
        guard isPlain(app), isPlain(team) else { return nil }
        return "anchor apple generic and identifier \"\(app)\" and certificate leaf[subject.OU] = \"\(team)\""
    }

    #if AD_HOC_SIGNED
    static func adHoc(app: String, hash: Data) -> String? {
        guard isPlain(app), !hash.isEmpty else { return nil }
        return "identifier \"\(app)\" and cdhash H\"\(hash.map { String(format: "%02x", $0) }.joined())\""
    }
    #endif

    // Kaeso.app/Contents/XPCServices/KaesoHelper.xpc
    private static var enclosingApp: URL {
        Bundle.main.bundleURL.deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
    }

    private static func isPlain(_ text: String) -> Bool {
        !text.isEmpty && text.utf8.allSatisfy { byte in
            (0x30...0x39).contains(byte) || (0x41...0x5A).contains(byte) || (0x61...0x7A).contains(byte) || byte == UInt8(ascii: ".") || byte == UInt8(ascii: "-")
        }
    }
}

struct Signature {
    let identifier: String
    let team: String?
    let hash: Data

    static var own: Signature? {
        var code: SecCode?
        var still: SecStaticCode?
        guard SecCodeCopySelf([], &code) == errSecSuccess, let code,
              SecCodeCopyStaticCode(code, [], &still) == errSecSuccess, let still
        else { return nil }
        return Signature(still)
    }

    init?(at url: URL) {
        var code: SecStaticCode?
        guard SecStaticCodeCreateWithPath(url as CFURL, [], &code) == errSecSuccess, let code else { return nil }
        self.init(code)
    }

    private init?(_ code: SecStaticCode) {
        var information: CFDictionary?
        guard SecCodeCopySigningInformation(code, SecCSFlags(rawValue: kSecCSSigningInformation), &information) == errSecSuccess,
              let information = information as? [String: Any],
              let identifier = information[kSecCodeInfoIdentifier as String] as? String,
              let hash = information[kSecCodeInfoUnique as String] as? Data
        else { return nil }
        self.identifier = identifier
        self.hash = hash
        team = information[kSecCodeInfoTeamIdentifier as String] as? String
    }
}
