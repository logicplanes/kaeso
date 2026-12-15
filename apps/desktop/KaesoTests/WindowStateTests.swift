import AppKit
import WebKit
import XCTest
@testable import Kaeso

@MainActor
final class WindowStateTests: XCTestCase {
    private var harness: WindowHarness!

    override func tearDown() async throws {
        await harness?.tearDown()
        harness = nil
    }

    func testEachInstanceKeepsItsPageAndZoomWhileSwitching() {
        harness = WindowHarness(style: .solid)
        harness.installMenuBar()
        let northwind = harness.show(0)
        harness.press("+")
        harness.evaluate("history.pushState({}, '', '/requests')")
        let contoso = harness.show(1)
        XCTAssertEqual(contoso.webView.pageZoom, 1)

        harness.press("1")
        XCTAssertTrue(harness.controller.currentPage === northwind)
        XCTAssertEqual(northwind.webView.pageZoom, 1.1)
        XCTAssertEqual(harness.string("location.pathname"), "/requests")
        harness.press("2")
        XCTAssertTrue(harness.controller.currentPage === contoso)
        XCTAssertEqual(contoso.webView.pageZoom, 1)
    }

    func testAPageOpenedAgainComesBackAtItsZoom() {
        harness = WindowHarness(style: .solid, names: ["Northwind", "Contoso", "Fabrikam", "Tailspin", "Wingtip", "Litware"])
        harness.installMenuBar()
        harness.show(0)
        harness.press("-")
        for index in 1...5 { harness.show(index) }
        let reopened = harness.show(0)
        XCTAssertEqual(reopened.webView.pageZoom, 0.9)
    }

    func testRemovingAnInstanceForgetsItsZoomAndLook() {
        harness = WindowHarness(style: .solid)
        harness.installMenuBar()
        let page = harness.show(0)
        harness.press("+")
        let id = page.instance.id
        XCTAssertEqual(Zoom.level(for: id, in: harness.suite.defaults), 1.1)
        XCTAssertNotNil(PageMemory(defaults: harness.suite.defaults)[id])

        harness.store.remove(id)
        XCTAssertNil(harness.suite.defaults.object(forKey: "zoom.\(id.uuidString)"))
        XCTAssertEqual(Zoom.level(for: id, in: harness.suite.defaults), 1)
        XCTAssertNil(PageMemory(defaults: harness.suite.defaults)[id])
        XCTAssertNil(harness.controller.currentPage)
    }

    func testAClosedPageIsFreedAndStopsWaitingForTheNetwork() {
        harness = WindowHarness(style: .solid, names: ["Northwind", "Contoso", "Fabrikam", "Tailspin", "Wingtip"])
        weak var first: InstancePage?
        autoreleasepool {
            let page = harness.show(0)
            page.recordFailure(URLError(.notConnectedToInternet), provisional: true)
            XCTAssertTrue(page.isWaiting)
            first = page
            for index in 1...4 { harness.show(index) }
            XCTAssertFalse(page.isWaiting)
            // The retry the failure scheduled reloads the page, and the harness refuses that load; when it's refused after the
            // page closed, the page still doesn't wait again.
            page.recordFailure(URLError(.cannotConnectToHost), provisional: true)
            XCTAssertFalse(page.isWaiting)
        }
        harness.settle { first == nil }
        XCTAssertNil(first)
    }

    func testTheWindowComesBackWhereItWasLeft() throws {
        let suite = DefaultsSuite()
        defer { suite.remove() }
        let screen = try XCTUnwrap(NSScreen.main).visibleFrame
        let frame = NSRect(x: screen.minX + 40, y: screen.minY + 30, width: 900, height: 620)
        let store = InstanceStore(defaults: suite.defaults)
        let appearance = AppearanceSettings(defaults: suite.defaults, reduceTransparency: { false })
        let standardBefore = UserDefaults.standard.dictionaryRepresentation().keys.filter { $0.hasPrefix("NSWindow Frame") }.sorted()

        let first = MainWindowController(store: store, appearance: appearance, defaults: suite.defaults)
        first.window?.setFrame(frame, display: false)
        let second = MainWindowController(store: store, appearance: appearance, defaults: suite.defaults)
        XCTAssertEqual(second.window?.frame, frame)
        XCTAssertNotNil(suite.defaults.string(forKey: WindowFrameKeeper.key(second.frameKeeper.name)))
        XCTAssertEqual(UserDefaults.standard.dictionaryRepresentation().keys.filter { $0.hasPrefix("NSWindow Frame") }.sorted(), standardBefore)
    }

    func testAFrameFromBeforeFramesPerDisplayStillCountsOnce() throws {
        let suite = DefaultsSuite()
        defer { suite.remove() }
        let screen = try XCTUnwrap(NSScreen.main).visibleFrame
        let frame = NSRect(x: screen.minX + 60, y: screen.minY + 50, width: 880, height: 600)
        // Written by AppKit itself, as those versions did: its screen part isn't the visible frame when the Dock is at the bottom.
        let earlier = NSWindow(contentRect: frame, styleMask: [.titled, .resizable], backing: .buffered, defer: true)
        earlier.setFrame(frame, display: false)
        suite.defaults.set(earlier.frameDescriptor, forKey: WindowFrameKeeper.key("Main"))
        let controller = MainWindowController(store: InstanceStore(defaults: suite.defaults), appearance: AppearanceSettings(defaults: suite.defaults, reduceTransparency: { false }), defaults: suite.defaults)
        XCTAssertEqual(controller.window?.frame, frame)
    }

    func testAProblemIsAnnouncedOnceAndHidesTheBlankPageFromVoiceOver() {
        harness = WindowHarness(style: .solid)
        let page = harness.show()
        var announced: [String] = []
        page.announce = { announced.append($0) }
        XCTAssertTrue(page.accessibilityChildren()?.contains { ($0 as AnyObject) === page.webView } ?? false)

        page.recordFailure(URLError(.cannotFindHost), provisional: true)
        page.recordFailure(URLError(.cannotFindHost), provisional: true)
        XCTAssertEqual(announced, [String(localized: "Can’t find \(page.instance.host)")])
        XCTAssertFalse(page.accessibilityChildren()?.contains { ($0 as AnyObject) === page.webView } ?? true)

        page.recordFailure(URLError(.timedOut), provisional: true)
        XCTAssertEqual(announced.count, 2)
    }

    func testTheProgressBarIsThereForVoiceOverOnlyWhileItShows() {
        let bar = LoadProgressBar(frame: NSRect(x: 0, y: 0, width: 400, height: 2))
        XCTAssertFalse(bar.isAccessibilityElement())
        XCTAssertEqual(bar.accessibilityRole(), .progressIndicator)
        bar.update(loading: true, progress: 0.4)
        let deadline = Date.now.addingTimeInterval(3)
        while !bar.isAccessibilityElement(), Date.now < deadline { RunLoop.main.run(until: .now.addingTimeInterval(0.01)) }
        XCTAssertTrue(bar.isAccessibilityElement())
        XCTAssertEqual(bar.accessibilityValue() as? NSNumber, 0.4)
        bar.update(loading: false, progress: 1)
        XCTAssertFalse(bar.isAccessibilityElement())
    }

    func testTheTitlebarButtonsShowAFocusRingInTheirOwnShape() {
        harness = WindowHarness(style: .solid)
        harness.show()
        let button = harness.titlebarButton(#selector(MainWindowController.goBack(_:)))
        XCTAssertNotEqual(button.focusRingType, .none)
        XCTAssertEqual(button.focusRingMaskBounds.size, NSSize(width: Titlebar.buttonSize, height: Titlebar.buttonSize))
        XCTAssertEqual(button.convert(button.focusRingMaskBounds, to: button.superview), button.alignmentRect(forFrame: button.frame))
        XCTAssertEqual(button.cell?.accessibilityRole(), .button)
        XCTAssertEqual(button.accessibilityLabel(), String(localized: "Back"))
        XCTAssertEqual(button.toolTip, "\(String(localized: "Back")) (⌘[)")
        XCTAssertEqual(harness.titlebarButton(#selector(MainWindowController.goForward(_:))).toolTip, "\(String(localized: "Forward")) (⌘])")
    }

    func testTheTitlebarButtonsDrawTheirSymbolsInAToolbarsColors() throws {
        for name in [NSAppearance.Name.aqua, .darkAqua] {
            let appearance = try XCTUnwrap(NSAppearance(named: name))
            let label = resolved(.labelColor, in: appearance)
            let tertiary = resolved(.tertiaryLabelColor, in: appearance)
            let wanted: [(enabled: Bool, inFront: Bool, ink: NSColor)] = [
                (true, true, label),
                (false, true, tertiary),
                (true, false, tertiary),
                (false, false, tertiary.withAlphaComponent(tertiary.alphaComponent * 0.8)),
            ]
            for state in wanted {
                let ink = drawnInk(enabled: state.enabled, inFront: state.inFront, in: appearance)
                let what = "\(name.rawValue), \(state.enabled ? "on" : "off"), \(state.inFront ? "in front" : "behind")"
                XCTAssertEqual(ink.redComponent, state.ink.redComponent, accuracy: 0.02, what)
                XCTAssertEqual(ink.alphaComponent, state.ink.alphaComponent, accuracy: 0.03, what)
            }
        }
    }

    func testTheTitlebarButtonsDimWhileTheWindowIsBehindAnother() {
        harness = WindowHarness(style: .glass)
        harness.show()
        let sidebar = harness.titlebarButton(#selector(MainWindowController.toggleSidebar(_:)))
        let back = harness.titlebarButton(#selector(MainWindowController.goBack(_:)))
        let forward = harness.titlebarButton(#selector(MainWindowController.goForward(_:)))
        XCTAssertTrue([sidebar, back, forward].allSatisfy { $0.owner === harness.window })
        var inFront = true
        for button in [sidebar, back, forward] { button.isInFront = { _ in inFront } }
        NotificationCenter.default.post(name: NSWindow.didBecomeMainNotification, object: harness.window)
        XCTAssertEqual([sidebar, back, forward].map(\.contentTintColor), [.labelColor, .tertiaryLabelColor, .tertiaryLabelColor])

        back.isEnabled = true
        XCTAssertEqual(back.contentTintColor, .labelColor)

        inFront = false
        NotificationCenter.default.post(name: NSWindow.didResignMainNotification, object: harness.window)
        let behindOff = TitlebarButton.tint(enabled: false, inFront: false)
        XCTAssertEqual([sidebar, back, forward].map(\.contentTintColor), [.tertiaryLabelColor, .tertiaryLabelColor, behindOff])

        inFront = true
        NotificationCenter.default.post(name: NSWindow.didBecomeKeyNotification, object: harness.window)
        XCTAssertEqual([sidebar, back, forward].map(\.contentTintColor), [.labelColor, .labelColor, .tertiaryLabelColor])
    }

    // In full screen AppKit moves the toolbar into a window of its own that is never key; the buttons follow the main window.
    func testTheTitlebarButtonsFollowTheWindowTheyBelongTo() {
        let button = TitlebarButton(symbol: "chevron.left", label: String(localized: "Back"), shortcut: "⌘[", target: nil, action: #selector(MainWindowController.goBack(_:)))
        let owner = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 80, height: 80), styleMask: [.borderless], backing: .buffered, defer: true)
        let toolbarWindow = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 80, height: 80), styleMask: [.borderless], backing: .buffered, defer: true)
        for window in [owner, toolbarWindow] { window.isReleasedWhenClosed = false }
        var front: NSWindow?
        button.isInFront = { $0 === front }
        button.isEnabled = true
        toolbarWindow.contentView?.addSubview(button)
        button.owner = owner

        front = owner
        NotificationCenter.default.post(name: NSWindow.didBecomeMainNotification, object: owner)
        XCTAssertEqual(button.contentTintColor, .labelColor)
        front = toolbarWindow
        NotificationCenter.default.post(name: NSWindow.didResignMainNotification, object: owner)
        XCTAssertEqual(button.contentTintColor, .tertiaryLabelColor)
        NotificationCenter.default.post(name: NSWindow.didBecomeKeyNotification, object: toolbarWindow)
        XCTAssertEqual(button.contentTintColor, .tertiaryLabelColor)
    }

    private func resolved(_ color: NSColor, in appearance: NSAppearance) -> NSColor {
        var sRGB = color
        appearance.performAsCurrentDrawingAppearance { sRGB = color.usingColorSpace(.sRGB) ?? color }
        return sRGB
    }

    // The button draws into a bitmap of its own at twice its size, so every display gives the same pixels; its most opaque
    // pixel is the symbol's ink where the stroke covers it whole.
    private func drawnInk(enabled: Bool, inFront: Bool, in appearance: NSAppearance) -> NSColor {
        let button = TitlebarButton(symbol: "chevron.left", label: String(localized: "Back"), shortcut: "⌘[", target: nil, action: #selector(MainWindowController.goBack(_:)))
        button.isInFront = { _ in inFront }
        let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 80, height: 80), styleMask: [.borderless], backing: .buffered, defer: true)
        window.isReleasedWhenClosed = false
        window.appearance = appearance
        window.contentView?.addSubview(button)
        button.isEnabled = enabled
        button.layoutSubtreeIfNeeded()
        let scale = 2
        let size = button.bounds.size
        let bitmap = NSBitmapImageRep(
            bitmapDataPlanes: nil, pixelsWide: Int(size.width) * scale, pixelsHigh: Int(size.height) * scale, bitsPerSample: 8, samplesPerPixel: 4,
            hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0
        )!
        bitmap.size = size
        button.cacheDisplay(in: button.bounds, to: bitmap)
        var ink = NSColor.clear
        for x in 0 ..< bitmap.pixelsWide {
            for y in 0 ..< bitmap.pixelsHigh {
                guard let pixel = bitmap.colorAt(x: x, y: y)?.usingColorSpace(.sRGB), pixel.alphaComponent > ink.alphaComponent else { continue }
                ink = pixel
            }
        }
        return ink
    }

    func testAPopupAsksForTextAndFilesLikeTheConsole() {
        let configuration = WKWebViewConfiguration()
        let popup = PopupWindowController(configuration: configuration, features: WKWindowFeatures(), parent: nil, instance: .example("Northwind", url: "https://kaeso.example.com"))
        defer { popup.close() }
        XCTAssertTrue(popup.responds(to: #selector(WKUIDelegate.webView(_:runJavaScriptTextInputPanelWithPrompt:defaultText:initiatedByFrame:completionHandler:))))
        XCTAssertTrue(popup.responds(to: #selector(WKUIDelegate.webView(_:runOpenPanelWith:initiatedByFrame:completionHandler:))))
    }
}
