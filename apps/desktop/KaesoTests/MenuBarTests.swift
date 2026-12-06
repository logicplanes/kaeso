import AppKit
import XCTest
@testable import Kaeso

@MainActor
final class MenuBarTests: XCTestCase {
    private let app = NSObject()
    private let window = NSObject()
    private lazy var bar = MainMenu.build(app: app, window: window, instances: NSMenu(title: "Instance"))

    private func item(_ action: Selector) -> NSMenuItem? {
        func search(_ menu: NSMenu) -> NSMenuItem? {
            for item in menu.items {
                if item.action == action, !item.isHidden { return item }
                if let submenu = item.submenu, let found = search(submenu) { return found }
            }
            return nil
        }
        return search(bar)
    }

    private func shortcut(_ action: Selector) -> String? {
        guard let item = item(action) else { return nil }
        var text = ""
        let modifiers = item.keyEquivalentModifierMask
        if modifiers.contains(.control) { text += "⌃" }
        if modifiers.contains(.option) { text += "⌥" }
        if modifiers.contains(.shift) { text += "⇧" }
        if modifiers.contains(.command) { text += "⌘" }
        return text + item.keyEquivalent
    }

    func testTheMenusComeInTheOrderOfAMacApp() {
        XCTAssertEqual(bar.items.map(\.title), ["Kaeso", "File", "Edit", "View", "History", "Instance", "Window", "Help"])
    }

    func testTheShortcutsAreTheOnesMacOSUses() {
        XCTAssertEqual(shortcut(#selector(MainWindowController.openSettings(_:))), "⌘,")
        XCTAssertEqual(shortcut(#selector(MainWindowController.printPage(_:))), "⌘p")
        XCTAssertEqual(shortcut(#selector(MainWindowController.showFind(_:))), "⌘f")
        XCTAssertEqual(shortcut(#selector(MainWindowController.findNext(_:))), "⌘g")
        XCTAssertEqual(shortcut(#selector(MainWindowController.findPrevious(_:))), "⇧⌘g")
        XCTAssertEqual(shortcut(#selector(MainWindowController.useSelectionForFind(_:))), "⌘e")
        XCTAssertEqual(shortcut(#selector(MainWindowController.goBack(_:))), "⌘[")
        XCTAssertEqual(shortcut(#selector(MainWindowController.goForward(_:))), "⌘]")
        XCTAssertEqual(shortcut(#selector(MainWindowController.reloadPage(_:))), "⌘r")
        XCTAssertEqual(shortcut(#selector(MainWindowController.reloadPageFromOrigin(_:))), "⇧⌘r")
        XCTAssertEqual(shortcut(#selector(MainWindowController.toggleSidebar(_:))), "⌃⌘s")
        XCTAssertEqual(shortcut(#selector(MainWindowController.actualSize(_:))), "⌘0")
        XCTAssertEqual(shortcut(#selector(MainWindowController.zoomIn(_:))), "⌘+")
        XCTAssertEqual(shortcut(#selector(MainWindowController.zoomOut(_:))), "⌘-")
        XCTAssertEqual(shortcut(#selector(AppDelegate.showInstanceSelector(_:))), "⇧⌘o")
        XCTAssertEqual(shortcut(#selector(AppDelegate.addInstance(_:))), "⇧⌘n")
        XCTAssertEqual(shortcut(#selector(AppDelegate.openDocumentation(_:))), "⌘?")
        XCTAssertEqual(shortcut(#selector(NSWindow.toggleFullScreen(_:))), "⌃⌘f")
    }

    func testZoomInAlsoAnswersCommandEqualsWithoutASecondItem() {
        let all = bar.items.compactMap(\.submenu).flatMap(\.items).filter { $0.action == #selector(MainWindowController.zoomIn(_:)) }
        XCTAssertEqual(all.map(\.keyEquivalent).sorted(), ["+", "="])
        XCTAssertEqual(all.filter(\.isHidden).map(\.keyEquivalent), ["="])
        XCTAssertTrue(all.first { $0.isHidden }?.allowsKeyEquivalentWhenHidden ?? false)
    }

    func testPageCommandsGoToTheWindowAndAppCommandsToTheApp() {
        for action in [#selector(MainWindowController.goBack(_:)), #selector(MainWindowController.showFind(_:)), #selector(MainWindowController.openSettings(_:)),
                       #selector(MainWindowController.printPage(_:)), #selector(MainWindowController.toggleSidebar(_:))] {
            XCTAssertTrue(item(action)?.target === window, NSStringFromSelector(action))
        }
        for action in [#selector(AppDelegate.showAbout(_:)), #selector(AppDelegate.showInstanceSelector(_:)), #selector(AppDelegate.openDocumentation(_:))] {
            XCTAssertTrue(item(action)?.target === app, NSStringFromSelector(action))
        }
        XCTAssertNil(item(#selector(NSText.copy(_:)))?.target)
    }

    func testNoTwoItemsShareAShortcut() {
        var seen: [String: String] = [:]
        func walk(_ menu: NSMenu) {
            for item in menu.items {
                if let submenu = item.submenu { walk(submenu) }
                guard !item.keyEquivalent.isEmpty else { continue }
                let key = "\(item.keyEquivalentModifierMask.rawValue)-\(item.keyEquivalent)"
                XCTAssertNil(seen[key], "\(item.title) and \(seen[key] ?? "") share a shortcut")
                seen[key] = item.title
            }
        }
        walk(bar)
    }

    func testEditingHasFindSpellingSubstitutionsTransformationsAndSpeech() {
        let edit = bar.items.first { $0.title == "Edit" }?.submenu
        let submenus = edit?.items.compactMap { $0.submenu == nil ? nil : $0.title }
        XCTAssertEqual(submenus, ["Find", "Spelling and Grammar", "Substitutions", "Transformations", "Speech"])
    }

    func testAboutCentersItsCreditsWithoutAWordAloneOnTheLastLine() throws {
        let credits = AppDelegate.aboutCredits
        XCTAssertEqual(credits.string, "The desktop app for Kaeso, the open-source AI gateway.")
        let paragraph = try XCTUnwrap(credits.attribute(.paragraphStyle, at: 0, effectiveRange: nil) as? NSParagraphStyle)
        XCTAssertEqual(paragraph.alignment, .center)
        XCTAssertTrue(paragraph.lineBreakStrategy.contains(.pushOut))
    }
}
