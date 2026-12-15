import AppKit
import Combine

enum Titlebar {
    static let buttonSize: CGFloat = 28
    static let buttonGap: CGFloat = 2
    static let sidebarGap: CGFloat = 8
    static let controlsWidth = 4 * buttonSize + sidebarGap + 2 * buttonGap
    static let cardInset: CGFloat = 8
    static let cardRadius: CGFloat = 14
    // The console's page header, in CSS pixels: the loading bar and the find bar sit under it.
    static let pageHeader: CGFloat = 52
    // Where the console's sidebar rows start their content, the organization's picture, in CSS pixels from the page's left edge;
    // full screen holds its sidebar button there until the sidebar reports its own.
    static let sidebarContent: CGFloat = 27
    // Room the page leaves between the window's controls and its own content on the title bar.
    static let pageGap: CGFloat = 12
}

// The title bar is AppKit's: a unified toolbar's, as in Safari and Finder, with the window buttons where AppKit puts them on
// each macOS. Its height is the row they are centred in, read from the buttons, never from a number of our own.
struct TitlebarMetrics: Equatable, Sendable {
    // From the window's top edge to the window buttons' centre line, in points.
    var center: CGFloat

    var height: CGFloat { center * 2 }

    // While the window is in full screen the buttons live in the menu bar's toolbar window, and their place there says
    // nothing about this window.
    @MainActor
    static func read(from window: NSWindow) -> TitlebarMetrics? {
        guard let close = window.standardWindowButton(.closeButton), close.window === window, !window.styleMask.contains(.fullScreen) else { return nil }
        let frame = close.convert(close.bounds, to: nil)
        return frame.height > 0 ? TitlebarMetrics(center: window.frame.height - frame.midY) : nil
    }
}

extension NSToolbarItem.Identifier {
    static let windowControls = NSToolbarItem.Identifier("app.kaeso.window-controls")
}

@MainActor
final class TitlebarButton: NSButton {
    private var hovering = false { didSet { needsDisplay = true } }
    private var tracking: NSTrackingArea?
    private var shortcut = ""
    private var label = ""
    private var windowWatch: AnyCancellable?
    var isInFront: (NSWindow) -> Bool = { $0.isMainWindow || $0.isKeyWindow }
    // Back and forward list the pages behind them when held or right-clicked, as Safari's do.
    var historyMenu: (() -> NSMenu?)?

    convenience init(symbol: String, label: String, shortcut: String, target: AnyObject?, action: Selector) {
        self.init(frame: NSRect(x: 0, y: 0, width: Titlebar.buttonSize, height: Titlebar.buttonSize))
        self.target = target
        self.action = action
        self.shortcut = shortcut
        isBordered = false
        bezelStyle = .regularSquare
        imagePosition = .imageOnly
        setButtonType(.momentaryChange)
        // The tint already says the button is off; AppKit would halve it once more.
        (cell as? NSButtonCell)?.imageDimsWhenDisabled = false
        image = NSImage(systemSymbolName: symbol, accessibilityDescription: nil)?
            .withSymbolConfiguration(NSImage.SymbolConfiguration(pointSize: 14.5, weight: .regular))
        refreshTint()
        relabel(label)
        translatesAutoresizingMaskIntoConstraints = false
        NSLayoutConstraint.activate([
            widthAnchor.constraint(equalToConstant: Titlebar.buttonSize),
            heightAnchor.constraint(equalToConstant: Titlebar.buttonSize),
        ])
    }

    // Compared with the label set last, not the one VoiceOver reads: until then that's the symbol's own description, such as
    // "Back" for the chevron, which would leave the button without its tooltip.
    func relabel(_ text: String) {
        guard label != text else { return }
        label = text
        toolTip = shortcut.isEmpty ? text : "\(text) (\(shortcut))"
        setAccessibilityLabel(text)
        setAccessibilityHelp(toolTip)
    }

    override var mouseDownCanMoveWindow: Bool { false }

    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }

    // AppKit gives the button a frame taller than the square it lays out and centres the symbol in (its alignment rect); the
    // hover fill and the focus ring take that square, so they are as wide as they are tall and centred on the symbol.
    var plate: NSRect {
        let insets = alignmentRectInsets
        return NSRect(
            x: insets.left, y: isFlipped ? insets.top : insets.bottom,
            width: bounds.width - insets.left - insets.right, height: bounds.height - insets.top - insets.bottom
        )
    }

    // With Full Keyboard Access the ring follows the button's rounded hover shape instead of its frame.
    override var focusRingMaskBounds: NSRect { plate }

    override func drawFocusRingMask() {
        NSBezierPath(roundedRect: plate, xRadius: 7, yRadius: 7).fill()
    }

    override var isEnabled: Bool { didSet { refreshTint() } }

    // AppKit's toolbars draw their symbols this way: the label color, the tertiary label color for a button that is off or a
    // window behind another, and a little fainter still for both at once.
    static func tint(enabled: Bool, inFront: Bool) -> NSColor {
        switch (enabled, inFront) {
        case (true, true): .labelColor
        case (false, false): fadedTertiaryLabel
        default: .tertiaryLabelColor
        }
    }

    // withAlphaComponent(_:) on a system color keeps the look it had when it was called, so each look resolves on its own.
    private static let fadedTertiaryLabel = NSColor(name: nil) { appearance in
        var color = NSColor.tertiaryLabelColor
        appearance.performAsCurrentDrawingAppearance {
            color = NSColor.tertiaryLabelColor.usingColorSpace(.sRGB) ?? color
        }
        return color.withAlphaComponent(color.alphaComponent * 0.8)
    }

    private func refreshTint() {
        let tint = Self.tint(enabled: isEnabled, inFront: window.map(isInFront) ?? false)
        if contentTintColor != tint { contentTintColor = tint }
    }

    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        watchWindow()
    }

    private func watchWindow() {
        windowWatch = window.map { window in
            let changes = [NSWindow.didBecomeKeyNotification, NSWindow.didResignKeyNotification, NSWindow.didBecomeMainNotification, NSWindow.didResignMainNotification]
            return Publishers.MergeMany(changes.map { NotificationCenter.default.publisher(for: $0, object: window) })
                .sink { [weak self] _ in self?.refreshTint() }
        }
        refreshTint()
    }

    override func mouseDown(with event: NSEvent) {
        guard isEnabled, historyMenu != nil, let window else { return super.mouseDown(with: event) }
        isHighlighted = true
        let held = Date().addingTimeInterval(0.45)
        while true {
            guard let next = window.nextEvent(matching: [.leftMouseUp, .leftMouseDragged], until: held, inMode: .eventTracking, dequeue: true) else {
                isHighlighted = false
                return showHistory()
            }
            guard next.type == .leftMouseUp else { continue }
            isHighlighted = false
            if bounds.contains(convert(next.locationInWindow, from: nil)) { sendAction(action, to: target) }
            return
        }
    }

    override func rightMouseDown(with event: NSEvent) {
        guard isEnabled, historyMenu != nil else { return super.rightMouseDown(with: event) }
        showHistory()
    }

    private func showHistory() {
        guard let menu = historyMenu?(), menu.numberOfItems > 0 else { return }
        menu.popUp(positioning: nil, at: NSPoint(x: plate.minX, y: isFlipped ? plate.maxY + 4 : plate.minY - 4), in: self)
    }

    override func updateTrackingAreas() {
        super.updateTrackingAreas()
        if let tracking { removeTrackingArea(tracking) }
        let area = NSTrackingArea(rect: plate, options: [.mouseEnteredAndExited, .activeAlways], owner: self)
        addTrackingArea(area)
        tracking = area
    }

    override func mouseEntered(with event: NSEvent) { hovering = true }
    override func mouseExited(with event: NSEvent) { hovering = false }

    override func draw(_ dirtyRect: NSRect) {
        let pressed = isHighlighted
        if isEnabled && (hovering || pressed) {
            NSColor.labelColor.withAlphaComponent(pressed ? 0.12 : 0.07).setFill()
            NSBezierPath(roundedRect: plate, xRadius: 7, yRadius: 7).fill()
        }
        super.draw(dirtyRect)
    }
}

@MainActor
final class AddressLabel: NSStackView {
    private let lock = NSImageView()
    private let text = NSTextField(labelWithString: "")

    init() {
        super.init(frame: .zero)
        orientation = .horizontal
        alignment = .centerY
        spacing = 5
        lock.image = NSImage(systemSymbolName: "lock.fill", accessibilityDescription: String(localized: "Secure connection"))?
            .withSymbolConfiguration(NSImage.SymbolConfiguration(pointSize: 10, weight: .semibold))
        lock.contentTintColor = .secondaryLabelColor
        text.font = .systemFont(ofSize: 13, weight: .medium)
        text.textColor = .secondaryLabelColor
        text.lineBreakMode = .byTruncatingMiddle
        text.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
        setViews([lock, text], in: .center)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not used") }

    var host: String {
        get { text.stringValue }
        set { text.stringValue = newValue }
    }

    var secure: Bool {
        get { !lock.isHidden }
        set { lock.isHidden = !newValue }
    }

    override func hitTest(_ point: NSPoint) -> NSView? { nil }
}

// The empty band at the window's top moves the window, as a title bar does, where no page lies under it.
@MainActor
final class TitlebarDragView: NSView {
    override var mouseDownCanMoveWindow: Bool { false }

    override func mouseDown(with event: NSEvent) {
        guard let window else { return }
        if event.clickCount == 2 {
            ShellWebView.performTitlebarDoubleClick(in: window)
        } else {
            window.performDrag(with: event)
        }
    }
}
