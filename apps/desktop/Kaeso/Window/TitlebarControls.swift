import AppKit
import Combine

enum Titlebar {
    static let buttonSize: CGFloat = 28
    // From the sidebar's right edge to the centre of the icon that ends its first row, at a page zoom of 100%; the forward
    // button's icon stands over it.
    static let rowEnd: CGFloat = 27

    // The room before the button for the sidebar, beyond AppKit's own, before back, between back and forward, and before what
    // the page puts on the title bar. Beside a rail the drawings, not the buttons around them, are 23 points apart from group
    // to group, and back and forward a little closer to each other.
    struct Gaps {
        let sidebar, back, forward, page: CGFloat
        static let rail = Gaps(sidebar: 4, back: 7, forward: -2, page: 13)
        static let usual = Gaps(sidebar: 0, back: 8, forward: 2, page: 12)
        // From the first button's left edge to the last one's right.
        var width: CGFloat { 3 * Titlebar.buttonSize + back + forward }
    }
}

// The title bar is AppKit's: a unified toolbar's, as in Safari and Finder, with the window buttons where AppKit puts them on
// each macOS. Its height is the row they are centred in, read from the buttons, never from a number of our own.
struct TitlebarMetrics: Equatable, Sendable {
    // From the window's top edge to the window buttons' centre line, in points.
    var center: CGFloat
    // From its left edge to the end of the last.
    var end: CGFloat

    // A unified toolbar's, for as long as the window's buttons can't be measured.
    static let usual = TitlebarMetrics(center: 26, end: 79)

    var height: CGFloat { center * 2 }

    // While the window is in full screen the buttons live in the menu bar's toolbar window, and their place there says
    // nothing about this window.
    @MainActor
    static func read(from window: NSWindow) -> TitlebarMetrics? {
        guard let close = window.standardWindowButton(.closeButton), let zoom = window.standardWindowButton(.zoomButton),
              close.window === window, !window.styleMask.contains(.fullScreen) else { return nil }
        let first = close.convert(close.bounds, to: nil)
        let last = zoom.convert(zoom.bounds, to: nil)
        guard first.height > 0 else { return nil }
        return TitlebarMetrics(center: window.frame.height - first.midY, end: last.maxX)
    }
}

@MainActor
final class TitlebarButton: NSButton {
    private var hovering = false { didSet { needsDisplay = true } }
    private var tracking: NSTrackingArea?
    private var shortcut = ""
    private var label = ""
    var quiet = false { didSet { if quiet != oldValue { refreshTint() } } }
    private var windowWatch: AnyCancellable?
    var isInFront: (NSWindow) -> Bool = { $0.isMainWindow || $0.isKeyWindow }
    var increasesContrast: () -> Bool = { NSWorkspace.shared.accessibilityDisplayShouldIncreaseContrast }
    // Back and forward list the pages behind them when held or right-clicked, as Safari's do.
    var historyMenu: (() -> NSMenu?)?

    convenience init(icon: ImageResource, label: String, shortcut: String, target: AnyObject?, action: Selector) {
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
        image = NSImage(resource: icon)
        refreshTint()
        relabel(label)
        translatesAutoresizingMaskIntoConstraints = false
        NSLayoutConstraint.activate([
            widthAnchor.constraint(equalToConstant: Titlebar.buttonSize),
            heightAnchor.constraint(equalToConstant: Titlebar.buttonSize),
        ])
    }

    func relabel(_ text: String) {
        guard label != text else { return }
        label = text
        toolTip = shortcut.isEmpty ? text : "\(text) (\(shortcut))"
        setAccessibilityLabel(text)
        setAccessibilityHelp(toolTip)
    }

    override var mouseDownCanMoveWindow: Bool { false }

    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }

    // AppKit gives the button a frame taller than the square it lays out and centres the icon in (its alignment rect); the
    // hover fill and the focus ring take that square, so they are as wide as they are tall and centred on the icon.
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

    // AppKit's toolbars draw their icons this way: the label color, the tertiary label color for a button that is off or a
    // window behind another, and a little fainter still for both at once.
    static func tint(enabled: Bool, inFront: Bool, quiet: Bool = false) -> NSColor {
        switch (enabled, inFront) {
        case (true, true): quiet ? quietLabel : .labelColor
        case (false, false): fadedTertiaryLabel
        default: .tertiaryLabelColor
        }
    }

    private static let fadedTertiaryLabel = faded(.tertiaryLabelColor, to: 0.8)
    // Beside the page's title on one line, which alone is as strong as text.
    private static let quietLabel = faded(.labelColor, to: 0.72)

    // withAlphaComponent(_:) on a system color keeps the look it had when it was called, so each look resolves on its own.
    private static func faded(_ system: NSColor, to share: CGFloat) -> NSColor {
        NSColor(name: nil) { appearance in
            var color = system
            appearance.performAsCurrentDrawingAppearance { color = system.usingColorSpace(.sRGB) ?? color }
            return color.withAlphaComponent(color.alphaComponent * share)
        }
    }

    private func refreshTint() {
        let tint = Self.tint(enabled: isEnabled, inFront: window.map(isInFront) ?? false, quiet: quiet && !increasesContrast())
        if contentTintColor != tint { contentTintColor = tint }
    }

    // The system's contrast is part of the look.
    override func viewDidChangeEffectiveAppearance() {
        super.viewDidChangeEffectiveAppearance()
        refreshTint()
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
        lock.image = NSImage(resource: .security14)
        lock.setAccessibilityLabel(String(localized: "Secure connection"))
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

    var inFront = true {
        didSet {
            let color = inFront ? NSColor.secondaryLabelColor : .tertiaryLabelColor
            text.textColor = color
            lock.contentTintColor = color
        }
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
