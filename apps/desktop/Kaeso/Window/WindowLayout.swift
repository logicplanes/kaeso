import AppKit

// The console's page fills the window beside the sidebar, up to its top edge: its header is the title bar's row, and its corners
// are the window's own (shell.css). The title bar is AppKit's (TitlebarMetrics) and never scales with the page.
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

    // What the page needs, in its own pixels: the rail is as wide as the window buttons with the same room on both sides of them,
    // and the page's line leaves room for back and forward, or for all three buttons while the panel is hidden.
    @MainActor
    func geometry(leading: CGFloat, rail: CGFloat, card: ShellGeometry.ShowsCard) -> ShellGeometry {
        let history = Titlebar.lineEdge + 2 * Titlebar.buttonSize + Titlebar.buttonGap + Titlebar.pageGap
        return ShellGeometry(
            titlebar: (titlebar / zoom).rounded(),
            leading: (leading / zoom).rounded(),
            rail: Self.rail(rail, zoom: zoom) / zoom,
            inset: Card.inset / zoom,
            corner: Card.radius / zoom,
            history: history / zoom,
            controls: (history + Titlebar.buttonSize + Titlebar.sidebarGap) / zoom,
            card: card
        )
    }

    // The console's rail is 52 CSS pixels wide and never gets narrower, so a page zoomed far in widens it past the buttons' own room.
    static func rail(_ width: CGFloat, zoom: CGFloat) -> CGFloat { max(width, 52 * zoom) }

    static func page(in bounds: NSRect, sidebar: CGFloat, inset: CGFloat = 0) -> NSRect {
        let x = min(sidebar, bounds.width)
        return NSRect(x: x, y: inset, width: max(0, bounds.width - x - inset), height: max(0, bounds.height - 2 * inset))
    }
}

// Beside a rail the sidebar's panel and the page are one card on the window's ground, its corners on the window's centres.
enum Card {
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
