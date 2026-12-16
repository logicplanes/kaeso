import AppKit

// Where the page's parts sit around the window's title bar. The title bar is AppKit's (TitlebarMetrics) and never scales
// with the page. Below it the console draws its card, on a wide window 8 CSS pixels in from the window's other edges
// (shell.css); page zoom scales those pixels, so the card's inset and radius follow it.
struct ChromeLayout: Equatable, Sendable {
    var zoom: CGFloat
    var titlebar: CGFloat
    var inset: CGFloat
    var radius: CGFloat

    // The console's lg breakpoint, 64rem: below it the console shows its phone bar and no card.
    static let wideWidth: CGFloat = 1024

    static func make(zoom: CGFloat, width: CGFloat, showsConsole: Bool, titlebar: CGFloat) -> ChromeLayout {
        let zoom = zoom > 0 ? zoom : 1
        let inset = showsConsole && isWide(width: width, zoom: zoom) ? Titlebar.cardInset * zoom : 0
        return ChromeLayout(zoom: zoom, titlebar: titlebar, inset: inset, radius: Titlebar.cardRadius * zoom)
    }

    static func isWide(width: CGFloat, zoom: CGFloat) -> Bool {
        width / (zoom > 0 ? zoom : 1) >= wideWidth
    }

    func geometry(leading: CGFloat) -> ShellGeometry {
        ShellGeometry(titlebar: (titlebar / zoom).rounded(), leading: (leading / zoom).rounded(), control: (Titlebar.buttonSize / zoom).rounded())
    }

    // The page starts its content at the title bar's height in whole CSS pixels, so a zoomed page may start a fraction of a
    // point off the title bar; the window's own views follow the page.
    var contentTop: CGFloat { geometry(leading: 0).titlebar * zoom }
}

enum PageCard {
    static func frame(in bounds: NSRect, layout: ChromeLayout, sidebar: CGFloat, wide: Bool) -> NSRect {
        guard wide else { return bounds }
        let x = sidebar > 0 ? sidebar : layout.inset
        return NSRect(
            x: x, y: layout.inset,
            width: max(0, bounds.width - x - layout.inset), height: max(0, bounds.height - layout.contentTop - layout.inset)
        )
    }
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
