import ObjectiveC
import WebKit
import XCTest

// WebKit asks Screen Time about every web view that shows a web page in a window. When a view is freed while the answer is on
// its way, as the tests' views often are, WebKit can throw (https://bugs.webkit.org/show_bug.cgi?id=303024), and the next test
// that awaited something then never ended. As the test bundle's principal class this is made before the first test and keeps
// WebKit from asking. The app itself still asks, for the limits set in Screen Time.
@objc(TestsWithoutScreenTime)
final class TestsWithoutScreenTime: NSObject {
    static let method = "_installScreenTimeWebpageControllerIfNeeded"
    @MainActor private(set) static var kept = 0

    override init() {
        super.init()
        // Looked up by name, which doesn't start WebKit: AppLaunchTests needs an app where nothing has.
        guard let webView = objc_getClass("WKWebView") as? AnyClass, let method = class_getInstanceMethod(webView, NSSelectorFromString(Self.method)) else { return }
        let nothing: @convention(block) (AnyObject) -> Void = { _ in MainActor.assumeIsolated { Self.kept += 1 } }
        method_setImplementation(method, imp_implementationWithBlock(nothing))
    }
}

@MainActor
final class ScreenTimeTests: XCTestCase {
    private var harness: WindowHarness!

    override func tearDown() async throws {
        await harness?.tearDown()
        harness = nil
    }

    // Not async: such a test holds the main queue, and WebKit's process can't start until the test is over.
    func testTheTestsWebViewsNeverAskScreenTime() {
        harness = WindowHarness()
        let before = TestsWithoutScreenTime.kept
        harness.show()
        XCTAssertGreaterThan(TestsWithoutScreenTime.kept, before, """
        The tests' web views ask Screen Time again, and one freed too early can hang the whole run. \
        If this macOS has a new WebKit, -[WKWebView \(TestsWithoutScreenTime.method)] may have another name there: \
        find the method in WebKit's WKWebView.mm that starts WKScreenTimeConfigurationObserver and write its name in TestsWithoutScreenTime.method. \
        If WebKit has fixed bug 303024 for views that are freed too, remove this file and NSPrincipalClass from project.yml instead. \
        If the name is still right, check that project.yml still names TestsWithoutScreenTime as the test bundle's principal class.
        """)
    }
}
