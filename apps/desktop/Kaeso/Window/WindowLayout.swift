import AppKit

// The console's page fills the window beside the sidebar, up to its top edge: its header is the title bar's row, and its corners
// are the window's own (shell.css). The title bar is AppKit's (TitlebarMetrics) and never scales with the page.
struct ChromeLayout: Equatable, Sendable {
    var zoom: CGFloat
    var titlebar: CGFloat

    // The console's lg breakpoint, 64rem: below it the console shows its phone bar and no sidebar.
    static let wideWidth: CGFloat = 1024

    static func make(zoom: CGFloat, titlebar: CGFloat) -> ChromeLayout {
        ChromeLayout(zoom: zoom > 0 ? zoom : 1, titlebar: titlebar)
    }

    static func isWide(width: CGFloat, zoom: CGFloat) -> Bool {
        width / (zoom > 0 ? zoom : 1) >= wideWidth
    }

    func geometry(leading: CGFloat) -> ShellGeometry {
        ShellGeometry(titlebar: (titlebar / zoom).rounded(), leading: (leading / zoom).rounded())
    }

    static func page(in bounds: NSRect, sidebar: CGFloat) -> NSRect {
        let x = min(sidebar, bounds.width)
        return NSRect(x: x, y: 0, width: bounds.width - x, height: bounds.height)
    }
}

// The glass sidebar floats inside the window, its corners on the same centre as the window's, whose radius under a toolbar is 26 points.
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
