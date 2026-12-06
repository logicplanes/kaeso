import AppKit
import Sparkle

struct UpdateFeed: Equatable {
    let url: URL
    let publicKey: String

    // Only the Release workflow builds the app with a key; every other build leaves it empty and never checks.
    init?(info: [String: Any]) {
        guard let key = (info["SUPublicEDKey"] as? String)?.trimmingCharacters(in: .whitespacesAndNewlines),
              Data(base64Encoded: key)?.count == 32,
              let address = info["SUFeedURL"] as? String,
              let url = URL(string: address), let host = url.host()?.lowercased(),
              Self.isSecure(scheme: url.scheme?.lowercased(), host: host)
        else { return nil }
        self.url = url
        publicKey = key
    }

    // Plain http only reaches this Mac, where scripts/package.sh points a test build's feed; the release's feed is https.
    private static func isSecure(scheme: String?, host: String) -> Bool {
        switch scheme {
        case "https": return true
        case "http":
            let octets = host.split(separator: ".", omittingEmptySubsequences: false)
            return host == "localhost" || host == "::1" || octets.count == 4 && octets[0] == "127" && octets.allSatisfy { UInt8($0) != nil }
        default: return false
        }
    }
}

@MainActor
final class Updates {
    let controller: SPUStandardUpdaterController?

    init(info: [String: Any] = Bundle.main.infoDictionary ?? [:], startingUpdater: Bool = true) {
        controller = UpdateFeed(info: info) == nil
            ? nil
            : SPUStandardUpdaterController(startingUpdater: startingUpdater, updaterDelegate: nil, userDriverDelegate: nil)
    }
}
