import WebKit
import XCTest
@testable import Kaeso

final class BrowserSignInMessageTests: XCTestCase {
    func testTheConsoleAsksForABrowserSignIn() {
        XCTAssertEqual(ShellMessage(["type": "browser-sign-in"]), .browserSignIn(recent: false))
        XCTAssertEqual(ShellMessage(["type": "browser-sign-in", "next": "/orgs"]), .browserSignIn(recent: false))
        XCTAssertNil(ShellMessage(["type": "browser-sign-out"]))
        XCTAssertNil(ShellMessage("browser-sign-in"))
    }

    func testTheRecentSignInDialogAsksForARecentOne() {
        XCTAssertEqual(ShellMessage(["type": "browser-sign-in", "recent": true]), .browserSignIn(recent: true))
        XCTAssertEqual(ShellMessage(["type": "browser-sign-in", "recent": false]), .browserSignIn(recent: false))
        XCTAssertEqual(ShellMessage(["type": "browser-sign-in", "recent": "yes"]), .browserSignIn(recent: false))
    }

    func testOnlyTheInstancesOwnPagesMayAskForIt() {
        XCTAssertTrue(ShellMessage.browserSignIn(recent: false).needsInstanceOrigin)
        XCTAssertTrue(ShellMessage.browserSignIn(recent: true).needsInstanceOrigin)
    }

    func testTheCodeEventCarriesTheCodeAndVerifierAsJSONStrings() {
        let script = ShellScript.signInCodeEvent(BrowserSignInHandoff(code: "abc", verifier: "x\"y"), at: URL(string: "https://kaeso.example.com")!)
        XCTAssertTrue(script.hasSuffix(#"{ window.dispatchEvent(new CustomEvent("kaeso:shell", { detail: {"type":"sign-in-code","code":"abc","verifier":"x\"y"} })); }"#), script)
    }
}

@MainActor
final class BrowserSignInPageTests: XCTestCase {
    private var pages: [InstancePage] = []
    private var opened: [URL] = []

    override func tearDown() async throws {
        for page in pages {
            page.webView.stopLoading()
            try? await WKWebsiteDataStore.remove(forIdentifier: page.instance.id)
        }
        pages.removeAll()
    }

    private func makePage(methods: AuthMethodsReader) -> InstancePage {
        let page = InstancePage(
            instance: .example("Northwind", url: "https://kaeso.example.com"),
            geometry: ShellGeometry(titlebar: 52, leading: 120),
            appearance: ShellAppearance(sidebar: "solid", transparency: 0, styles: ["solid"]),
            methods: methods
        )
        pages.append(page)
        return page
    }

    private static func answering(_ handoff: Bool) -> AuthMethodsReader {
        AuthMethodsReader { request in
            let body = Data(#"{"password":true,"magic_link":true,"app_handoff":\#(handoff)}"#.utf8)
            return (body, HTTPURLResponse(url: request.url!, statusCode: 200, httpVersion: nil, headerFields: nil)!)
        }
    }

    func testTheSignInPageOfTheInstanceStartsABrowserSession() async throws {
        let page = makePage(methods: Self.answering(true))
        let started = expectation(description: "a browser session starts")
        let coordinator = BrowserSignIn(makeSession: { [unowned self] url, _, completion in
            opened.append(url)
            started.fulfill()
            return FakeBrowserSession(url: url, completion: completion)
        }, presenter: FakePresenter())
        let delegate = RecordingPageDelegate()
        delegate.onBrowserSignIn = { coordinator.start(for: $0.instance, anchor: $0.window, recent: $1) }
        page.delegate = delegate

        page.webView.loadHTMLString(#"<script>window.kaesoShell.post({ type: "browser-sign-in" })</script>"#, baseURL: URL(string: "https://kaeso.example.com/sign-in"))
        await fulfillment(of: [started], timeout: 20)

        let url = try XCTUnwrap(opened.first)
        XCTAssertEqual(url.host(), "kaeso.example.com")
        XCTAssertEqual(url.path(), "/sign-in/app")
        XCTAssertTrue(url.fragment()?.hasPrefix("challenge=") ?? false)
        XCTAssertEqual(coordinator.runningInstance, page.instance.id)
    }

    func testAnotherSitesPageCannotStartIt() async {
        let page = makePage(methods: Self.answering(true))
        let delegate = RecordingPageDelegate()
        let themed = expectation(description: "the page's later message arrives")
        themed.assertForOverFulfill = false
        delegate.onChange = { if $0.theme == "dark" { themed.fulfill() } }
        page.delegate = delegate

        page.webView.loadHTMLString(
            #"<script>window.kaesoShell.post({ type: "browser-sign-in" }); window.kaesoShell.post({ type: "theme", value: "dark" })</script>"#,
            baseURL: URL(string: "https://idp.example.com/sign-in")
        )
        await fulfillment(of: [themed], timeout: 20)
        XCTAssertEqual(delegate.browserSignIns, 0)
    }

    func testASignInPageLeavingForItsIdentityProviderSignsInThroughTheBrowserInstead() async {
        let page = makePage(methods: Self.answering(true))
        let delegate = RecordingPageDelegate()
        let requested = expectation(description: "the browser sign-in is requested")
        delegate.onBrowserSignIn = { _, recent in
            XCTAssertFalse(recent)
            requested.fulfill()
        }
        page.delegate = delegate

        page.webView.loadHTMLString(#"<script>location.assign("https://idp.example.com/authorize?state=abc")</script>"#, baseURL: URL(string: "https://kaeso.example.com/sign-in"))
        await fulfillment(of: [requested], timeout: 20)
        XCTAssertEqual(page.webView.url?.host(), "kaeso.example.com")
        XCTAssertNotEqual(page.mode, .foreign)
    }

    func testASignInPageNobodyCanUseYetNeedsTheSetupLink() async {
        for (setUp, needs) in [("false", true), ("true", false)] {
            let page = makePage(methods: AuthMethodsReader { request in
                (Data(#"{"set_up":\#(setUp)}"#.utf8), HTTPURLResponse(url: request.url!, statusCode: 200, httpVersion: nil, headerFields: nil)!)
            })
            let delegate = RecordingPageDelegate()
            let themed = expectation(description: "the page has loaded")
            themed.assertForOverFulfill = false
            let asked = expectation(description: "it needs the link")
            asked.assertForOverFulfill = false
            asked.isInverted = !needs
            delegate.onChange = {
                if $0.theme == "dark" { themed.fulfill() }
                if $0.needsSetupLink { asked.fulfill() }
            }
            page.delegate = delegate
            page.webView.loadHTMLString(#"<script>window.kaesoShell.post({ type: "theme", value: "dark" })</script>"#, baseURL: URL(string: "https://kaeso.example.com/sign-in"))
            await fulfillment(of: [themed], timeout: 20)
            await fulfillment(of: [asked], timeout: needs ? 20 : 0.5)
        }
    }

    func testTheInstallsMethodsAreReadOncePerLoadWithoutTheWebViewsCookies() async {
        let read = expectation(description: "the methods are read")
        let reader = AuthMethodsReader { request in
            XCTAssertEqual(request.url?.absoluteString, "https://kaeso.example.com/platform/v1/auth/methods")
            XCTAssertFalse(request.httpShouldHandleCookies)
            read.fulfill()
            throw URLError(.cannotFindHost)
        }
        _ = makePage(methods: reader)
        await fulfillment(of: [read], timeout: 10)
    }

    func testTheCallbackPageLoadsOnlyOnTheInstanceThatStartedIt() async throws {
        let page = makePage(methods: Self.answering(true))
        page.finishBrowserSignIn(.page(try XCTUnwrap(URL(string: "https://idp.example.com/sign-in/app-callback#code=a&verifier=b"))))
        XCTAssertNotEqual(page.webView.url?.host(), "idp.example.com")
        let callback = try XCTUnwrap(URL(string: "https://kaeso.example.com/sign-in/app-callback#code=a&verifier=b"))
        let loading = keyValueObservingExpectation(for: page.webView, keyPath: "URL", expectedValue: callback)
        page.finishBrowserSignIn(.page(callback))
        await fulfillment(of: [loading], timeout: 10)
    }

    private static let listener = #"<script>window.received = []; window.addEventListener("kaeso:shell", (e) => { if (e.detail.type === "sign-in-code") window.received.push(e.detail) })</script>"#

    private func load(_ page: InstancePage, at address: String) async throws {
        let base = try XCTUnwrap(URL(string: address))
        page.webView.loadHTMLString(Self.listener, baseURL: base)
        for _ in 0..<200 {
            let ready = try? await page.webView.evaluateJavaScript("Array.isArray(window.received)") as? Bool
            if ready == true, page.webView.url == base { return }
            try await Task.sleep(for: .milliseconds(50))
        }
        XCTFail("the page at \(address) did not load")
    }

    private func received(_ page: InstancePage) async throws -> String {
        let value = try await page.webView.evaluateJavaScript("JSON.stringify(window.received)")
        return try XCTUnwrap(value as? String)
    }

    func testARecentSignInHandsTheCodeToThePageWithoutLeavingIt() async throws {
        let page = makePage(methods: Self.answering(true))
        try await load(page, at: "https://kaeso.example.com/orgs/northwind/settings/keys")
        page.finishBrowserSignIn(.handoff(BrowserSignInHandoff(code: "the-code", verifier: "the-verifier")))
        let delivered = try await received(page)
        XCTAssertEqual(delivered, #"[{"type":"sign-in-code","code":"the-code","verifier":"the-verifier"}]"#)
        XCTAssertEqual(page.webView.url?.path(), "/orgs/northwind/settings/keys")
    }

    func testARecentSignInsCodeNeverReachesAnotherSite() async throws {
        let page = makePage(methods: Self.answering(true))
        try await load(page, at: "https://idp.example.com/authorize")
        page.finishBrowserSignIn(.handoff(BrowserSignInHandoff(code: "the-code", verifier: "the-verifier")))
        let delivered = try await received(page)
        XCTAssertEqual(delivered, "[]")
    }
}

@MainActor
final class RecordingPageDelegate: InstancePageDelegate {
    var browserSignIns = 0
    var onBrowserSignIn: (InstancePage, Bool) -> Void = { _, _ in }
    var onChange: (InstancePage) -> Void = { _ in }

    func pageDidChange(_ page: InstancePage) { onChange(page) }
    func pageRequestsSwitch(_ page: InstancePage) {}
    func page(_ page: InstancePage, choosesSidebar style: String?, transparency: Double?) {}

    var updates: [Bool] = []
    func page(_ page: InstancePage, choosesAutomaticUpdates automatic: Bool) { updates.append(automatic) }

    var updateChecks = 0
    func pageChecksForUpdates(_ page: InstancePage) { updateChecks += 1 }

    var installChoices: [Bool] = []
    func page(_ page: InstancePage, updatesItsInstallAutomatically automatic: Bool) { installChoices.append(automatic) }

    var installUpdates = 0
    func pageUpdatesItsInstall(_ page: InstancePage) { installUpdates += 1 }

    func pageRequestsBrowserSignIn(_ page: InstancePage, recent: Bool) {
        browserSignIns += 1
        onBrowserSignIn(page, recent)
    }
}
