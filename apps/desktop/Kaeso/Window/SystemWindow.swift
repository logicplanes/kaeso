import AppKit

// What AppKit alone decides about a window with a unified toolbar, and changes even between updates of one macOS: read once,
// from a window nobody sees.
@MainActor
enum SystemWindow {
    // From the last window button to a toolbar's first item as wide as Kaeso's buttons.
    static var itemGap: CGFloat { measured.itemGap }
    static var cornerRadius: CGFloat { measured.cornerRadius }

    private static let measured = measure()

    private static func measure() -> (itemGap: CGFloat, cornerRadius: CGFloat) {
        let window = NSWindow(
            contentRect: NSRect(origin: .zero, size: WindowFrame.preferredSize),
            styleMask: [.titled, .closable, .miniaturizable, .resizable, .fullSizeContentView],
            backing: .buffered,
            defer: true
        )
        window.isReleasedWhenClosed = false
        window.titleVisibility = .hidden
        window.titlebarAppearsTransparent = true
        window.toolbarStyle = .unified
        let source = FirstItem()
        let toolbar = NSToolbar(identifier: "app.kaeso.measure")
        toolbar.displayMode = .iconOnly
        toolbar.delegate = source
        window.toolbar = toolbar
        window.layoutIfNeeded()
        let end = TitlebarMetrics.read(from: window)?.end ?? 0
        let start = source.view.convert(source.view.bounds, to: nil).minX
        return (max(start - end, Titlebar.Gaps.usual.back), cornerRadius(of: window))
    }

    private static func cornerRadius(of window: NSWindow) -> CGFloat {
        guard #available(macOS 27.0, *) else {
            // AppKit doesn't tell before macOS 27; under a unified toolbar it is 26 points on macOS 26 and 10 on the ones before.
            return if #available(macOS 26.0, *) { 26 } else { 10 }
        }
        #if compiler(>=6.4)
        let whole = ConcentricView(frame: window.contentView?.bounds ?? .zero)
        window.contentView?.addSubview(whole)
        window.layoutIfNeeded()
        if let radii = whole.effectiveCornerRadii { return radii.topLeft }
        #endif
        return 16
    }
}

@MainActor
private final class FirstItem: NSObject, NSToolbarDelegate {
    private static let item = NSToolbarItem.Identifier("first")
    let view = NSView()

    func toolbarDefaultItemIdentifiers(_ toolbar: NSToolbar) -> [NSToolbarItem.Identifier] { [Self.item] }

    func toolbarAllowedItemIdentifiers(_ toolbar: NSToolbar) -> [NSToolbarItem.Identifier] { [Self.item] }

    func toolbar(_ toolbar: NSToolbar, itemForItemIdentifier identifier: NSToolbarItem.Identifier, willBeInsertedIntoToolbar flag: Bool) -> NSToolbarItem? {
        view.translatesAutoresizingMaskIntoConstraints = false
        NSLayoutConstraint.activate([
            view.widthAnchor.constraint(equalToConstant: Titlebar.Gaps.usual.width),
            view.heightAnchor.constraint(equalToConstant: Titlebar.buttonSize),
        ])
        let item = NSToolbarItem(itemIdentifier: identifier)
        item.view = view
        item.isBordered = false
        return item
    }
}

#if compiler(>=6.4)
@available(macOS 27.0, *)
private final class ConcentricView: NSView {
    override var cornerConfiguration: NSViewCornerConfiguration? { .uniformCorners(radius: .containerConcentric) }
}
#endif
