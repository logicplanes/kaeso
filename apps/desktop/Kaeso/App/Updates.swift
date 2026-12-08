import AppKit
import Combine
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

// Whether updates install by themselves, the default, or Sparkle asks first with the release notes. The app keeps the
// choice itself: Sparkle's own setting can still hold an answer to the question Sparkle asks when Info.plist sets no default.
@MainActor
final class UpdateChoice: ObservableObject {
    @Published var automatic: Bool { didSet { defaults.set(automatic, forKey: Self.key) } }
    let version: String
    private let defaults: UserDefaults
    private static let key = "updates.automatic"

    init(defaults: UserDefaults = .standard, version: String = "") {
        self.defaults = defaults
        self.version = version
        automatic = defaults.object(forKey: Self.key) as? Bool ?? true
    }

    var shellState: ShellUpdates { ShellUpdates(automatic: automatic, version: version) }

    // Sparkle checks either way: asking first needs a check to ask about, and a stored "no" must not stop checks silently.
    func apply(to updater: AutomaticUpdates) {
        updater.automaticallyChecksForUpdates = true
        if updater.automaticallyDownloadsUpdates != automatic { updater.automaticallyDownloadsUpdates = automatic }
    }

    // Sparkle's update window has its own "Automatically download and install updates in the future"; ticking it chooses too.
    func adopt(from updater: AutomaticUpdates) {
        if automatic != updater.automaticallyDownloadsUpdates { automatic = updater.automaticallyDownloadsUpdates }
    }
}

@MainActor
final class Updates: NSObject, SPUUpdaterDelegate {
    private(set) var controller: SPUStandardUpdaterController?
    private(set) var choice: UpdateChoice?
    let quiet: QuietInstaller
    private var following: AnyCancellable?
    private var sparkleChoice: NSKeyValueObservation?

    init(
        info: [String: Any] = Bundle.main.infoDictionary ?? [:],
        startingUpdater: Bool = true,
        quiet: QuietInstaller = QuietInstaller(),
        defaults: UserDefaults = .standard
    ) {
        self.quiet = quiet
        super.init()
        guard UpdateFeed(info: info) != nil else { return }
        let choice = UpdateChoice(defaults: defaults, version: info["CFBundleShortVersionString"] as? String ?? "")
        self.choice = choice
        let controller = SPUStandardUpdaterController(startingUpdater: false, updaterDelegate: self, userDriverDelegate: nil)
        self.controller = controller
        guard startingUpdater else {
            follow(choice, in: nil)
            return
        }
        let updater = controller.updater
        follow(choice, in: updater)
        sparkleChoice = updater.observe(\.automaticallyDownloadsUpdates) { [weak choice] updater, _ in
            MainActor.assumeIsolated { choice?.adopt(from: updater) }
        }
        controller.startUpdater()
    }

    // A person who chose to be asked first gets no relaunch they didn't ask for: an update downloaded before they chose so
    // installs when the app quits, or through Check for Updates….
    func follow(_ choice: UpdateChoice, in updater: AutomaticUpdates?) {
        if let updater { choice.apply(to: updater) }
        quiet.paused = !choice.automatic
        following = choice.$automatic.dropFirst().sink { [weak self, weak updater] automatic in
            self?.quiet.paused = !automatic
            if let updater, updater.automaticallyDownloadsUpdates != automatic { updater.automaticallyDownloadsUpdates = automatic }
        }
    }

    func checkForUpdates() {
        controller?.checkForUpdates(nil)
    }

    func updater(_ updater: SPUUpdater, willInstallUpdateOnQuit item: SUAppcastItem, immediateInstallationBlock immediateInstallHandler: @escaping () -> Void) -> Bool {
        quiet.ready(immediateInstallHandler)
        return true
    }
}
