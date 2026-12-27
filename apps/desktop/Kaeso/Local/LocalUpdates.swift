import Combine
import Foundation

// Installs new releases on the installs whose owner chose that, one at a time: a new gateway takes the console, and what runs
// through it, away for a while. The apps for Windows and Linux wait for the same moment.
@MainActor
final class LocalUpdates {
    let quiet: QuietInstaller
    private let store: InstanceStore
    private let host: LocalHost
    private let now: () -> Date
    private var looked: Date?
    // What was tried once, so a release that doesn't start isn't installed again every minute.
    private var tried: [InstallName: String] = [:]
    private var subscription: AnyCancellable?

    static let time = QuietTime(away: 10 * 60, idle: 0, idleOnScreen: 0)
    private static let looksEvery: TimeInterval = 60 * 60

    init(store: InstanceStore, host: LocalHost, quiet: QuietInstaller = QuietInstaller(), now: @escaping () -> Date = Date.init) {
        self.store = store
        self.host = host
        self.quiet = quiet
        self.now = now
        quiet.time = Self.time
        subscription = store.$instances.sink { [weak self] instances in
            guard let self else { return }
            quiet.paused = !instances.contains { $0.install != nil && $0.updatesItself == true }
            if !quiet.paused, !quiet.isWaiting { quiet.ready { [weak self] in Task { await self?.moment() } } }
        }
    }

    // The command itself asks for the newest release only every six hours.
    func moment() async {
        guard host.works.isEmpty else { return }
        if looked.map({ now().timeIntervalSince($0) >= Self.looksEvery }) ?? true {
            looked = now()
            await host.look()
        }
        guard host.works.isEmpty, let (name, version) = next else { return }
        tried[name] = version
        host.update(name, automatic: true)
    }

    private var next: (InstallName, String)? {
        for instance in store.instances where instance.updatesItself == true {
            guard let name = instance.install, let install = host[name], install.state == .running, install.updater != true, let version = install.update else { continue }
            if tried[name] != version { return (name, version) }
        }
        return nil
    }
}
