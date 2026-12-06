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
        let key = "The desktop app for Kaeso, the open-source AI gateway."
        let credits = AppDelegate.aboutCredits
        XCTAssertEqual(credits.string, key)
        let paragraph = try XCTUnwrap(credits.attribute(.paragraphStyle, at: 0, effectiveRange: nil) as? NSParagraphStyle)
        XCTAssertEqual(paragraph.alignment, .center)
        XCTAssertTrue(paragraph.lineBreakStrategy.contains(.pushOut))

        let bundle = Bundle(for: AppDelegate.self)
        for language in ["en", "de", "zh-Hans"] {
            let lproj = try XCTUnwrap(bundle.path(forResource: language, ofType: "lproj").flatMap(Bundle.init(path:)) ?? (language == "en" ? bundle : nil))
            let text = lproj.localizedString(forKey: key, value: nil, table: "Localizable")
            // The About window's credits are about 260 points wide; the widths around it allow for other fonts and sizes.
            for width in stride(from: 240, through: 300, by: 10) {
                let lines = Self.lines(of: AppDelegate.aboutCredits(text), width: CGFloat(width))
                let shown = "\(language) at \(width): \(lines)"
                for line in lines.dropLast() {
                    XCTAssertFalse(line.trimmingCharacters(in: .whitespaces).hasSuffix("-"), "a compound split at its hyphen, \(shown)")
                }
                if lines.count > 1, let last = lines.last {
                    let words = last.split { $0.isWhitespace }
                    XCTAssertTrue(words.count > 1 || language == "zh-Hans" && last.count > 4, "a word alone on the last line, \(shown)")
                }
            }
        }
        let german = Bundle(path: try XCTUnwrap(bundle.path(forResource: "de", ofType: "lproj")))?.localizedString(forKey: key, value: nil, table: "Localizable")
        XCTAssertEqual(Self.lines(of: AppDelegate.aboutCredits(german ?? ""), width: 260), ["Die Desktop-App für Kaeso, ", "das\u{00A0}Open\u{2011}Source\u{2011}AI\u{2011}Gateway."])
    }

    private static func lines(of text: NSAttributedString, width: CGFloat) -> [String] {
        let storage = NSTextStorage(attributedString: text)
        let layout = NSLayoutManager()
        storage.addLayoutManager(layout)
        let container = NSTextContainer(size: NSSize(width: width, height: 1000))
        container.lineFragmentPadding = 0
        layout.addTextContainer(container)
        var lines: [String] = []
        var glyph = 0
        while glyph < layout.numberOfGlyphs {
            var range = NSRange()
            layout.lineFragmentRect(forGlyphAt: glyph, effectiveRange: &range)
            lines.append((text.string as NSString).substring(with: layout.characterRange(forGlyphRange: range, actualGlyphRange: nil)))
            glyph = NSMaxRange(range)
        }
        return lines
    }
}
