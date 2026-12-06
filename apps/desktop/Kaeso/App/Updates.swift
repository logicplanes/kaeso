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
protocol AutomaticUpdates: AnyObject {
    var automaticallyChecksForUpdates: Bool { get set }
    var automaticallyDownloadsUpdates: Bool { get set }
}

extension SPUUpdater: AutomaticUpdates {}

@MainActor
final class Updates: NSObject, SPUUpdaterDelegate {
    private(set) var controller: SPUStandardUpdaterController?
    let quiet: QuietInstaller

    init(info: [String: Any] = Bundle.main.infoDictionary ?? [:], startingUpdater: Bool = true, quiet: QuietInstaller = QuietInstaller()) {
        self.quiet = quiet
        super.init()
        guard UpdateFeed(info: info) != nil else { return }
        let controller = SPUStandardUpdaterController(startingUpdater: false, updaterDelegate: self, userDriverDelegate: nil)
        self.controller = controller
        guard startingUpdater else { return }
        Self.turnOn(controller.updater)
        controller.startUpdater()
    }

    // Info.plist's keys are only defaults: an answer to an earlier version's question is stored, and would win.
    static func turnOn(_ updater: AutomaticUpdates) {
        updater.automaticallyChecksForUpdates = true
        updater.automaticallyDownloadsUpdates = true
    }

    func updater(_ updater: SPUUpdater, willInstallUpdateOnQuit item: SUAppcastItem, immediateInstallationBlock immediateInstallHandler: @escaping () -> Void) -> Bool {
        quiet.ready(immediateInstallHandler)
        return true
    }
}
