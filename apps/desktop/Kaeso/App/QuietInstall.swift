import AppKit
import CoreGraphics

// When a downloaded update may install while the app stays open. A relaunch must never take the page from someone
// reading or typing, so the app has to be in the background a while and nobody may be at the Mac; while one of its windows
// is on screen, where someone may be reading it, nobody may have been at the Mac for longer.
struct QuietTime: Equatable, Sendable {
    var away: TimeInterval = 10 * 60
    var idle: TimeInterval = 3 * 60
    var idleOnScreen: TimeInterval = 15 * 60

    func allows(_ moment: QuietInstaller.Moment, inBackgroundFor background: TimeInterval?) -> Bool {
        guard !moment.active, let background, background >= away else { return false }
        return moment.idle >= (moment.onScreen ? idleOnScreen : idle)
    }
}

@MainActor
final class QuietInstaller {
    struct Moment: Equatable, Sendable {
        var active: Bool
        // Seconds since anyone pressed a key, moved the pointer or scrolled, in any app.
        var idle: TimeInterval
        var onScreen: Bool
    }

    var time = QuietTime()
    // A page with a dialog open or text typed into it, or a download on its way, that a relaunch would lose.
    var isBusy: @MainActor () async -> Bool = { false }
    // Saves what the app shows, so it comes back the same after the relaunch.
    var prepare: @MainActor () -> Void = {}
    private let now: () -> Date
    private let moment: @MainActor () -> Moment
    private var install: (() -> Void)?
    private var backgroundSince: Date?
    private var checking = false
    private var timer: Timer?
    private var observers: [NSObjectProtocol] = []
    private let interval: TimeInterval?

    init(
        now: @escaping () -> Date = Date.init,
        moment: @escaping @MainActor () -> Moment = QuietInstaller.current,
        center: NotificationCenter = .default,
        every interval: TimeInterval? = 60
    ) {
        self.now = now
        self.moment = moment
        self.interval = interval
        backgroundSince = moment().active ? nil : now()
        observers = [
            center.addObserver(forName: NSApplication.didResignActiveNotification, object: nil, queue: .main) { [weak self] _ in
                MainActor.assumeIsolated { self?.backgroundSince = self?.now() }
            },
            center.addObserver(forName: NSApplication.didBecomeActiveNotification, object: nil, queue: .main) { [weak self] _ in
                MainActor.assumeIsolated { self?.backgroundSince = nil }
            },
        ]
    }

    var isWaiting: Bool { install != nil }

    func ready(_ install: @escaping () -> Void) {
        self.install = install
        guard let interval, timer == nil else { return }
        let timer = Timer(timeInterval: interval, repeats: true) { [weak self] _ in
            Task { @MainActor in await self?.tick() }
        }
        timer.tolerance = interval / 4
        RunLoop.main.add(timer, forMode: .common)
        self.timer = timer
    }

    // The install handler stays: when the app doesn't quit after all, the next quiet moment tries again.
    func tick() async {
        guard let install, !checking, isQuiet else { return }
        checking = true
        defer { checking = false }
        guard !(await isBusy()), isQuiet else { return }
        prepare()
        install()
    }

    private var isQuiet: Bool {
        time.allows(moment(), inBackgroundFor: backgroundSince.map { now().timeIntervalSince($0) })
    }

    static func current() -> Moment {
        Moment(
            active: NSApp.isActive,
            idle: secondsSinceInput(),
            onScreen: NSApp.windows.contains { $0.isVisible && !$0.isMiniaturized && $0.occlusionState.contains(.visible) }
        )
    }

    private static let inputs: [CGEventType] = [.keyDown, .flagsChanged, .mouseMoved, .leftMouseDown, .rightMouseDown, .otherMouseDown, .leftMouseDragged, .scrollWheel]

    static func secondsSinceInput() -> TimeInterval {
        inputs.map { CGEventSource.secondsSinceLastEventType(.hidSystemState, eventType: $0) }.min() ?? 0
    }
}
