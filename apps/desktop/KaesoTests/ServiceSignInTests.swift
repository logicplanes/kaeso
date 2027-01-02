import WebKit
import XCTest
@testable import Kaeso

@MainActor
final class ServiceSignInTests: XCTestCase {
    private let chatGPT = "https://auth.example.com/authorize?redirect_uri=http%3A%2F%2Flocalhost%3A1455%2Fauth%2Fcallback"
    private let mcpServer = "https://auth.example.com/authorize?redirect_uri=https%3A%2F%2Fkaeso.example.com%2Foauth%2Fupstream%2Fcallback"
    private var page: InstancePage!
    private var window: NSWindow!
    private var opened: [String] = []

    override func setUp() async throws {
        page = InstancePage(
            instance: .example("Northwind", url: "https://kaeso.example.com"),
            geometry: ShellGeometry(titlebar: 52, leading: 120),
            appearance: ShellAppearance(sidebar: "solid", transparency: 0, styles: ["solid"]),
            methods: AuthMethodsReader { _ in throw URLError(.cannotFindHost) }
        )
        page.openInBrowser = { [unowned self] in opened.append($0.absoluteString) }
        window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 900, height: 600), styleMask: [.titled, .resizable], backing: .buffered, defer: true)
        window.isReleasedWhenClosed = false
        window.contentView = page
    }

    override func tearDown() async throws {
        page.webView.stopLoading()
        page.closePopups()
        window.contentView = nil
        try? await WKWebsiteDataStore.remove(forIdentifier: page.instance.id)
        page = nil
        window = nil
        opened = []
    }

    private var popups: [NSWindow] { NSApp.windows.filter { ($0.windowController as? PopupWindowController)?.webView.configuration.websiteDataStore == page.webView.configuration.websiteDataStore } }

    private func run(_ script: String, at address: String = "https://kaeso.example.com/orgs") {
        page.webView.loadHTMLString("<script>\(script)</script>", baseURL: url(address))
    }

    private func until(_ what: String, _ condition: () -> Bool) async {
        for _ in 0..<400 where !condition() { try? await Task.sleep(for: .milliseconds(50)) }
        XCTAssertTrue(condition(), what)
    }

    func testASignInAnOlderConsoleOpensInAnEmptyWindowGoesToTheBrowserAndNoWindowShows() async {
        var shown = false
        page.openInBrowser = { [unowned self] in
            shown = popups.contains(where: \.isVisible)
            opened.append($0.absoluteString)
        }
        let closed = expectation(forNotification: NSWindow.willCloseNotification, object: nil) {
            let closing = $0.object as? NSWindow
            return MainActor.assumeIsolated { closing?.windowController is PopupWindowController }
        }
        run("""
        const tab = window.open("about:blank", "_blank");
        if (tab) tab.opener = null;
        setTimeout(() => {
          if (tab) tab.location.href = "\(chatGPT)";
          setTimeout(() => window.kaesoShell.post({ type: "theme", value: tab && !tab.closed ? "dark" : "light" }), 200);
        }, 200);
        """)
        await fulfillment(of: [closed], timeout: 20)
        XCTAssertEqual(opened, [chatGPT])
        XCTAssertFalse(shown)
        await until("the console is told of no blocked window") { page.theme == "dark" }
        XCTAssertFalse(popups.contains(where: \.isVisible))
    }

    func testAnEmptyWindowComesUpWithASignInThatEndsAtTheInstance() async {
        run(#"const tab = window.open("about:blank", "_blank"); tab.location.href = "\#(mcpServer)";"#)
        await until("the window shows") { popups.contains(where: \.isVisible) }
        XCTAssertEqual(opened, [])
    }

    func testTheConsoleSendsASignInToTheBrowserItself() async {
        run(#"window.kaesoShell.post({ type: "open-link", url: "\#(mcpServer)" });"#)
        await until("the browser opens it") { !opened.isEmpty }
        XCTAssertEqual(opened, [mcpServer])
        XCTAssertEqual(popups, [])
    }

    func testOnlyTheInstancesPageInAWindowSendsWebAddressesOfOtherSites() async {
        let script = { (address: String) in
            #"window.kaesoShell.post({ type: "open-link", url: "\#(address)" }); window.kaesoShell.post({ type: "theme", value: "dark" });"#
        }
        run(["https://kaeso.example.com/orgs", "file:///etc/hosts", "vscode:mcp/install", "mailto:owner@example.com"].map(script).joined())
        await until("the page's later message arrives") { page.theme == "dark" }
        XCTAssertEqual(opened, [])

        run(script(chatGPT).replacingOccurrences(of: "dark", with: "light"), at: "https://idp.example.com/")
        await until("another site's message arrives") { page.theme == "light" }
        XCTAssertEqual(opened, [])

        window.contentView = nil
        run(script(chatGPT))
        await until("the message of a page in the background arrives") { page.theme == "dark" }
        XCTAssertEqual(opened, [])
    }
}
