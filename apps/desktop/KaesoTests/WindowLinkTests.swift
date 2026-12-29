import AppKit
import XCTest
@testable import Kaeso

final class WindowLinkTests: XCTestCase {
    private let link = URL(string: "https://example.com/pricing")!

    func testACommandClickedLinkOpensInTheBrowser() {
        XCTAssertTrue(BrowserLink.opens(link, clickedLink: true, commandKey: true, newWindow: false, chosenFromMenu: false))
    }

    func testALinkForANewWindowOpensInTheBrowser() {
        XCTAssertTrue(BrowserLink.opens(link, clickedLink: true, commandKey: false, newWindow: true, chosenFromMenu: false))
    }

    func testOnlyTheMiddleButtonOpensALinkInTheBrowser() {
        for (button, opens) in [(0, false), (1, false), (2, true), (3, false), (4, true)] {
            XCTAssertEqual(BrowserLink.opens(link, clickedLink: true, commandKey: false, button: button, newWindow: false, chosenFromMenu: false), opens, "\(button)")
        }
    }

    func testOpenLinkInBrowserFromTheContextMenu() {
        XCTAssertTrue(BrowserLink.opens(link, clickedLink: false, commandKey: false, newWindow: true, chosenFromMenu: true))
    }

    func testAPlainClickStaysInTheApp() {
        XCTAssertFalse(BrowserLink.opens(link, clickedLink: true, commandKey: false, newWindow: false, chosenFromMenu: false))
    }

    func testAWindowAPageOpensByScriptStaysInTheApp() {
        XCTAssertFalse(BrowserLink.opens(link, clickedLink: false, commandKey: false, newWindow: true, chosenFromMenu: false))
    }

    func testOnlyWebAddressesGoToTheBrowser() {
        XCTAssertFalse(BrowserLink.opens(URL(string: "mailto:owner@example.com"), clickedLink: true, commandKey: true, newWindow: false, chosenFromMenu: false))
        XCTAssertFalse(BrowserLink.opens(URL(string: "kaeso://sign-in"), clickedLink: true, commandKey: true, newWindow: false, chosenFromMenu: true))
        XCTAssertFalse(BrowserLink.opens(nil, clickedLink: true, commandKey: true, newWindow: true, chosenFromMenu: true))
    }
}

@MainActor
final class WindowContextMenuTests: XCTestCase {
    private func item(_ id: String?, _ title: String) -> NSMenuItem {
        let item = NSMenuItem(title: title, action: nil, keyEquivalent: "")
        if let id { item.identifier = NSUserInterfaceItemIdentifier(id) }
        return item
    }

    func testTheMenuOffersTheBrowserInsteadOfNewWindows() {
        let menu = NSMenu()
        menu.addItem(item("WKMenuItemIdentifierOpenLinkInNewWindow", "Open Link in New Window"))
        menu.addItem(item("WKMenuItemIdentifierCopyLink", "Copy Link"))
        menu.addItem(.separator())
        menu.addItem(item("WKMenuItemIdentifierOpenImageInNewWindow", "Open Image in New Window"))
        menu.addItem(item("WKMenuItemIdentifierCopyImage", "Copy Image"))
        var retargeted: [String] = []
        ContextMenu.adapt(menu) { retargeted.append($0.title) }
        XCTAssertEqual(menu.items.map(\.title), ["Open Link in Browser", "Copy Link", "", "Copy Image"])
        XCTAssertEqual(retargeted, ["Open Link in Browser"])
    }

    func testNoSeparatorIsLeftAtTheEdgesOrTwice() {
        let menu = NSMenu()
        menu.addItem(item("WKMenuItemIdentifierOpenFrameInNewWindow", "Open Frame in New Window"))
        menu.addItem(.separator())
        menu.addItem(item("WKMenuItemIdentifierCopy", "Copy"))
        menu.addItem(.separator())
        menu.addItem(item("WKMenuItemIdentifierOpenMediaInNewWindow", "Open Video in New Window"))
        menu.addItem(.separator())
        menu.addItem(item("WKMenuItemIdentifierInspectElement", "Inspect Element"))
        menu.addItem(.separator())
        ContextMenu.adapt(menu) { _ in }
        XCTAssertEqual(menu.items.map(\.isSeparatorItem), [false, true, false])
        XCTAssertEqual(menu.items.first?.title, "Copy")
        XCTAssertEqual(menu.items.last?.title, "Inspect Element")
    }

    // macOS adds AutoFill to a field's menu; its Passwords… command is one way into the sign-in page's fields.
    func testAutoFillStaysInAFieldsMenu() {
        let menu = NSMenu()
        menu.addItem(item("WKMenuItemIdentifierPaste", "Paste"))
        menu.addItem(.separator())
        let autoFill = item(nil, "AutoFill")
        autoFill.submenu = NSMenu()
        autoFill.submenu?.addItem(item(nil, "Passwords…"))
        menu.addItem(autoFill)
        ContextMenu.adapt(menu) { _ in XCTFail("nothing here opens a window") }
        XCTAssertEqual(menu.items.map(\.title), ["Paste", "", "AutoFill"])
        XCTAssertEqual(menu.items.last?.submenu?.items.map(\.title), ["Passwords…"])
    }
}
