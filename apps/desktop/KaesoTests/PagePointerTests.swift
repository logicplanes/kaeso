import WebKit
import XCTest
@testable import Kaeso

@MainActor
final class PagePointerTests: XCTestCase {
    private var pages: [InstancePage] = []

    override func tearDown() async throws {
        for page in pages {
            page.webView.stopLoading()
            try? await WKWebsiteDataStore.remove(forIdentifier: page.instance.id)
        }
        pages.removeAll()
    }

    private func makePage() -> (InstancePage, NSWindow) {
        let page = InstancePage(
            instance: .example("Northwind", url: "https://kaeso.example.com"),
            geometry: ShellGeometry(titlebar: 52, leading: 120),
            appearance: ShellAppearance(sidebar: "solid", transparency: 0, styles: ["solid"]),
            methods: AuthMethodsReader { _ in throw URLError(.cannotFindHost) }
        )
        pages.append(page)
        let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 900, height: 600), styleMask: [.titled, .resizable], backing: .buffered, defer: true)
        window.isReleasedWhenClosed = false
        window.contentView = page
        window.contentView?.layoutSubtreeIfNeeded()
        page.webView.stopLoading()
        page.webView.loadHTMLString("<p>Northwind</p>", baseURL: page.instance.url)
        settle { page.webView.url?.host == page.instance.url.host && !page.webView.isLoading }
        return (page, window)
    }

    private func settle(_ done: () -> Bool) {
        let deadline = Date.now.addingTimeInterval(20)
        while !done(), Date.now < deadline {
            RunLoop.main.run(until: .now.addingTimeInterval(0.01))
        }
    }

    private let points = [NSPoint(x: 100, y: 100), NSPoint(x: 450, y: 300), NSPoint(x: 800, y: 500)]

    private func isOverWebView(_ page: InstancePage, in window: NSWindow, at point: NSPoint) -> Bool {
        guard let hit = window.contentView?.hitTest(point) else { return false }
        return hit === page.webView || hit.isDescendant(of: page.webView)
    }

    // WebKit shows hover only while the pointer is over the web view itself; a view above it, even one that lets clicks through, leaves hover stuck.
    func testThePointerIsOverTheWebViewWhileThePageShowsNoProblem() {
        let (page, window) = makePage()
        for phase in [PageStatus.Phase.loading, .ready] {
            page.status.phase = phase
            window.contentView?.layoutSubtreeIfNeeded()
            for point in points {
                XCTAssertTrue(isOverWebView(page, in: window, at: point), "the web view is not under the pointer at \(point) while \(phase)")
            }
        }
    }

    func testTheProblemScreenTakesThePointerAndGivesItBackOnceTheProblemIsGone() {
        let (page, window) = makePage()
        page.status.phase = .failed(.offline)
        window.contentView?.layoutSubtreeIfNeeded()
        XCTAssertFalse(isOverWebView(page, in: window, at: points[1]))

        page.status.phase = .ready
        settle { isOverWebView(page, in: window, at: points[1]) }
        for point in points {
            XCTAssertTrue(isOverWebView(page, in: window, at: point), "the web view is not under the pointer at \(point) after the problem went away")
        }
    }
}
