import WebKit
import XCTest
@testable import Kaeso

@MainActor
final class WindowUpdatesTests: XCTestCase {
    private var harness: WindowHarness!
    private var pages: [InstancePage] = []

    override func tearDown() async throws {
        await harness?.tearDown()
        harness = nil
        for page in pages {
            page.webView.stopLoading()
            try? await WKWebsiteDataStore.remove(forIdentifier: page.instance.id)
        }
        pages.removeAll()
    }

    private func shown(in page: InstancePage) -> String {
        harness.evaluate("JSON.stringify(window.kaesoShell.updates ?? null)", in: page) as? String ?? ""
    }

    private func script(of page: InstancePage) -> String {
        page.webView.configuration.userContentController.userScripts.map(\.source).joined()
    }

    func testTheConsoleShowsAndSetsTheChoiceAndEveryInstanceFollows() throws {
        harness = WindowHarness(style: .solid, updatesItself: true)
        let northwind = harness.show(0)
        XCTAssertEqual(shown(in: northwind), #"{"automatic":true,"version":"9.4.2"}"#)
        let contoso = harness.show(1)
        XCTAssertEqual(shown(in: contoso), #"{"automatic":true,"version":"9.4.2"}"#)

        harness.evaluate(#"window.kaesoShell.post({ type: "updates", automatic: false })"#, in: contoso)
        harness.settle { harness.updates?.automatic == false }
        XCTAssertEqual(harness.updates?.automatic, false)
        harness.settle { shown(in: northwind) == #"{"automatic":false,"version":"9.4.2"}"# }
        XCTAssertEqual(shown(in: northwind), #"{"automatic":false,"version":"9.4.2"}"#, "the instance in the background hears the choice too")
        XCTAssertEqual(shown(in: contoso), #"{"automatic":false,"version":"9.4.2"}"#)
        XCTAssertTrue(script(of: northwind).contains(#"choose({"automatic":false,"version":"9.4.2"});"#), "a reload starts with the new choice")
        XCTAssertFalse(UpdateChoice(defaults: harness.suite.defaults).automatic, "the app launched again asks first")

        let fabrikam = harness.show(2)
        XCTAssertEqual(shown(in: fabrikam), #"{"automatic":false,"version":"9.4.2"}"#, "an instance opened later starts with it")
    }

    func testChoosingTheSameAgainSendsNothing() {
        harness = WindowHarness(style: .solid, updatesItself: true)
        let page = harness.show(0)
        harness.evaluate(#"window.heard = 0; window.addEventListener("kaeso:shell", (e) => { if (e.detail.type === "updates") window.heard += 1 })"#, in: page)
        harness.evaluate(#"window.kaesoShell.post({ type: "updates", automatic: true })"#, in: page)
        harness.evaluate(#"window.kaesoShell.post({ type: "updates", automatic: false })"#, in: page)
        harness.settle { shown(in: page) == #"{"automatic":false,"version":"9.4.2"}"# }
        XCTAssertEqual(shown(in: page), #"{"automatic":false,"version":"9.4.2"}"#)
        XCTAssertEqual(harness.evaluate("window.heard", in: page) as? Int, 1, "the page heard only the change")
    }

    func testABuildThatCantUpdateItselfOffersNoChoice() {
        harness = WindowHarness(style: .solid)
        let page = harness.show(0)
        XCTAssertEqual(shown(in: page), "null")
        XCTAssertFalse(script(of: page).contains("choose({"))
        harness.evaluate(#"window.kaesoShell.post({ type: "updates", automatic: false })"#, in: page)
        XCTAssertEqual(shown(in: page), "null")
    }

    func testOnlyTheInstancesOwnPageMayChoose() async {
        let page = InstancePage(
            instance: .example("Northwind", url: "https://kaeso.example.com"),
            geometry: ShellGeometry(titlebar: 52, leading: 120),
            appearance: ShellAppearance(sidebar: "solid", transparency: 0, styles: ["solid"]),
            updates: ShellUpdates(automatic: true),
            methods: AuthMethodsReader { _ in throw URLError(.cannotFindHost) }
        )
        pages.append(page)
        let delegate = RecordingPageDelegate()
        let themed = expectation(description: "the page's later message arrives")
        themed.assertForOverFulfill = false
        delegate.onChange = { if $0.theme == "dark" { themed.fulfill() } }
        page.delegate = delegate

        page.webView.loadHTMLString(
            #"<script>window.kaesoShell.post({ type: "updates", automatic: false }); window.kaesoShell.post({ type: "theme", value: "dark" })</script>"#,
            baseURL: URL(string: "https://idp.example.com/sign-in")
        )
        await fulfillment(of: [themed], timeout: 20)
        XCTAssertEqual(delegate.updates, [])
        let shown = try? await page.webView.evaluateJavaScript("typeof window.kaesoShell.updates") as? String
        XCTAssertEqual(shown, "undefined", "another site's page doesn't learn the app's version or choice")
    }

    func testTheInstancesPageReachesTheWindow() async {
        let page = InstancePage(
            instance: .example("Northwind", url: "https://kaeso.example.com"),
            geometry: ShellGeometry(titlebar: 52, leading: 120),
            appearance: ShellAppearance(sidebar: "solid", transparency: 0, styles: ["solid"]),
            updates: ShellUpdates(automatic: true),
            methods: AuthMethodsReader { _ in throw URLError(.cannotFindHost) }
        )
        pages.append(page)
        let delegate = RecordingPageDelegate()
        let themed = expectation(description: "the page's later message arrives")
        themed.assertForOverFulfill = false
        delegate.onChange = { if $0.theme == "dark" { themed.fulfill() } }
        page.delegate = delegate

        page.webView.loadHTMLString(
            #"<script>window.kaesoShell.post({ type: "updates", automatic: false }); window.kaesoShell.post({ type: "updates", automatic: 0 }); window.kaesoShell.post({ type: "theme", value: "dark" })</script>"#,
            baseURL: URL(string: "https://kaeso.example.com/settings/account/appearance")
        )
        await fulfillment(of: [themed], timeout: 20)
        XCTAssertEqual(delegate.updates, [false], "a number is no choice")
    }

    func testCheckForUpdatesInTheConsoleRunsTheAppsOwnCheck() {
        harness = WindowHarness(style: .solid, updatesItself: true)
        let page = harness.show(0)
        harness.evaluate(#"window.kaesoShell.post({ type: "check-for-updates" })"#, in: page)
        harness.settle { harness.commands.updateChecks == 1 }
        XCTAssertEqual(harness.commands.updateChecks, 1)
    }

    func testABuildThatCantUpdateItselfChecksNothing() {
        harness = WindowHarness(style: .solid)
        let page = harness.show(0)
        harness.evaluate(#"window.kaesoShell.post({ type: "check-for-updates" }); window.kaesoShell.post({ type: "theme", value: "dark" })"#, in: page)
        harness.settle { page.theme == "dark" }
        XCTAssertEqual(harness.commands.updateChecks, 0)
    }

    func testOnlyTheInstancesOwnPageMayCheckForUpdates() async {
        for (address, checks) in [("https://idp.example.com/sign-in", 0), ("https://kaeso.example.com/settings/account/desktop", 1)] {
            let page = InstancePage(
                instance: .example("Northwind", url: "https://kaeso.example.com"),
                geometry: ShellGeometry(titlebar: 52, leading: 120),
                appearance: ShellAppearance(sidebar: "solid", transparency: 0, styles: ["solid"]),
                updates: ShellUpdates(automatic: true, version: "9.4.2"),
                methods: AuthMethodsReader { _ in throw URLError(.cannotFindHost) }
            )
            pages.append(page)
            let delegate = RecordingPageDelegate()
            let themed = expectation(description: "the page's later message arrives")
            themed.assertForOverFulfill = false
            delegate.onChange = { [weak page] changed in
                if changed === page && changed.theme == "dark" { themed.fulfill() }
            }
            page.delegate = delegate
            page.webView.loadHTMLString(
                #"<script>window.kaesoShell.post({ type: "check-for-updates" }); window.kaesoShell.post({ type: "theme", value: "dark" })</script>"#,
                baseURL: URL(string: address)
            )
            await fulfillment(of: [themed], timeout: 20)
            XCTAssertEqual(delegate.updateChecks, checks, address)
        }
    }
}
