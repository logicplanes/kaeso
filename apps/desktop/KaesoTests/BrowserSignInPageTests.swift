import WebKit
import XCTest
@testable import Kaeso

final class BrowserSignInMessageTests: XCTestCase {
    func testTheConsoleAsksForABrowserSignIn() {
        XCTAssertEqual(ShellMessage(["type": "browser-sign-in"]), .browserSignIn)
        XCTAssertEqual(ShellMessage(["type": "browser-sign-in", "next": "/orgs"]), .browserSignIn)
        XCTAssertNil(ShellMessage(["type": "browser-sign-out"]))
        XCTAssertNil(ShellMessage("browser-sign-in"))
    }

    func testOnlyTheInstancesOwnPagesMayAskForIt() {
        XCTAssertTrue(ShellMessage.browserSignIn.needsInstanceOrigin)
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
        delegate.onBrowserSignIn = { coordinator.start(for: $0.instance, anchor: $0.window) }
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
        delegate.onBrowserSignIn = { _ in requested.fulfill() }
        page.delegate = delegate

        page.webView.loadHTMLString(#"<script>location.assign("https://idp.example.com/authorize?state=abc")</script>"#, baseURL: URL(string: "https://kaeso.example.com/sign-in"))
        await fulfillment(of: [requested], timeout: 20)
        XCTAssertEqual(page.webView.url?.host(), "kaeso.example.com")
        XCTAssertNotEqual(page.mode, .foreign)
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
        page.finishBrowserSignIn(at: try XCTUnwrap(URL(string: "https://idp.example.com/sign-in/app-callback#code=a&verifier=b")))
        XCTAssertNotEqual(page.webView.url?.host(), "idp.example.com")
        let callback = try XCTUnwrap(URL(string: "https://kaeso.example.com/sign-in/app-callback#code=a&verifier=b"))
        let loading = keyValueObservingExpectation(for: page.webView, keyPath: "URL", expectedValue: callback)
        page.finishBrowserSignIn(at: callback)
        await fulfillment(of: [loading], timeout: 10)
    }
}

@MainActor
final class RecordingPageDelegate: InstancePageDelegate {
    var browserSignIns = 0
    var onBrowserSignIn: (InstancePage) -> Void = { _ in }
    var onChange: (InstancePage) -> Void = { _ in }

    func pageDidChange(_ page: InstancePage) { onChange(page) }
    func pageRequestsSwitch(_ page: InstancePage) {}
    func page(_ page: InstancePage, choosesSidebar style: String?, transparency: Double?) {}

    func pageRequestsBrowserSignIn(_ page: InstancePage) {
        browserSignIns += 1
        onBrowserSignIn(page)
    }
}
