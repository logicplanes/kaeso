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
        var idle: TimeInterval
        var onScreen: Bool
    }

    var time = QuietTime()
    var paused = false
    var isBusy: @MainActor () async -> Bool = { false }
    var prepare: @MainActor () -> Void = {}
    private let now: () -> Date
    private let moment: @MainActor () -> Moment?
    private var install: (() -> Void)?
    private var backgroundSince: Date?
    private var question = 0
    private var timer: Timer?
    private var observers: [NSObjectProtocol] = []
    private let interval: TimeInterval?

    init(
        now: @escaping () -> Date = Date.init,
        moment: @escaping @MainActor () -> Moment? = QuietInstaller.current,
        center: NotificationCenter = .default,
        every interval: TimeInterval? = 60
    ) {
        self.now = now
        self.moment = moment
        self.interval = interval
        backgroundSince = moment()?.active == true ? nil : now()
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

    // The install handler stays: when the app doesn't quit after all, the next quiet moment tries again. A page stuck in a
    // script answers every check it missed at once when it comes free, and only the newest answer counts.
    func tick() async {
        guard let install, !paused, isQuiet else { return }
        question += 1
        let asked = question
        let busy = await isBusy()
        guard asked == question, !busy, !paused, isQuiet else { return }
        prepare()
        install()
    }

    private var isQuiet: Bool {
        guard let moment = moment() else { return false }
        return time.allows(moment, inBackgroundFor: backgroundSince.map { now().timeIntervalSince($0) })
    }

    // The app delegate, and with it this installer, can be built before NSApplication.shared, while NSApp is still nil:
    // NSApp is implicitly unwrapped, so reading it unchecked would crash the launch.
    static func current() -> Moment? {
        moment(of: NSApp)
    }

    static func moment(of app: NSApplication?) -> Moment? {
        guard let app else { return nil }
        return Moment(
            active: app.isActive,
            idle: secondsSinceInput(),
            onScreen: app.windows.contains { $0.isVisible && !$0.isMiniaturized && $0.occlusionState.contains(.visible) }
        )
    }

    private static let inputs: [CGEventType] = [.keyDown, .flagsChanged, .mouseMoved, .leftMouseDown, .rightMouseDown, .otherMouseDown, .leftMouseDragged, .scrollWheel]

    static func secondsSinceInput() -> TimeInterval {
        inputs.map { CGEventSource.secondsSinceLastEventType(.hidSystemState, eventType: $0) }.min() ?? 0
    }
}
