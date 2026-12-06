import AppKit
import SwiftUI

@MainActor
final class SelectorWindowController: NSWindowController, NSWindowDelegate {
    let model: SelectorModel
    var onDismiss: () -> Void = {}
    private var height: CGFloat = 200
    private static let cornerRadius: CGFloat = 22

    init(model: SelectorModel, store: InstanceStore) {
        self.model = model
        let window = SelectorWindow(
            contentRect: NSRect(x: 0, y: 0, width: SelectorLayout.width, height: height),
            styleMask: [.borderless, .fullSizeContentView],
            backing: .buffered,
            defer: false
        )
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
        window.dismiss = { [weak self] in self?.dismiss() }

        let content = NSHostingView(rootView: SelectorView(model: model, store: store).onPreferenceChange(SelectorHeightKey.self) { [weak self] value in
            MainActor.assumeIsolated { self?.fit(value) }
        })
        content.sizingOptions = []
        window.contentView = Self.material(around: content)
        window.setContentSize(NSSize(width: SelectorLayout.width, height: height))
        window.center()
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not used") }

    // Liquid Glass where the system has it, the popover material before; either way the panel reads as one surface over what lies behind.
    private static func material(around content: NSView) -> NSView {
        if #available(macOS 26.0, *) {
            let glass = NSGlassEffectView()
            glass.cornerRadius = cornerRadius
            glass.style = .regular
            glass.contentView = content
            return glass
        }
        let effect = NSVisualEffectView()
        effect.material = .popover
        effect.blendingMode = .behindWindow
        effect.state = .active
        effect.wantsLayer = true
        effect.layer?.cornerRadius = cornerRadius
        effect.layer?.cornerCurve = .continuous
        effect.layer?.masksToBounds = true
        content.translatesAutoresizingMaskIntoConstraints = false
        effect.addSubview(content)
        NSLayoutConstraint.activate([
            content.leadingAnchor.constraint(equalTo: effect.leadingAnchor),
            content.trailingAnchor.constraint(equalTo: effect.trailingAnchor),
            content.topAnchor.constraint(equalTo: effect.topAnchor),
            content.bottomAnchor.constraint(equalTo: effect.bottomAnchor),
        ])
        return effect
    }

    var isShown: Bool { window?.isVisible ?? false }

    // The panel grows and shrinks from its top edge, as Spotlight does, so the field stays under the pointer.
    private func fit(_ value: CGFloat) {
        guard let window, value > 0, abs(value - height) > 0.5 else { return }
        height = value.rounded(.up)
        var frame = window.frame
        frame.origin.y += frame.height - height
        frame.size.height = height
        window.setFrame(frame, display: true, animate: false)
        window.invalidateShadow()
    }

    // Over an instance the panel sits in the upper part of its window; alone it takes the upper third of the screen.
    func present(over frame: NSRect?) {
        guard let window else { return }
        if !window.isVisible {
            let area = frame ?? (NSScreen.main ?? NSScreen.screens.first)?.visibleFrame ?? .zero
            var origin = NSPoint(x: area.midX - window.frame.width / 2, y: area.maxY - area.height * 0.22 - window.frame.height)
            if let screen = NSScreen.screens.first(where: { $0.frame.intersects(area) })?.visibleFrame {
                origin.x = min(max(origin.x, screen.minX + 8), screen.maxX - window.frame.width - 8)
                origin.y = min(max(origin.y, screen.minY + 8), screen.maxY - window.frame.height - 8)
            }
            window.setFrameOrigin(NSPoint(x: origin.x.rounded(), y: origin.y.rounded()))
        }
        NSApp.activate()
        window.makeKeyAndOrderFront(nil)
    }

    func hide() {
        window?.orderOut(nil)
    }

    private func dismiss() {
        guard isShown else { return }
        window?.orderOut(nil)
        onDismiss()
    }

    // Clicking back into the instance closes the list, as a popover would; with nothing to return to it stays.
    func windowDidResignKey(_ notification: Notification) {
        guard let window, window.isVisible, window.attachedSheet == nil, model.returnTo != nil else { return }
        DispatchQueue.main.async { [weak self] in
            guard let self, let window = self.window, !window.isKeyWindow, window.attachedSheet == nil, NSApp.modalWindow == nil else { return }
            self.dismiss()
        }
    }
}

private final class SelectorWindow: NSWindow {
    var dismiss: () -> Void = {}

    override var canBecomeKey: Bool { true }
    override var canBecomeMain: Bool { true }

    override func cancelOperation(_ sender: Any?) {
        dismiss()
    }

    override func performClose(_ sender: Any?) {
        dismiss()
    }

    override func validateMenuItem(_ item: NSMenuItem) -> Bool {
        item.action == #selector(performClose(_:)) ? true : super.validateMenuItem(item)
    }
}
