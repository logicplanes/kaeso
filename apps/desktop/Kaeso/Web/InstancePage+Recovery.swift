import AppKit
import WebKit

@MainActor
final class PageRecovery {
    var expectsConsole = false
    fileprivate var attempt = 0
    fileprivate var retrying: Task<Void, Never>?
    fileprivate var revealing: Task<Void, Never>?
    fileprivate var network: NetworkMonitor.Observation?
    fileprivate var crashes: [Date] = []
    // A load the page started before it closed can still fail afterwards; a closed page doesn't start waiting again.
    fileprivate var closed = false

    // The console announces itself when it mounts; a page that has shown it before waits that long for it, so the window
    // doesn't flash the bare page first. A sign-in page says that it is one; another site's never announces anything and shows on load.
    nonisolated static func revealDelay(expectsConsole: Bool) -> Duration {
        expectsConsole ? .milliseconds(2500) : .milliseconds(150)
    }

    fileprivate func stop() {
        retrying?.cancel()
        retrying = nil
        network?.invalidate()
        network = nil
    }
}

extension InstancePage {
    var problem: PageProblem? { status.phase.problem }

    var isWaiting: Bool { recovery.retrying != nil || recovery.network != nil }

    var isRetrying: Bool {
        if case .retrying = status.phase { true } else { false }
    }

    // A load that breaks off after the page has shown keeps what's there; a navigation that never got going shows why.
    func recordFailure(_ error: Error, provisional: Bool) {
        guard let problem = PageProblem.classify(error), provisional || !revealed else { return }
        show(problem)
    }

    // A proxy's own error page for a console that's down says less than the app can, and it would end up under the window's buttons.
    func failsAtGateway(_ response: WKNavigationResponse) -> Bool {
        guard response.isForMainFrame, let http = response.response as? HTTPURLResponse, let url = http.url, instance.owns(url),
              let problem = PageProblem.gateway(status: http.statusCode)
        else { return false }
        show(problem)
        return true
    }

    // WebKit answers a load to a port no page may use with an empty page instead of an error, and the window would stay blank.
    func stoppedAtPort() -> Bool {
        guard !revealed, webView.url?.absoluteString == "about:blank" else { return false }
        show(.restrictedPort)
        return true
    }

    func contentProcessDidTerminate() {
        let now = Date()
        recovery.crashes = recovery.crashes.filter { now.timeIntervalSince($0) < CrashGuard.window } + [now]
        if CrashGuard.shouldGiveUp(after: recovery.crashes, now: now) { return show(.crashed) }
        if webView.url == nil { retry() } else { webView.reload() }
    }

    func revealAfterLoad() {
        recovery.revealing?.cancel()
        guard !revealed else { return }
        let delay = PageRecovery.revealDelay(expectsConsole: recovery.expectsConsole)
        recovery.revealing = Task { [weak self] in
            try? await Task.sleep(for: delay)
            guard !Task.isCancelled else { return }
            self?.reveal()
        }
    }

    func recovered() {
        recovery.revealing?.cancel()
        recovery.attempt = 0
        recovery.stop()
    }

    // Trying again keeps the explanation on screen until the page is back or fails anew, so nothing blinks in between.
    func retryAfterProblem() {
        guard let problem else { return retry() }
        recovery.retrying?.cancel()
        retry()
        status.phase = .retrying(problem)
    }

    // A closed page stops waiting, so its retries and its watch on the network don't outlive it.
    func stopRecovering() {
        recovery.closed = true
        recovery.revealing?.cancel()
        recovery.stop()
    }

    private func show(_ problem: PageProblem) {
        recovery.revealing?.cancel()
        revealed = false
        webView.alphaValue = 0
        // Retries that fail the same way change nothing on screen, so VoiceOver hears the problem once.
        let isNew = self.problem != problem
        status.phase = .failed(problem)
        if isNew, window?.isVisible == true { announce(problem.title(host: instance.host)) }
        scheduleRetry(for: problem)
        delegate?.pageDidChange(self)
    }

    private func scheduleRetry(for problem: PageProblem) {
        recovery.retrying?.cancel()
        recovery.retrying = nil
        guard !recovery.closed else { return }
        if problem.retriesWhenNetworkChanges, recovery.network == nil {
            recovery.network = NetworkMonitor.shared.observe { [weak self] _ in self?.retryIfStillFailing() }
        }
        guard problem.recovery != .manual else { return }
        let delay = RetrySchedule.delay(after: recovery.attempt)
        recovery.attempt += 1
        recovery.retrying = Task { [weak self] in
            try? await Task.sleep(for: .seconds(delay))
            guard !Task.isCancelled else { return }
            self?.retryIfStillFailing()
        }
    }

    private func retryIfStillFailing() {
        if problem != nil { retryAfterProblem() }
    }
}
