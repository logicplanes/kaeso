import AppKit

// Stands in for the console while it loads: its page in the console's own color where the console last had it, as a card or
// parted from the sidebar by the line shell.css draws, and a spinner only when loading takes long enough to notice.
@MainActor
final class PagePlaceholder: NSView {
    private let page = CALayer()
    private let edge = CALayer()
    private let spinner = NSProgressIndicator()
    private let caption = NSTextField(labelWithString: "")
    private var waiting: Task<Void, Never>?

    var pageFrame: NSRect? { didSet { needsLayout = true } }
    var pageColor: NSColor? { didSet { needsDisplay = true } }
    var look = Look.parted { didSet { needsLayout = true } }
    // For the one layout in which the card moves to its next place instead of standing there at once.
    var glides = false

    enum Look { case plain, parted, card }

    override init(frame: NSRect) {
        super.init(frame: frame)
        wantsLayer = true
        layer?.addSublayer(page)
        layer?.addSublayer(edge)
        spinner.style = .spinning
        spinner.controlSize = .regular
        spinner.isDisplayedWhenStopped = false
        spinner.setAccessibilityLabel(String(localized: "Loading"))
        caption.font = .systemFont(ofSize: 13)
        caption.textColor = .secondaryLabelColor
        caption.alignment = .center
        caption.alphaValue = 0
        for view in [spinner, caption] as [NSView] {
            view.translatesAutoresizingMaskIntoConstraints = true
            addSubview(view)
        }
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not used") }

    override var wantsUpdateLayer: Bool { true }
    override var isFlipped: Bool { false }
    override func hitTest(_ point: NSPoint) -> NSView? { nil }

    override func updateLayer() {
        effectiveAppearance.performAsCurrentDrawingAppearance {
            page.backgroundColor = pageColor?.cgColor
            edge.backgroundColor = NSColor.labelColor.withAlphaComponent(0.09).cgColor
        }
    }

    override func layout() {
        super.layout()
        CATransaction.begin()
        CATransaction.setDisableActions(!glides)
        CATransaction.setAnimationDuration(0.22)
        CATransaction.setAnimationTimingFunction(CAMediaTimingFunction(name: .easeOut))
        glides = false
        page.frame = pageFrame ?? .zero
        page.isHidden = pageFrame == nil || pageColor == nil
        edge.frame = NSRect(x: page.frame.minX - 0.5, y: page.frame.minY, width: 0.5, height: page.frame.height)
        edge.isHidden = page.isHidden || look != .parted || page.frame.minX == 0
        page.cornerRadius = look == .card ? Card.radius : 0
        page.cornerCurve = .continuous
        CATransaction.commit()
        let area = pageFrame ?? bounds
        let size = spinner.fittingSize
        spinner.frame = NSRect(x: (area.midX - size.width / 2).rounded(), y: (area.midY - size.height / 2).rounded(), width: size.width, height: size.height)
        let text = caption.fittingSize
        caption.frame = NSRect(x: (area.midX - text.width / 2).rounded(), y: spinner.frame.minY - 14 - text.height, width: text.width, height: text.height)
    }

    // The progress bar covers an ordinary load; the spinner shows only when it takes long, and the address later still.
    func startWaiting(for host: String) {
        guard waiting == nil else { return }
        caption.stringValue = String(localized: "Connecting to \(host)…")
        needsLayout = true
        waiting = Task { [weak self] in
            try? await Task.sleep(for: .milliseconds(1500))
            guard !Task.isCancelled else { return }
            self?.spinner.startAnimation(nil)
            try? await Task.sleep(for: .milliseconds(2500))
            guard !Task.isCancelled, let caption = self?.caption else { return }
            await NSAnimationContext.runAnimationGroup { context in
                context.duration = NSWorkspace.shared.accessibilityDisplayShouldReduceMotion ? 0 : 0.3
                caption.animator().alphaValue = 1
            }
        }
    }

    func stopWaiting() {
        waiting?.cancel()
        waiting = nil
        spinner.stopAnimation(nil)
        caption.alphaValue = 0
    }

    override func viewDidChangeEffectiveAppearance() {
        super.viewDidChangeEffectiveAppearance()
        needsDisplay = true
    }
}

// A thin bar under the header, like Safari's under its address field. It shows only for loads long enough to notice, so a
// quick navigation doesn't flicker it.
@MainActor
final class LoadProgressBar: NSView {
    private let fill = CALayer()
    private var shown = false
    private var pending: Task<Void, Never>?
    private(set) var progress: Double = 0

    override init(frame: NSRect) {
        super.init(frame: frame)
        wantsLayer = true
        layer?.addSublayer(fill)
        fill.cornerRadius = 1
        alphaValue = 0
        setAccessibilityRole(.progressIndicator)
        setAccessibilityLabel(String(localized: "Loading page"))
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not used") }

    override var wantsUpdateLayer: Bool { true }
    override func hitTest(_ point: NSPoint) -> NSView? { nil }

    // VoiceOver finds the bar only while it shows; between loads there's no progress to report.
    override func isAccessibilityElement() -> Bool { shown }

    override func updateLayer() {
        effectiveAppearance.performAsCurrentDrawingAppearance {
            fill.backgroundColor = NSColor.controlAccentColor.cgColor
        }
    }

    override func layout() {
        super.layout()
        placeFill(animated: false)
    }

    private var reduceMotion: Bool { NSWorkspace.shared.accessibilityDisplayShouldReduceMotion }

    private func placeFill(animated: Bool) {
        CATransaction.begin()
        CATransaction.setDisableActions(!animated || reduceMotion)
        CATransaction.setAnimationDuration(0.25)
        CATransaction.setAnimationTimingFunction(CAMediaTimingFunction(name: .easeOut))
        fill.frame = NSRect(x: 0, y: 0, width: (bounds.width * progress).rounded(), height: bounds.height)
        CATransaction.commit()
    }

    func update(loading: Bool, progress next: Double) {
        let value = min(1, max(0.08, next))
        if loading {
            progress = shown ? max(progress, value) : value
            setAccessibilityValue(NSNumber(value: progress))
            if shown {
                placeFill(animated: true)
            } else if pending == nil {
                pending = Task { [weak self] in
                    try? await Task.sleep(for: .milliseconds(300))
                    guard !Task.isCancelled else { return }
                    self?.appear()
                }
            }
        } else {
            pending?.cancel()
            pending = nil
            guard shown else { return }
            shown = false
            progress = 1
            placeFill(animated: true)
            NSAnimationContext.runAnimationGroup { context in
                context.duration = reduceMotion ? 0 : 0.35
                animator().alphaValue = 0
            } completionHandler: { [weak self] in
                MainActor.assumeIsolated {
                    guard let self, !self.shown else { return }
                    self.progress = 0
                    self.placeFill(animated: false)
                }
            }
        }
    }

    private func appear() {
        pending = nil
        shown = true
        placeFill(animated: false)
        NSAnimationContext.runAnimationGroup { context in
            context.duration = reduceMotion ? 0 : 0.15
            animator().alphaValue = 1
        }
    }
}
