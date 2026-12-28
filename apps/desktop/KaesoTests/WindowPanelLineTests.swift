import AppKit
import WebKit
import XCTest
@testable import Kaeso

// The line between the sidebar's pages and the page beside them, read from the picture the web view draws.
@MainActor
final class WindowPanelLineTests: XCTestCase {
    private var pages: [InstancePage] = []
    private var page: InstancePage { pages.last! }

    override func tearDown() async throws {
        for page in pages {
            page.webView.stopLoading()
            try? await WKWebsiteDataStore.remove(forIdentifier: page.instance.id)
        }
        pages = []
    }

    // The library's grounds and lines, and how it lays another area's pages over the ones before.
    private static let library = """
    :root { --side: #fafafa; --k-line: #e5e5e5; }
    :root[data-theme="dark"] { --side: #0d0d0d; --k-bg-panel: #000000; --k-line: #262626; }
    [data-app-frame] { position: relative; isolation: isolate; }
    [data-sidebar-panel] > div { isolation: isolate; display: flex; flex-direction: column; background-color: var(--side); }
    .pages { flex: 1; }
    .area-over { border-radius: inherit; background-color: inherit; }
    """

    private func settle(_ done: () -> Bool) {
        let deadline = Date.now.addingTimeInterval(5)
        while !done(), Date.now < deadline {
            RunLoop.main.run(until: .now.addingTimeInterval(0.01))
        }
    }

    @discardableResult
    private func evaluate(_ script: String) -> Any? {
        var result: Any?
        var finished = false
        page.webView.evaluateJavaScript(script) { value, _ in
            result = value
            finished = true
        }
        settle { finished }
        return result
    }

    private func show(theme: String) {
        pages.append(InstancePage(
            instance: .example("Northwind", url: "https://kaeso.example.com"),
            geometry: ShellGeometry(titlebar: 52, leading: 196, rail: 52, inset: 8, corner: 18),
            appearance: ShellAppearance(sidebar: "solid", transparency: 0, styles: ["solid"]),
            methods: AuthMethodsReader { _ in throw URLError(.cannotFindHost) }
        ))
        WindowHarness.refuseNetwork(page.webView.configuration.websiteDataStore)
        page.frame = NSRect(x: 0, y: 0, width: 1200, height: 700)
        page.layoutSubtreeIfNeeded()
        page.webView.stopLoading()
        let html = FakeConsole.html(title: "Northwind", theme: theme, rail: true).replacingOccurrences(of: "</style>", with: "\(Self.library)</style>")
        page.webView.loadHTMLString(html, baseURL: page.instance.url)
        settle { page.webView.url?.host == page.instance.url.host && !page.webView.isLoading }
        evaluate("document.querySelector('[data-sidebar-panel] > div > div').className = 'pages'")
    }

    // The way a console goes from one area to another: the address changes, and the next area's pages take the place of the last one's.
    private func openSettings() {
        evaluate("""
        history.pushState(null, "", "/settings/organization/members");
        const next = document.createElement("div");
        next.className = "pages area-over";
        next.innerHTML = "<div data-sidebar-head><b>Settings</b></div><p>Members</p>";
        document.querySelector(".pages").replaceWith(next);
        document.querySelector("[data-sidebar-follows] > header").remove();
        document.querySelector("[data-frame-body]").innerHTML = '<div class="settings-column"><header><h1>Members</h1></header></div>';
        """)
    }

    // How bright the list's ground, the line and the page's ground are, halfway down the window.
    private func brightness() throws -> (list: CGFloat, line: CGFloat, page: CGFloat) {
        let end = try XCTUnwrap(evaluate("document.querySelector('[data-sidebar-panel]').getBoundingClientRect().right") as? Double)
        let configuration = WKSnapshotConfiguration()
        configuration.rect = CGRect(x: end - 8, y: 400, width: 16, height: 4)
        configuration.afterScreenUpdates = false
        var picture: NSImage?
        var finished = false
        page.webView.takeSnapshot(with: configuration) { image, _ in
            picture = image
            finished = true
        }
        settle { finished }
        let bitmap = NSBitmapImageRep(cgImage: try XCTUnwrap(picture?.cgImage(forProposedRect: nil, context: nil, hints: nil)))
        let scale = CGFloat(bitmap.pixelsWide) / 16
        let at = { (x: CGFloat) in
            try XCTUnwrap(bitmap.colorAt(x: Int(x * scale), y: bitmap.pixelsHigh / 2)?.usingColorSpace(.sRGB)).brightnessComponent
        }
        return try (at(4.5), at(7.5), at(11.5))
    }

    func testTheLineBetweenTheListAndThePageStaysWhenAnotherAreaOpens() throws {
        for theme in ["light", "dark"] {
            show(theme: theme)
            for open in [{}, openSettings] {
                open()
                let (list, line, ground) = try brightness(), what = "\(theme), \(page.webView.url?.path() ?? "")"
                XCTAssertEqual(ground > 0.5, theme == "light", what)
                // The line is darker than both grounds in the light and lighter than both in the dark.
                XCTAssertGreaterThan(theme == "light" ? min(list, ground) - line : line - max(list, ground), 0.04, "\(what): \(list), \(line), \(ground)")
            }
        }
    }
}
