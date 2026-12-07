import AppKit
import Combine

enum Titlebar {
    static let height: CGFloat = 52
    static let lightsLeading: CGFloat = 20
    static let fullScreenLeading: CGFloat = 14
    static let buttonSize: CGFloat = 28
    static let glassInset: CGFloat = 8
    static let glassRadius: CGFloat = 14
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

    // With Full Keyboard Access the ring follows the button's rounded hover shape instead of its square frame.
    override var focusRingMaskBounds: NSRect { bounds }

    override func drawFocusRingMask() {
        NSBezierPath(roundedRect: bounds, xRadius: 7, yRadius: 7).fill()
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
        menu.popUp(positioning: nil, at: NSPoint(x: 0, y: isFlipped ? bounds.maxY + 4 : -4), in: self)
    }

    override func updateTrackingAreas() {
        super.updateTrackingAreas()
        if let tracking { removeTrackingArea(tracking) }
        let area = NSTrackingArea(rect: bounds, options: [.mouseEnteredAndExited, .activeAlways, .inVisibleRect], owner: self)
        addTrackingArea(area)
        tracking = area
    }

    override func mouseEntered(with event: NSEvent) { hovering = true }
    override func mouseExited(with event: NSEvent) { hovering = false }

    override func draw(_ dirtyRect: NSRect) {
        let pressed = isHighlighted
        if isEnabled && (hovering || pressed) {
            NSColor.labelColor.withAlphaComponent(pressed ? 0.12 : 0.07).setFill()
            NSBezierPath(roundedRect: bounds, xRadius: 7, yRadius: 7).fill()
        }
        super.draw(dirtyRect)
    }
}

// The gaps between the buttons belong to the page under them, like the rest of the title bar.
@MainActor
final class TitlebarControlStack: NSStackView {
    override func hitTest(_ point: NSPoint) -> NSView? {
        let hit = super.hitTest(point)
        return hit === self ? nil : hit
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

@MainActor
enum TrafficLights {
    // AppKit lays the window buttons out for a 28pt title bar; they move to the middle of the console's header, 52pt tall.
    // The container grows with them, or the lower half of each button wouldn't take clicks.
    static func place(in window: NSWindow, leading: CGFloat, center: CGFloat) {
        guard let close = window.standardWindowButton(.closeButton),
              let mini = window.standardWindowButton(.miniaturizeButton),
              let zoom = window.standardWindowButton(.zoomButton),
              let container = close.superview?.superview
        else { return }
        var frame = container.frame
        let height = center * 2
        frame.size.height = height
        frame.origin.y = window.frame.height - height
        if container.frame != frame { container.frame = frame }
        let spacing = mini.frame.minX - close.frame.minX
        for (index, button) in [close, mini, zoom].enumerated() {
            let origin = NSPoint(x: leading + CGFloat(index) * spacing, y: ((height - button.frame.height) / 2).rounded())
            if button.frame.origin != origin { button.setFrameOrigin(origin) }
        }
    }

    static func trailingEdge(in window: NSWindow) -> CGFloat {
        guard let zoom = window.standardWindowButton(.zoomButton) else { return 78 }
        return zoom.frame.maxX
    }
}
