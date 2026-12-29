import AppKit
import WebKit
import XCTest
@testable import Kaeso

// The command itself is never sent here: macOS would ask whoever is using the Mac for Touch ID. Only the first test looks for
// AppKit's own command, which not every macOS has; the others bring one of their own.
@MainActor
final class SavedPasswordsTests: XCTestCase {
    private var harness: WindowHarness!
    private var asked = 0
    private var refused = 0
    private var opens = true

    private static let signIn = """
    <!doctype html><html><head><title>Sign in</title><style>body { margin: 0 } input, button { position: absolute; left: 20px; width: 200px; height: 40px } </style></head><body>
    <input id="email" type="email" value="typed" style="top: 100px"><button id="key" data-shell-password-key style="top: 200px">Key</button>
    <input id="password" type="password" style="top: 300px"><button id="other" style="top: 400px">Other</button>
    <script>key.onmousedown = (e) => e.preventDefault(); key.onclick = () => { email.focus(); email.select(); }; let clicks = 0; addEventListener("click", () => clicks++)</script></body></html>
    """

    override func setUp() async throws {
        harness = WindowHarness()
        harness.html = { _ in Self.signIn }
        harness.installMenuBar()
    }

    override func tearDown() async throws {
        await harness.tearDown()
        harness = nil
    }

    private var edit: NSMenu { harness.bar.items.lazy.compactMap(\.submenu).first { $0.items.contains { $0.action == #selector(NSText.paste(_:)) } }! }

    private func signInPage() -> InstancePage {
        edit.addItem(NSMenuItem(title: SavedPasswords.title, action: #selector(NSText.selectAll(_:)), keyEquivalent: ""))
        let page = harness.show(until: .publicPage)
        // A slow Mac may take its time to bring the cursor; what a press does is what counts here.
        page.cursorWait = .seconds(30)
        page.choosePassword = { [unowned self] view in
            asked += view === page.webView ? 1 : 100
            return opens
        }
        page.refusePassword = { [unowned self] in refused += 1 }
        return page
    }

    // Straight to the web view: a window that isn't in front takes a click only to come forward. Once the page has counted the
    // click, the app has heard of the press, if it hears of it at all.
    private func press(_ id: String, in page: InstancePage, clicks: Int = 1, line: UInt = #line) {
        let web = page.webView
        let before = harness.evaluate("clicks") as? Int ?? 0
        let middle = harness.evaluate("(() => { const r = \(id).getBoundingClientRect(); return [r.left + r.width / 2, r.top + r.height / 2]; })()") as? [Double] ?? [0, 0]
        let point = web.convert(NSPoint(x: middle[0], y: middle[1]), to: nil)
        web.mouseDown(with: harness.mouse(.leftMouseDown, at: point, clicks: clicks))
        web.mouseUp(with: harness.mouse(.leftMouseUp, at: point, clicks: clicks))
        harness.settle { harness.evaluate("clicks") as? Int == before + 1 }
        XCTAssertEqual(harness.evaluate("clicks") as? Int, before + 1, "the click never reached the page", line: line)
    }

    // Nothing tells that a press the app never hears of has ended, so such a test gives it a moment to do harm.
    private func nothingMore(than count: Int, line: UInt = #line) {
        harness.settle(seconds: 0.6) { asked + refused > count }
        XCTAssertEqual(asked + refused, count, line: line)
    }

    func testMacOSPutsItsPasswordsCommandInTheEditMenu() throws {
        let titles = edit.items.flatMap { [$0.title] + ($0.submenu?.items.map { "› \($0.title)" } ?? []) }.filter { !$0.isEmpty }
        guard let command = SavedPasswords.command(in: harness.bar) else {
            throw XCTSkip("This macOS has no “\(SavedPasswords.title)” in the Edit menu, so the app shows no key: \(titles.joined(separator: ", "))")
        }
        XCTAssertNotNil(command.action)
        XCTAssertFalse(command.action == #selector(NSText.paste(_:)))
    }

    // A menu bar with the app's own menu and its Services, and an Edit menu with AutoFill.
    private func bar(service: String = "Look Up", autoFill: String? = nil) -> NSMenu {
        func submenu(_ items: [NSMenuItem]) -> NSMenuItem {
            let item = NSMenuItem()
            item.submenu = NSMenu()
            item.submenu?.items = items
            return item
        }
        func command(_ title: String) -> NSMenuItem { NSMenuItem(title: title, action: #selector(NSText.selectAll(_:)), keyEquivalent: "") }
        let bar = NSMenu()
        bar.items = [
            submenu([submenu([command(service)])]),
            submenu([NSMenuItem(title: "Paste", action: #selector(NSText.paste(_:)), keyEquivalent: "v")] + (autoFill.map { [submenu([command($0)])] } ?? [])),
        ]
        return bar
    }

    func testAMenuWithoutTheCommandHasNone() {
        XCTAssertNil(SavedPasswords.command(in: bar()))
        XCTAssertNil(SavedPasswords.command(in: NSMenu()))
        XCTAssertNil(SavedPasswords.command(in: nil))
    }

    func testAnotherAppsServiceOfTheSameNameIsNotTheCommand() {
        XCTAssertNil(SavedPasswords.command(in: bar(service: "Passwords…"), titled: "Passwords…"))
        let both = bar(service: "Passwords…", autoFill: "Passwords…")
        XCTAssertEqual(SavedPasswords.command(in: both, titled: "Passwords…")?.menu?.supermenu, both.items[1].submenu)
    }

    func testTheGermanTitleIsFoundWithEitherSpace() {
        for title in ["Passwörter …", "Passwörter\u{A0}…"] {
            XCTAssertNotNil(SavedPasswords.command(in: bar(autoFill: title), titled: "Passwörter\u{A0}…"), title)
            XCTAssertNil(SavedPasswords.command(in: bar(autoFill: title), titled: "Passwords…"), title)
        }
    }

    func testAPressOnTheKeyAsksForAPasswordOnceTheFieldHasTheCursor() {
        let page = signInPage()
        XCTAssertEqual(harness.evaluate("document.documentElement.hasAttribute('data-shell-passwords')") as? Bool, true)
        press("key", in: page)
        harness.settle { asked == 1 }
        XCTAssertEqual(asked, 1)
        XCTAssertNotNil(page.webView.inputContext)
        XCTAssertEqual(harness.string("document.activeElement.id"), "email")
        press("other", in: page)
        nothingMore(than: 1)
        harness.evaluate("key.focus(); 0")
        harness.settle { page.webView.inputContext == nil }
        page.webView.keyDown(with: Keys.event("\r", [], window: harness.window))
        harness.settle { asked == 2 }
        XCTAssertEqual(asked, 2)
        XCTAssertEqual(harness.string("document.activeElement.id"), "email")
        XCTAssertEqual(refused, 0)
    }

    func testADoubleClickAsksOnce() {
        let page = signInPage()
        press("key", in: page)
        harness.settle { asked == 1 }
        XCTAssertEqual(asked, 1)
        press("key", in: page, clicks: 2)
        nothingMore(than: 1)
    }

    // The field takes the cursor only after both presses here, so the first still waits for it when the second comes.
    func testAPressWhileAnotherIsUnderWayAsksOnce() {
        harness.html = { _ in Self.signIn.replacingOccurrences(of: "email.focus(); email.select();", with: "") }
        let page = signInPage()
        press("key", in: page)
        harness.settle { page.choosingPassword }
        press("key", in: page)
        XCTAssertEqual([asked, refused], [0, 0])
        harness.evaluate("email.focus(); 0")
        harness.settle { asked == 1 }
        XCTAssertEqual([asked, refused], [1, 0])
        nothingMore(than: 1)
    }

    func testAPressThatCanOpenNothingSaysSo() {
        XCTAssertFalse(SavedPasswords.choose(for: NSView()), "the cursor is in no field of this view")
        opens = false
        let page = signInPage()
        press("key", in: page)
        harness.settle { refused == 1 }
        XCTAssertEqual([asked, refused], [1, 1])
        page.cursorWait = .zero
        harness.evaluate("key.onclick = null; document.activeElement.blur(); 0")
        harness.settle { page.webView.inputContext == nil && !page.choosingPassword }
        press("key", in: page)
        harness.settle { refused == 2 }
        XCTAssertEqual([asked, refused], [1, 2])
    }

    func testAPressEndsWhenThePageGoesToAnotherSiteMeanwhile() {
        harness.html = { _ in Self.signIn.replacingOccurrences(of: "email.focus(); email.select();", with: "") }
        let page = signInPage()
        harness.window.makeFirstResponder(page.webView)
        press("key", in: page)
        harness.settle { page.choosingPassword }
        XCTAssertTrue(page.choosingPassword)
        page.webView.loadHTMLString("<!doctype html><title>Other</title><input id='other'><script>other.focus()</script>", baseURL: URL(string: "https://login.example.org/")!)
        harness.settle { !page.choosingPassword }
        XCTAssertFalse(page.choosingPassword)
        XCTAssertEqual(page.webView.url?.host(), "login.example.org")
        XCTAssertNotNil(page.webView.inputContext, "the other site's field never got the cursor")
        XCTAssertEqual([asked, refused], [0, 0])
    }

    // VoiceOver presses the key without a click in the window. WebKit then brings the keyboard to the page with the field that
    // takes the cursor, whatever had it before.
    func testThePageGetsTheKeyboardWithItsField() {
        let page = signInPage()
        for act in [{ _ = self.harness.evaluate("email.focus(); 0") }, { self.press("key", in: page) }] {
            harness.evaluate("document.activeElement.blur(); 0")
            harness.window.makeFirstResponder(nil)
            XCTAssertFalse(harness.window.firstResponder === page.webView)
            act()
            harness.settle { harness.window.firstResponder === page.webView && page.webView.inputContext != nil }
            XCTAssertTrue(harness.window.firstResponder === page.webView)
            XCTAssertNotNil(page.webView.inputContext)
        }
        harness.settle { asked + refused == 1 }
        XCTAssertEqual([asked, refused], [1, 0])
    }

    func testNoScriptOfThePageCanPressTheKey() {
        _ = signInPage()
        XCTAssertEqual(harness.evaluate("window.webkit.messageHandlers.kaesoSavedPassword === undefined") as? Bool, true)
        harness.evaluate("key.click(); key.dispatchEvent(new MouseEvent('click', { bubbles: true })); window.kaesoShell.post({ type: 'saved-password' }); 0")
        XCTAssertEqual(harness.string("document.activeElement.id"), "email")
        nothingMore(than: 0)
    }

    func testAnotherSitesPageHasNoKey() {
        let page = signInPage()
        page.webView.loadHTMLString(Self.signIn, baseURL: URL(string: "https://login.example.org/")!)
        harness.settle { page.mode == .foreign && !page.webView.isLoading }
        XCTAssertEqual(harness.evaluate("document.documentElement.hasAttribute('data-shell-passwords')") as? Bool, false)
        press("key", in: page)
        XCTAssertEqual(harness.string("document.activeElement.id"), "email")
        nothingMore(than: 0)
    }

    func testAMacWithoutTheCommandShowsNoKey() {
        let page = InstancePage(
            instance: harness.store.instances[0], geometry: ShellGeometry(titlebar: 52, leading: 80), appearance: ShellAppearance(sidebar: "solid", transparency: 0, styles: []),
            methods: AuthMethodsReader { _ in throw URLError(.cannotFindHost) }, defaults: harness.suite.defaults, savedPasswords: false
        )
        page.webView.stopLoading()
        page.webView.loadHTMLString(Self.signIn, baseURL: page.instance.url)
        harness.settle { !page.webView.isLoading && page.webView.title == "Sign in" }
        XCTAssertEqual(harness.evaluate("document.documentElement.hasAttribute('data-shell-passwords')", webView: page.webView) as? Bool, false)
    }

    // macOS types a chosen user name or password through this call.
    func testWhatMacOSTypesReachesTheField() {
        let page = signInPage()
        harness.window.makeFirstResponder(page.webView)
        for (id, text) in [("email", "ada@example.com"), ("password", "correct horse battery staple")] {
            harness.evaluate("\(id).focus(); \(id).select(); 0")
            harness.settle { page.webView.inputContext != nil }
            (page.webView as NSView as? NSTextInputClient)?.insertText(text, replacementRange: NSRange(location: NSNotFound, length: 0))
            harness.settle { harness.string("\(id).value") == text }
            XCTAssertEqual(harness.string("\(id).value"), text)
        }
    }
}
