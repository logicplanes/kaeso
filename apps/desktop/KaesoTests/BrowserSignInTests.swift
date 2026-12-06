import AuthenticationServices
import CryptoKit
import XCTest
@testable import Kaeso

final class BrowserSignInPKCETests: XCTestCase {
    // RFC 7636 appendix B.
    private let octets: [UInt8] = [
        116, 24, 223, 180, 151, 153, 224, 37, 79, 250, 96, 125, 216, 173, 187, 186,
        22, 212, 37, 77, 105, 214, 191, 240, 91, 88, 5, 88, 83, 132, 141, 121,
    ]

    func testTheVerifierOfTheRFCExampleIsItsOctetsInBase64URL() {
        XCTAssertEqual(Base64URL.encode(Data(octets)), "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk")
    }

    func testTheChallengeOfTheRFCExampleMatchesAppendixB() {
        XCTAssertEqual(PKCE(verifier: "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk").challenge, "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM")
    }

    func testAGeneratedVerifierIs43Base64URLCharactersAndNeverRepeats() throws {
        let first = try XCTUnwrap(PKCE.generate())
        let second = try XCTUnwrap(PKCE.generate())
        XCTAssertTrue(Base64URL.isEncoded(first.verifier, length: 43...43))
        XCTAssertTrue(Base64URL.isEncoded(first.challenge, length: 43...43))
        XCTAssertNotEqual(first.verifier, second.verifier)
        XCTAssertEqual(first.challenge, PKCE(verifier: first.verifier).challenge)
    }

    func testAStateIs16RandomBytesInBase64URL() throws {
        let attempt = try XCTUnwrap(BrowserSignInAttempt.begin(for: .northwind))
        let other = try XCTUnwrap(BrowserSignInAttempt.begin(for: .northwind))
        XCTAssertTrue(Base64URL.isEncoded(attempt.state, length: 22...22))
        XCTAssertNotEqual(attempt.state, other.state)
    }

    func testConstantTimeComparisonTellsEqualFromDifferent() {
        XCTAssertTrue(ConstantTime.equal("abcDEF-_12", "abcDEF-_12"))
        XCTAssertFalse(ConstantTime.equal("abcDEF-_12", "abcDEF-_13"))
        XCTAssertFalse(ConstantTime.equal("abc", "abcd"))
        XCTAssertFalse(ConstantTime.equal("", "a"))
    }
}

final class BrowserSignInCallbackTests: XCTestCase {
    private let code = String(repeating: "c", count: 43)
    private let state = "s1Q2w3E4r5T6y7U8i9O0pA"

    private func parse(_ text: String) -> BrowserSignInCallback? {
        URL(string: text).flatMap(BrowserSignInCallback.init)
    }

    func testAGoodCallbackGivesItsCodeAndState() {
        for text in ["kaeso://sign-in?code=\(code)&state=\(state)", "kaeso://sign-in?state=\(state)&code=\(code)"] {
            let callback = parse(text)
            XCTAssertEqual(callback?.code, code)
            XCTAssertEqual(callback?.state, state)
        }
    }

    func testAnotherSchemeOrHostIsRejected() {
        XCTAssertNil(parse("https://sign-in?code=\(code)&state=\(state)"))
        XCTAssertNil(parse("kaesox://sign-in?code=\(code)&state=\(state)"))
        XCTAssertNil(parse("kaeso://sign-out?code=\(code)&state=\(state)"))
        XCTAssertNil(parse("kaeso://kaeso.example.com?code=\(code)&state=\(state)"))
        XCTAssertNil(parse("kaeso:sign-in?code=\(code)&state=\(state)"))
    }

    func testMissingPartsAreRejected() {
        XCTAssertNil(parse("kaeso://sign-in?code=\(code)"))
        XCTAssertNil(parse("kaeso://sign-in?state=\(state)"))
        XCTAssertNil(parse("kaeso://sign-in?code=&state=\(state)"))
        XCTAssertNil(parse("kaeso://sign-in?code=\(code)&state="))
        XCTAssertNil(parse("kaeso://sign-in?code\(code)&state=\(state)"))
        XCTAssertNil(parse("kaeso://sign-in"))
        XCTAssertNil(parse("kaeso://sign-in?code=\(String(code.dropLast()))&state=\(state)"))
    }

    func testExtraPartsAreRejected() {
        XCTAssertNil(parse("kaeso://sign-in?code=\(code)&state=\(state)&next=/"))
        XCTAssertNil(parse("kaeso://sign-in?code=\(code)&code=\(code)&state=\(state)"))
        XCTAssertNil(parse("kaeso://sign-in?code=\(code)&state=\(state)&"))
        XCTAssertNil(parse("kaeso://sign-in/more?code=\(code)&state=\(state)"))
        XCTAssertNil(parse("kaeso://sign-in/?code=\(code)&state=\(state)"))
        XCTAssertNil(parse("kaeso://sign-in?code=\(code)&state=\(state)#more"))
        XCTAssertNil(parse("kaeso://sign-in:443?code=\(code)&state=\(state)"))
        XCTAssertNil(parse("kaeso://owner@sign-in?code=\(code)&state=\(state)"))
    }

    func testValuesOutsideBase64URLAreRejected() {
        XCTAssertNil(parse("kaeso://sign-in?code=\(code)%2B&state=\(state)"))
        XCTAssertNil(parse("kaeso://sign-in?code=\(code)&state=\(state)="))
        XCTAssertNil(parse("kaeso://sign-in?code=\(code)+&state=\(state)"))
    }

    func testAStateThatDiffersFromTheAttemptsGivesNoPage() throws {
        let attempt = BrowserSignInAttempt(instance: Instance.northwind.id, origin: Instance.northwind.url, pkce: PKCE(verifier: "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"), state: state)
        let other = "x1Q2w3E4r5T6y7U8i9O0pA"
        XCTAssertNil(attempt.callbackPage(for: try XCTUnwrap(URL(string: "kaeso://sign-in?code=\(code)&state=\(other)"))))
        XCTAssertNotNil(attempt.callbackPage(for: try XCTUnwrap(URL(string: "kaeso://sign-in?code=\(code)&state=\(state)"))))
    }
}

final class BrowserSignInPageAddressTests: XCTestCase {
    private let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"
    private let state = "s1Q2w3E4r5T6y7U8i9O0pA"

    private func attempt(_ origin: String) throws -> BrowserSignInAttempt {
        BrowserSignInAttempt(instance: UUID(), origin: try XCTUnwrap(URL(string: origin)), pkce: PKCE(verifier: verifier), state: state)
    }

    func testTheBrowserOpensTheAppPageWithTheChallengeAndStateInTheFragment() throws {
        let start = try XCTUnwrap(try attempt("https://kaeso.example.com").startURL)
        XCTAssertEqual(start.absoluteString, "https://kaeso.example.com/sign-in/app#challenge=E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM&state=\(state)")
        XCTAssertNil(start.query())
    }

    func testARecentSignInAsksForItInTheFragment() throws {
        let recent = BrowserSignInAttempt(instance: UUID(), origin: try XCTUnwrap(URL(string: "https://kaeso.example.com")), pkce: PKCE(verifier: verifier), state: state, recent: true)
        let start = try XCTUnwrap(recent.startURL)
        XCTAssertEqual(start.absoluteString, "https://kaeso.example.com/sign-in/app#challenge=E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM&state=\(state)&recent=1")
        let code = String(repeating: "C", count: 43)
        XCTAssertEqual(recent.result(for: try XCTUnwrap(URL(string: "kaeso://sign-in?code=\(code)&state=\(state)"))), .handoff(BrowserSignInHandoff(code: code, verifier: verifier)))
    }

    func testTheCallbackPageCarriesTheCodeAndVerifierInTheFragmentNotTheQuery() throws {
        let code = String(repeating: "C", count: 43)
        let page = try XCTUnwrap(try attempt("https://kaeso.example.com").callbackPage(for: try XCTUnwrap(URL(string: "kaeso://sign-in?code=\(code)&state=\(state)"))))
        XCTAssertEqual(page.absoluteString, "https://kaeso.example.com/sign-in/app-callback#code=\(code)&verifier=\(verifier)")
        XCTAssertNil(page.query())
        XCTAssertEqual(page.fragment(), "code=\(code)&verifier=\(verifier)")
    }

    func testAnInstanceOnTheLocalNetworkKeepsItsSchemeAndPort() throws {
        let start = try XCTUnwrap(try attempt("http://localhost:3000").startURL)
        XCTAssertEqual(start.scheme, "http")
        XCTAssertEqual(start.host(), "localhost")
        XCTAssertEqual(start.port, 3000)
        XCTAssertEqual(start.path(), "/sign-in/app")
    }
}

@MainActor
final class BrowserSignInSessionTests: XCTestCase {
    private var sessions: [FakeBrowserSession] = []
    private var presenter = FakePresenter()
    private var signedIn: [(UUID, BrowserSignInResult)] = []

    private func makeCoordinator() -> BrowserSignIn {
        let coordinator = BrowserSignIn(makeSession: { [unowned self] url, _, completion in
            let session = FakeBrowserSession(url: url, completion: completion)
            sessions.append(session)
            return session
        }, presenter: presenter)
        coordinator.onSignedIn = { [unowned self] id, page in signedIn.append((id, page)) }
        return coordinator
    }

    private func fragment(_ url: URL, _ name: String) -> String? {
        url.fragment()?.split(separator: "&").map { $0.split(separator: "=", maxSplits: 1).map(String.init) }.first { $0.first == name }?.last
    }

    func testARequestStartsOneSessionAtTheInstancesAppPage() throws {
        let coordinator = makeCoordinator()
        coordinator.start(for: .northwind, anchor: nil)
        let session = try XCTUnwrap(sessions.first)
        XCTAssertEqual(sessions.count, 1)
        XCTAssertEqual(session.started, 1)
        XCTAssertEqual(session.url.host(), "kaeso.example.com")
        XCTAssertEqual(session.url.path(), "/sign-in/app")
        XCTAssertEqual(coordinator.runningInstance, Instance.northwind.id)
        XCTAssertEqual(presenter.watched, 1)
    }

    func testASecondRequestWhileOneRunsBringsTheRunningOneForward() {
        let coordinator = makeCoordinator()
        coordinator.start(for: .northwind, anchor: nil)
        coordinator.start(for: .northwind, anchor: nil)
        XCTAssertEqual(sessions.count, 1)
        XCTAssertEqual(sessions.first?.cancelled, 0)
        XCTAssertEqual(presenter.broughtForward, 1)
    }

    func testARequestStartsAgainWhenTheRunningSessionCanNoLongerBeFound() {
        presenter.canBringForward = false
        let coordinator = makeCoordinator()
        coordinator.start(for: .northwind, anchor: nil)
        coordinator.start(for: .northwind, anchor: nil)
        XCTAssertEqual(sessions.count, 2)
        XCTAssertEqual(sessions.first?.cancelled, 1)
        XCTAssertEqual(sessions.last?.started, 1)
    }

    func testARecentSignInReplacesARunningSignInAndTheOtherWayRound() {
        let coordinator = makeCoordinator()
        coordinator.start(for: .northwind, anchor: nil)
        coordinator.start(for: .northwind, anchor: nil, recent: true)
        XCTAssertEqual(sessions.count, 2)
        XCTAssertEqual(sessions.first?.cancelled, 1)
        XCTAssertEqual(presenter.broughtForward, 0)
        coordinator.start(for: .northwind, anchor: nil, recent: true)
        XCTAssertEqual(sessions.count, 2)
        XCTAssertEqual(presenter.broughtForward, 1)
        coordinator.start(for: .northwind, anchor: nil)
        XCTAssertEqual(sessions.count, 3)
        XCTAssertEqual(sessions[1].cancelled, 1)
    }

    func testARecentSignInOpensTheAppPageAskingForARecentOne() throws {
        let coordinator = makeCoordinator()
        coordinator.start(for: .northwind, anchor: nil, recent: true)
        let session = try XCTUnwrap(sessions.first)
        XCTAssertEqual(session.url.path(), "/sign-in/app")
        XCTAssertEqual(fragment(session.url, "recent"), "1")
    }

    func testARecentSignInHandsBackTheCodeAndVerifierInsteadOfAPage() throws {
        let coordinator = makeCoordinator()
        coordinator.start(for: .northwind, anchor: nil, recent: true)
        let session = try XCTUnwrap(sessions.first)
        let state = try XCTUnwrap(fragment(session.url, "state"))
        let challenge = try XCTUnwrap(fragment(session.url, "challenge"))
        let code = String(repeating: "k", count: 43)
        session.completion(URL(string: "kaeso://sign-in?code=\(code)&state=\(state)"), nil)

        let (id, result) = try XCTUnwrap(signedIn.first)
        guard case .handoff(let handoff) = result else { return XCTFail("a recent sign-in hands the code to the page") }
        XCTAssertEqual(id, Instance.northwind.id)
        XCTAssertEqual(handoff.code, code)
        XCTAssertEqual(PKCE(verifier: handoff.verifier).challenge, challenge)
        XCTAssertNil(coordinator.runningInstance)
    }

    func testARecentSignInWithAnotherStateHandsBackNothing() throws {
        let coordinator = makeCoordinator()
        coordinator.start(for: .northwind, anchor: nil, recent: true)
        try XCTUnwrap(sessions.first).completion(URL(string: "kaeso://sign-in?code=\(String(repeating: "k", count: 43))&state=x1Q2w3E4r5T6y7U8i9O0pA"), nil)
        XCTAssertTrue(signedIn.isEmpty)
    }

    func testAnotherInstanceReplacesTheRunningSession() {
        let coordinator = makeCoordinator()
        coordinator.start(for: .northwind, anchor: nil)
        coordinator.start(for: .contoso, anchor: nil)
        XCTAssertEqual(sessions.count, 2)
        XCTAssertEqual(sessions.first?.cancelled, 1)
        XCTAssertEqual(coordinator.runningInstance, Instance.contoso.id)
        sessions.first?.completion(nil, ASWebAuthenticationSessionError(.canceledLogin))
        XCTAssertEqual(coordinator.runningInstance, Instance.contoso.id)
    }

    func testAGoodCallbackOpensTheCallbackPageForTheInstanceThatStartedIt() throws {
        let coordinator = makeCoordinator()
        coordinator.start(for: .northwind, anchor: nil)
        let session = try XCTUnwrap(sessions.first)
        let state = try XCTUnwrap(fragment(session.url, "state"))
        let challenge = try XCTUnwrap(fragment(session.url, "challenge"))
        let code = String(repeating: "k", count: 43)
        session.completion(URL(string: "kaeso://sign-in?code=\(code)&state=\(state)"), nil)

        let (id, result) = try XCTUnwrap(signedIn.first)
        guard case .page(let page) = result else { return XCTFail("a sign-in loads the callback page") }
        XCTAssertEqual(id, Instance.northwind.id)
        XCTAssertEqual(page.host(), "kaeso.example.com")
        XCTAssertEqual(page.path(), "/sign-in/app-callback")
        XCTAssertNil(page.query())
        XCTAssertEqual(fragment(page, "code"), code)
        XCTAssertEqual(PKCE(verifier: try XCTUnwrap(fragment(page, "verifier"))).challenge, challenge)
        XCTAssertNil(coordinator.runningInstance)
        XCTAssertEqual(presenter.stopped, 1)
    }

    func testTheStateWorksOnce() throws {
        let coordinator = makeCoordinator()
        coordinator.start(for: .northwind, anchor: nil)
        let session = try XCTUnwrap(sessions.first)
        let callback = URL(string: "kaeso://sign-in?code=\(String(repeating: "k", count: 43))&state=\(try XCTUnwrap(fragment(session.url, "state")))")
        session.completion(callback, nil)
        session.completion(callback, nil)
        XCTAssertEqual(signedIn.count, 1)
    }

    func testACallbackWithAnotherStateOpensNothing() throws {
        let coordinator = makeCoordinator()
        coordinator.start(for: .northwind, anchor: nil)
        let session = try XCTUnwrap(sessions.first)
        session.completion(URL(string: "kaeso://sign-in?code=\(String(repeating: "k", count: 43))&state=x1Q2w3E4r5T6y7U8i9O0pA"), nil)
        XCTAssertTrue(signedIn.isEmpty)
        XCTAssertNil(coordinator.runningInstance)
    }

    func testCancellingOpensNothingAndAllowsANewAttempt() throws {
        let coordinator = makeCoordinator()
        coordinator.start(for: .northwind, anchor: nil)
        try XCTUnwrap(sessions.first).completion(nil, ASWebAuthenticationSessionError(.canceledLogin))
        XCTAssertTrue(signedIn.isEmpty)
        XCTAssertNil(coordinator.runningInstance)
        coordinator.start(for: .northwind, anchor: nil)
        XCTAssertEqual(sessions.count, 2)
        XCTAssertEqual(presenter.broughtForward, 0)
    }

    func testAnotherErrorOpensNothing() throws {
        let coordinator = makeCoordinator()
        coordinator.start(for: .northwind, anchor: nil)
        try XCTUnwrap(sessions.first).completion(nil, ASWebAuthenticationSessionError(.presentationContextInvalid))
        XCTAssertTrue(signedIn.isEmpty)
        XCTAssertNil(coordinator.runningInstance)
    }

    func testASessionThatDoesNotStartLeavesNothingRunning() {
        let coordinator = BrowserSignIn(makeSession: { url, _, completion in
            let session = FakeBrowserSession(url: url, completion: completion)
            session.starts = false
            return session
        }, presenter: presenter)
        coordinator.start(for: .northwind, anchor: nil)
        XCTAssertNil(coordinator.runningInstance)
        XCTAssertEqual(presenter.stopped, 1)
    }

    func testTheSessionIsAnchoredToTheInstancesWindow() throws {
        let window = NSWindow(contentRect: .zero, styleMask: [.titled], backing: .buffered, defer: true)
        window.isReleasedWhenClosed = false
        let coordinator = makeCoordinator()
        coordinator.start(for: .northwind, anchor: window)
        let system = try XCTUnwrap(BrowserSignIn.systemSession(url: try XCTUnwrap(URL(string: "https://kaeso.example.com/sign-in/app")), provider: coordinator) { _, _ in } as? ASWebAuthenticationSession)
        XCTAssertTrue(coordinator.presentationAnchor(for: system) === window)
    }

    func testTheSystemSessionSharesTheBrowsersSignInAndPresentsFromTheApp() throws {
        let coordinator = makeCoordinator()
        let session = try XCTUnwrap(BrowserSignIn.systemSession(url: try XCTUnwrap(URL(string: "https://kaeso.example.com/sign-in/app")), provider: coordinator) { _, _ in } as? ASWebAuthenticationSession)
        XCTAssertFalse(session.prefersEphemeralWebBrowserSession)
        XCTAssertTrue(session.presentationContextProvider === coordinator)
    }
}

@MainActor
final class FakeBrowserSession: BrowserSession {
    let url: URL
    let completion: BrowserSignIn.Completion
    var started = 0
    var cancelled = 0
    var starts = true

    init(url: URL, completion: @escaping BrowserSignIn.Completion) {
        self.url = url
        self.completion = completion
    }

    func start() -> Bool {
        started += 1
        return starts
    }

    func cancel() { cancelled += 1 }
}

@MainActor
final class FakePresenter: BrowserPresenting {
    var watched = 0
    var stopped = 0
    var broughtForward = 0
    var canBringForward = true

    func watch() { watched += 1 }
    func stop() { stopped += 1 }

    func bringForward() -> Bool {
        broughtForward += 1
        return canBringForward
    }
}

extension Instance {
    static let northwind = example("Northwind", url: "https://kaeso.example.com")
    static let contoso = example("Contoso", url: "https://contoso.example.com")

    static func example(_ name: String, url: String) -> Instance {
        Instance(id: UUID(), name: name, url: URL(string: url)!, addedAt: Date(timeIntervalSince1970: 0), lastOpenedAt: nil)
    }
}
