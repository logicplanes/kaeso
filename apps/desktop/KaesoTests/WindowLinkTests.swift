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

    func testACommandOrMiddleClickedLinkOfTheInstanceOpensInATab() {
        let instance = Instance(id: UUID(), name: "Northwind", url: URL(string: "https://kaeso.example.com")!, addedAt: .distantPast, lastOpenedAt: nil)
        let keys = URL(string: "https://kaeso.example.com/orgs/a/keys")!
        XCTAssertTrue(TabLink.opens(keys, instance: instance, clickedLink: true, commandKey: true, button: 0))
        XCTAssertTrue(TabLink.opens(keys, instance: instance, clickedLink: true, commandKey: false, button: 4))
        XCTAssertTrue(TabLink.opens(keys, instance: instance, clickedLink: true, commandKey: false, button: 2))
        XCTAssertFalse(TabLink.opens(keys, instance: instance, clickedLink: true, commandKey: false, button: 0), "a plain click stays in its tab")
        XCTAssertFalse(TabLink.opens(keys, instance: instance, clickedLink: false, commandKey: true, button: 0), "a page's own script opens no tab")
        XCTAssertFalse(TabLink.opens(link, instance: instance, clickedLink: true, commandKey: true, button: 0), "another site goes to the browser")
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

    func testAConsoleWithTabsAlsoOffersANewTab() {
        let menu = NSMenu()
        menu.addItem(item("WKMenuItemIdentifierOpenLinkInNewWindow", "Open Link in New Window"))
        menu.addItem(item("WKMenuItemIdentifierCopyLink", "Copy Link"))
        var retargeted: [String] = []
        ContextMenu.adapt(menu, openLink: { retargeted.append($0.title) }, openLinkInTab: { retargeted.append($0.title) })
        XCTAssertEqual(menu.items.map(\.title), [String(localized: "Open Link in New Tab"), String(localized: "Open Link in Browser"), "Copy Link"])
        XCTAssertEqual(menu.items.first?.identifier?.rawValue, ContextMenu.openLinkInNewTab)
        XCTAssertEqual(retargeted, [String(localized: "Open Link in New Tab"), String(localized: "Open Link in Browser")])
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
}
