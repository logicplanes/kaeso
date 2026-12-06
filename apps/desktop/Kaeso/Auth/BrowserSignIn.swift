import AppKit
import AuthenticationServices
import CryptoKit
import Security

enum Base64URL {
    private static let alphabet = Set("ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_".utf8)

    static func encode(_ data: Data) -> String {
        data.base64EncodedString()
            .replacingOccurrences(of: "+", with: "-")
            .replacingOccurrences(of: "/", with: "_")
            .replacingOccurrences(of: "=", with: "")
    }

    static func isEncoded(_ text: some StringProtocol, length: ClosedRange<Int>) -> Bool {
        length.contains(text.utf8.count) && text.utf8.allSatisfy(alphabet.contains)
    }
}

enum SecureRandom {
    static func bytes(_ count: Int) -> Data? {
        var bytes = [UInt8](repeating: 0, count: count)
        guard SecRandomCopyBytes(kSecRandomDefault, count, &bytes) == errSecSuccess else { return nil }
        return Data(bytes)
    }
}

enum ConstantTime {
    // The state is what stops a forged callback; a comparison that stops at the first wrong byte would tell an attacker how much of a guess was right.
    static func equal(_ a: String, _ b: String) -> Bool {
        let left = Array(a.utf8)
        let right = Array(b.utf8)
        guard left.count == right.count else { return false }
        var difference: UInt8 = 0
        for index in left.indices { difference |= left[index] ^ right[index] }
        return difference == 0
    }
}

struct PKCE: Equatable, Sendable {
    let verifier: String
    let challenge: String

    init(verifier: String) {
        self.verifier = verifier
        challenge = Base64URL.encode(Data(SHA256.hash(data: Data(verifier.utf8))))
    }

    // RFC 7636 section 4.1: 32 random octets, which base64url turns into a 43-character verifier.
    static func generate() -> PKCE? {
        SecureRandom.bytes(32).map { PKCE(verifier: Base64URL.encode($0)) }
    }
}

struct BrowserSignInCallback: Equatable, Sendable {
    let code: String
    let state: String

    init?(_ url: URL) {
        guard let parts = URLComponents(url: url, resolvingAgainstBaseURL: false),
              parts.scheme?.lowercased() == BrowserSignInAttempt.scheme,
              parts.percentEncodedHost?.lowercased() == "sign-in",
              parts.percentEncodedUser == nil, parts.percentEncodedPassword == nil, parts.port == nil,
              parts.percentEncodedPath.isEmpty, parts.percentEncodedFragment == nil,
              let query = parts.percentEncodedQuery
        else { return nil }
        var values: [String: String] = [:]
        for pair in query.split(separator: "&", omittingEmptySubsequences: false) {
            let field = pair.split(separator: "=", maxSplits: 1, omittingEmptySubsequences: false).map(String.init)
            guard field.count == 2, field[0] == "code" || field[0] == "state", values[field[0]] == nil else { return nil }
            values[field[0]] = field[1]
        }
        guard let code = values["code"], let state = values["state"],
              Base64URL.isEncoded(code, length: 43...512), Base64URL.isEncoded(state, length: 16...128)
        else { return nil }
        self.code = code
        self.state = state
    }
}

struct BrowserSignInHandoff: Equatable, Sendable {
    let code: String
    let verifier: String
}

enum BrowserSignInResult: Equatable, Sendable {
    // A sign-in loads the console's callback page, which exchanges the code.
    case page(URL)
    // A recent sign-in hands the code to the dialog that asked, so the person keeps the page and the action they were in.
    case handoff(BrowserSignInHandoff)
}

struct BrowserSignInAttempt: Sendable {
    static let scheme = "kaeso"

    let id: UUID
    let instance: UUID
    let origin: URL
    let pkce: PKCE
    let state: String
    let recent: Bool

    init(id: UUID = UUID(), instance: UUID, origin: URL, pkce: PKCE, state: String, recent: Bool = false) {
        self.id = id
        self.instance = instance
        self.origin = origin
        self.pkce = pkce
        self.state = state
        self.recent = recent
    }

    static func begin(for instance: Instance, recent: Bool = false) -> BrowserSignInAttempt? {
        guard let pkce = PKCE.generate(), let state = SecureRandom.bytes(16).map(Base64URL.encode) else { return nil }
        return BrowserSignInAttempt(instance: instance.id, origin: instance.url, pkce: pkce, state: state, recent: recent)
    }

    var startURL: URL? {
        page("/sign-in/app", fragment: "challenge=\(pkce.challenge)&state=\(state)" + (recent ? "&recent=1" : ""))
    }

    // The code and the verifier travel in the fragment, which never reaches a server or its access log.
    func callbackPage(for callback: URL) -> URL? {
        guard let reply = reply(to: callback) else { return nil }
        return page("/sign-in/app-callback", fragment: "code=\(reply.code)&verifier=\(pkce.verifier)")
    }

    func result(for callback: URL) -> BrowserSignInResult? {
        guard recent else { return callbackPage(for: callback).map(BrowserSignInResult.page) }
        return reply(to: callback).map { .handoff(BrowserSignInHandoff(code: $0.code, verifier: pkce.verifier)) }
    }

    private func reply(to callback: URL) -> BrowserSignInCallback? {
        guard let reply = BrowserSignInCallback(callback), ConstantTime.equal(reply.state, state) else { return nil }
        return reply
    }

    private func page(_ path: String, fragment: String) -> URL? {
        guard var parts = URLComponents(url: origin, resolvingAgainstBaseURL: false) else { return nil }
        parts.user = nil
        parts.password = nil
        parts.path = path
        parts.query = nil
        parts.percentEncodedFragment = fragment
        return parts.url
    }
}

@MainActor
protocol BrowserSession: AnyObject {
    func start() -> Bool
    func cancel()
}

extension ASWebAuthenticationSession: BrowserSession {}

@MainActor
protocol BrowserPresenting: AnyObject {
    func watch()
    func stop()
    func bringForward() -> Bool
}

@MainActor
final class BrowserSignIn: NSObject, ASWebAuthenticationPresentationContextProviding {
    typealias Completion = @Sendable (URL?, (any Error)?) -> Void
    typealias SessionFactory = @MainActor (URL, BrowserSignIn, @escaping Completion) -> BrowserSession

    var onSignedIn: (UUID, BrowserSignInResult) -> Void = { _, _ in }
    private let makeSession: SessionFactory
    private let presenter: BrowserPresenting
    private var running: Running?

    private struct Running {
        let attempt: BrowserSignInAttempt
        let session: BrowserSession
        weak var anchor: NSWindow?
    }

    init(makeSession: @escaping SessionFactory = BrowserSignIn.systemSession, presenter: BrowserPresenting = BrowserPresenter()) {
        self.makeSession = makeSession
        self.presenter = presenter
    }

    var runningInstance: UUID? { running?.attempt.instance }

    func start(for instance: Instance, anchor: NSWindow?, recent: Bool = false) {
        if let current = running {
            if current.attempt.instance == instance.id, current.attempt.recent == recent, presenter.bringForward() { return }
            running = nil
            presenter.stop()
            current.session.cancel()
        }
        guard let attempt = BrowserSignInAttempt.begin(for: instance, recent: recent), let url = attempt.startURL else {
            Log.auth.error("could not prepare a browser sign-in")
            return
        }
        let id = attempt.id
        let session = makeSession(url, self) { [weak self] callback, error in
            let deliver = { @MainActor in self?.finish(id, callback: callback, error: error) }
            if Thread.isMainThread { MainActor.assumeIsolated(deliver) } else { Task { @MainActor in deliver() } }
        }
        running = Running(attempt: attempt, session: session, anchor: anchor)
        presenter.watch()
        guard session.start() else {
            running = nil
            presenter.stop()
            Log.auth.error("the browser sign-in did not start")
            return
        }
    }

    private func finish(_ id: UUID, callback: URL?, error: (any Error)?) {
        guard let attempt = running?.attempt, attempt.id == id else { return }
        running = nil
        presenter.stop()
        if let error {
            let failure = error as NSError
            if failure.domain == ASWebAuthenticationSessionErrorDomain && failure.code == ASWebAuthenticationSessionError.Code.canceledLogin.rawValue { return }
            Log.auth.error("the browser sign-in failed: \(failure.domain, privacy: .public) \(failure.code, privacy: .public)")
            return
        }
        guard let callback, let result = attempt.result(for: callback) else {
            Log.auth.error("the browser sign-in returned an address that does not belong to it")
            return
        }
        onSignedIn(attempt.instance, result)
    }

    func presentationAnchor(for session: ASWebAuthenticationSession) -> ASPresentationAnchor {
        running?.anchor ?? NSApp.keyWindow ?? NSApp.mainWindow ?? NSWindow()
    }

    static func systemSession(url: URL, provider: BrowserSignIn, completion: @escaping Completion) -> BrowserSession {
        let session: ASWebAuthenticationSession
        if #available(macOS 14.4, *) {
            session = ASWebAuthenticationSession(url: url, callback: .customScheme(BrowserSignInAttempt.scheme), completionHandler: completion)
        } else {
            session = ASWebAuthenticationSession(url: url, callbackURLScheme: BrowserSignInAttempt.scheme, completionHandler: completion)
        }
        // A person already signed in to the install in their browser only confirms; an ephemeral session would make them sign in again every time.
        session.prefersEphemeralWebBrowserSession = false
        session.presentationContextProvider = provider
        return session
    }
}

// The session has no way to bring itself forward, so the app remembers which browser came forward when it started:
// the default browser where it supports these sessions, Safari where it doesn't.
@MainActor
final class BrowserPresenter: BrowserPresenting {
    private var browser: NSRunningApplication?
    private var observer: (any NSObjectProtocol)?

    func watch() {
        stop()
        observer = NSWorkspace.shared.notificationCenter.addObserver(forName: NSWorkspace.didActivateApplicationNotification, object: nil, queue: .main) { [weak self] note in
            let pid = (note.userInfo?[NSWorkspace.applicationUserInfoKey] as? NSRunningApplication)?.processIdentifier
            MainActor.assumeIsolated { self?.activated(pid) }
        }
    }

    func stop() {
        if let observer { NSWorkspace.shared.notificationCenter.removeObserver(observer) }
        observer = nil
        browser = nil
    }

    func bringForward() -> Bool {
        guard let app = browser.flatMap({ $0.isTerminated ? nil : $0 }) ?? Self.runningDefaultBrowser() else { return false }
        return app.activate(from: .current, options: [])
    }

    private func activated(_ pid: pid_t?) {
        guard browser == nil, let pid, pid != ProcessInfo.processInfo.processIdentifier,
              let app = NSRunningApplication(processIdentifier: pid), Self.opensWebPages(app)
        else { return }
        browser = app
        if let observer { NSWorkspace.shared.notificationCenter.removeObserver(observer) }
        observer = nil
    }

    private static let webPage = URL(string: "https://kaeso.example.com")

    private static func opensWebPages(_ app: NSRunningApplication) -> Bool {
        guard let bundle = app.bundleURL?.standardizedFileURL, let webPage else { return false }
        return NSWorkspace.shared.urlsForApplications(toOpen: webPage).contains { $0.standardizedFileURL == bundle }
    }

    private static func runningDefaultBrowser() -> NSRunningApplication? {
        let preferred = webPage.flatMap { NSWorkspace.shared.urlForApplication(toOpen: $0) }.flatMap { Bundle(url: $0)?.bundleIdentifier }
        for id in [preferred, "com.apple.Safari"].compactMap({ $0 }) {
            if let app = NSRunningApplication.runningApplications(withBundleIdentifier: id).first(where: { !$0.isTerminated }) { return app }
        }
        return nil
    }
}
