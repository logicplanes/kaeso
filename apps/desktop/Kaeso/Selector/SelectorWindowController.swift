import AppKit
import SwiftUI

@MainActor
final class SelectorWindowController: NSWindowController, NSWindowDelegate {
    let model: SelectorModel
    let hostingView: NSHostingView<SelectorView>
    var onDismiss: () -> Void = {}
    private(set) var contentHeight: CGFloat = 0

    static let resizeDuration: TimeInterval = 0.24
    private static let margin: CGFloat = 8

    init(model: SelectorModel, store: InstanceStore) {
        self.model = model
        let window = SelectorWindow(
            contentRect: NSRect(x: 0, y: 0, width: SelectorLayout.width, height: SelectorLayout.fieldHeight + 1 + SelectorLayout.footerHeight),
            styleMask: [.borderless],
            backing: .buffered,
            defer: false
        )
        hostingView = NSHostingView(rootView: SelectorView(model: model, store: store, host: model.locals.host))
        super.init(window: window)
        window.title = String(localized: "Instances")
        window.isOpaque = false
        window.backgroundColor = .clear
        window.hasShadow = true
        window.isMovableByWindowBackground = true
        window.tabbingMode = .disallowed
        window.collectionBehavior = [.fullScreenAuxiliary, .moveToActiveSpace]
        window.isReleasedWhenClosed = false
        window.isExcludedFromWindowsMenu = false
        window.delegate = self
        window.escape = { [weak self] in self?.escape() }
        window.dismiss = { [weak self] in self?.dismiss() }

        hostingView.rootView = SelectorView(
            model: model,
            store: store,
            host: model.locals.host,
            onHeightChange: { [weak self] height in self?.fit(height) },
            onEscape: { [weak self] in self?.escape() }
        )
        // The window follows the content's height itself, from its top edge; letting the hosting view size the window would grow it from the bottom.
        hostingView.sizingOptions = []
        window.contentView = Self.panel(around: hostingView)
        hostingView.layoutSubtreeIfNeeded()
        window.center()
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not used") }

    // The window's frame view clips only to the window's square, and in the active window the glass draws its own shadow past its rounded edge,
    // which showed as a square behind the corners. Clipping the whole panel to its shape leaves nothing outside it, so the window's shadow,
    // taken from what is drawn, follows the corners too.
    private static func panel(around content: NSView) -> NSView {
        let panel = NSView()
        panel.wantsLayer = true
        // The glass's edge is soft and reaches a little past its radius; a circular curve this much tighter lies just outside it and never shaves the rim.
        panel.layer?.cornerRadius = SelectorLayout.clipRadius
        panel.layer?.cornerCurve = .circular
        panel.layer?.masksToBounds = true
        let material = material(around: content)
        material.frame = panel.bounds
        material.autoresizingMask = [.width, .height]
        panel.addSubview(material)
        return panel
    }

    // Liquid Glass where the system has it, the popover material before; either way the panel reads as one surface over what lies behind.
    private static func material(around content: NSView) -> NSView {
        if #available(macOS 26.0, *) {
            let glass = NSGlassEffectView()
            glass.cornerRadius = SelectorLayout.cornerRadius
            glass.style = .regular
            glass.contentView = content
            return glass
        }
        let effect = NSVisualEffectView()
        effect.material = .popover
        effect.blendingMode = .behindWindow
        effect.state = .active
        // The window server draws a behind-window material, and only the view's mask image, not a layer mask, shapes that blur.
        effect.maskImage = roundedMask(radius: SelectorLayout.cornerRadius)
        content.frame = effect.bounds
        content.autoresizingMask = [.width, .height]
        effect.addSubview(content)
        return effect
    }

    static func roundedMask(radius: CGFloat) -> NSImage {
        let side = radius * 2 + 1
        let image = NSImage(size: NSSize(width: side, height: side), flipped: false) { rect in
            NSColor.black.setFill()
            NSBezierPath(roundedRect: rect, xRadius: radius, yRadius: radius).fill()
            return true
        }
        image.capInsets = NSEdgeInsets(top: radius, left: radius, bottom: radius, right: radius)
        image.resizingMode = .stretch
        return image
    }

    var isShown: Bool { window?.isVisible ?? false }
    var bringForward: (NSWindow) -> Void = { window in
        NSApp.activate()
        window.makeKeyAndOrderFront(nil)
    }

    // The panel grows and shrinks from its top edge, as Spotlight does, so the field stays under the pointer.
    private func fit(_ height: CGFloat) {
        guard let window, height > 0 else { return }
        contentHeight = height
        let target = Self.frame(height: height, keepingTopOf: window.frame)
        guard target != window.frame else { return settleContent() }
        guard window.isVisible, window.screen != nil, !NSWorkspace.shared.accessibilityDisplayShouldReduceMotion else {
            window.setFrame(target, display: window.isVisible)
            settleContent()
            window.invalidateShadow()
            return
        }
        NSAnimationContext.runAnimationGroup { context in
            context.duration = Self.resizeDuration
            context.timingFunction = CAMediaTimingFunction(controlPoints: 0.25, 0.8, 0.25, 1)
            window.animator().setFrame(target, display: true)
        } completionHandler: { [weak self] in
            MainActor.assumeIsolated { self?.settleHeight() }
        }
    }

    // A frame animation that starts while another runs doesn't stop it, and the older one can end last with its own height.
    private func settleHeight() {
        guard let window else { return }
        let target = Self.frame(height: contentHeight, keepingTopOf: window.frame)
        if window.frame != target { window.setFrame(target, display: true) }
        settleContent()
        window.invalidateShadow()
    }

    // A frame animation cut short by hiding the window leaves the content at the size it had reached, taller or shorter than the window,
    // so the field sat above the panel's top edge the next time it opened.
    private func settleContent() {
        guard let window, let content = window.contentView else { return }
        let bounds = NSRect(origin: .zero, size: window.frame.size)
        if content.frame != bounds { content.frame = bounds }
        content.layoutSubtreeIfNeeded()
    }

    static func frame(height: CGFloat, keepingTopOf frame: NSRect) -> NSRect {
        let height = height.rounded(.up)
        return NSRect(x: frame.minX, y: frame.maxY - height, width: frame.width, height: height)
    }

    // Over an instance the panel sits in the upper part of its window; alone it takes the upper third of the screen.
    // Either way it keeps room below to grow into the longest list without leaving the screen.
    static func origin(for size: NSSize, over area: NSRect, within screen: NSRect?) -> NSPoint {
        var x = area.midX - size.width / 2
        var top = area.maxY - area.height * 0.22
        if let screen {
            x = min(max(x, screen.minX + margin), screen.maxX - size.width - margin)
            top = max(top, screen.minY + margin + max(size.height, SelectorLayout.tallest))
            top = min(top, screen.maxY - margin)
        }
        return NSPoint(x: x.rounded(), y: (top - size.height).rounded())
    }

    // Over the window it takes the window's look, which follows the console's theme; on its own it follows macOS.
    func present(over frame: NSRect?, look: NSAppearance? = nil) {
        guard let window else { return }
        if !window.isVisible {
            window.appearance = look
            settleContent()
            hostingView.layoutSubtreeIfNeeded()
            let screen = frame.flatMap(Self.screen(showing:)) ?? NSScreen.main ?? NSScreen.screens.first
            let area = frame ?? screen?.visibleFrame ?? .zero
            window.setFrameOrigin(Self.origin(for: window.frame.size, over: area, within: screen?.visibleFrame))
        }
        bringForward(window)
        DispatchQueue.main.async { [weak window] in window?.invalidateShadow() }
    }

    private static func screen(showing frame: NSRect) -> NSScreen? {
        NSScreen.screens
            .map { ($0, $0.frame.intersection(frame)) }
            .filter { !$0.1.isNull }
            .max { $0.1.width * $0.1.height < $1.1.width * $1.1.height }?
            .0
    }

    func hide() {
        window?.orderOut(nil)
    }

    private func escape() {
        if !model.cancel() { dismiss() }
    }

    private func dismiss() {
        guard isShown else { return }
        window?.orderOut(nil)
        onDismiss()
    }

    func windowDidResize(_ notification: Notification) {
        window?.invalidateShadow()
    }

    // Clicking back into the instance closes the list, as a popover would; with nothing to return to it stays.
    func windowDidResignKey(_ notification: Notification) {
        guard let window, window.isVisible, window.attachedSheet == nil, model.canReturn else { return }
        DispatchQueue.main.async { [weak self] in
            guard let self, let window = self.window, !window.isKeyWindow, window.attachedSheet == nil, NSApp.modalWindow == nil else { return }
            self.dismiss()
        }
    }
}

private final class SelectorWindow: NSWindow {
    var escape: () -> Void = {}
    var dismiss: () -> Void = {}

    override var canBecomeKey: Bool { true }
    override var canBecomeMain: Bool { true }

    override func cancelOperation(_ sender: Any?) {
        escape()
    }

    override func performClose(_ sender: Any?) {
        dismiss()
    }

    override func validateMenuItem(_ item: NSMenuItem) -> Bool {
        item.action == #selector(performClose(_:)) ? true : super.validateMenuItem(item)
    }
}
