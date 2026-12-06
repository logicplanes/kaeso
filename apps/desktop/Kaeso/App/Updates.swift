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
              let url = URL(string: address), url.scheme == "https", url.host() != nil
        else { return nil }
        self.url = url
        publicKey = key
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
