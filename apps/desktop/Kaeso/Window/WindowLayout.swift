import AppKit

// The title bar is AppKit's (TitlebarMetrics) and never scales with the page. Its row holds the page's header, over the card beside
// a rail; beside an older console's sidebar the page fills the window up to its top edge (shell.css).
struct ChromeLayout: Equatable, Sendable {
    var zoom: CGFloat
    var titlebar: CGFloat

    // The lg breakpoint, 64rem: below it an older console shows a phone bar and no sidebar.
    static let wideWidth: CGFloat = 1024
    // Below it a console with a rail has no room for the panel beside the page.
    static let dockWidth: CGFloat = 960

    static func make(zoom: CGFloat, titlebar: CGFloat) -> ChromeLayout {
        ChromeLayout(zoom: zoom > 0 ? zoom : 1, titlebar: titlebar)
    }

    static func isWide(width: CGFloat, zoom: CGFloat) -> Bool {
        width / (zoom > 0 ? zoom : 1) >= wideWidth
    }

    static func docks(width: CGFloat, zoom: CGFloat) -> Bool {
        width / (zoom > 0 ? zoom : 1) >= dockWidth
    }

    // The rail grows with a page zoomed in, and keeps its width, and so the red button's axis, in one zoomed out.
    var rail: CGFloat { Card.rail * max(1, zoom) }

    // What the page needs, in its own pixels.
    @MainActor
    func geometry(leading: CGFloat, card: ShellGeometry.ShowsCard) -> ShellGeometry {
        ShellGeometry(
            titlebar: (titlebar / zoom).rounded(),
            leading: (leading / zoom).rounded(),
            rail: rail / zoom,
            inset: Card.inset / zoom,
            corner: Card.radius / zoom,
            card: card
        )
    }

    static func page(in bounds: NSRect, sidebar: CGFloat) -> NSRect {
        let x = min(sidebar, bounds.width)
        return NSRect(x: x, y: 0, width: max(0, bounds.width - x), height: bounds.height)
    }

    func card(in bounds: NSRect, beside sidebar: CGFloat) -> NSRect {
        let x = min(sidebar, bounds.width)
        return NSRect(x: x, y: Card.inset, width: max(0, bounds.width - x - Card.inset), height: max(0, bounds.height - titlebar - Card.inset))
    }
}

// Beside a rail the sidebar's panel and the page are one card on the window's ground, under the title bar's line, its corners on
// the window's centres.
enum Card {
    // The library's --k-rail-width: the rail's icons stand in its middle, under the red window button.
    static let rail: CGFloat = 52
    static let inset: CGFloat = 8
    @MainActor static var radius: CGFloat { max(6, SystemWindow.cornerRadius - inset) }
}

// The glass pane of a sidebar without a rail floats inside the window, with the corners of a sidebar of macOS 26.
enum GlassPane {
    static let inset: CGFloat = 8
    static let radius: CGFloat = 26 - inset
    // How far shell.css moves the sidebar's rows in from the pane's edges.
    static let padding: CGFloat = 6
}

enum WindowTitle {
    // Mission Control, the Window menu and VoiceOver read the title: the page's own while the console shows, else the instance's name.
    static func text(pageTitle: String?, instanceName: String?, mode: InstancePage.Mode, failed: Bool) -> String {
        guard let instanceName else { return "Kaeso" }
        let page = pageTitle?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        let showsPage = mode == .console || mode == .publicPage
        return showsPage && !failed && !page.isEmpty ? page : instanceName
    }
}
