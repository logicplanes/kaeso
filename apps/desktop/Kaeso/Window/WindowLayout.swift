import AppKit

// Where the window's own controls sit for the page it shows. The console's header is 52 CSS pixels tall and, with Liquid
// Glass on a wide window, sits on a card 8 pixels into the window; page zoom scales both, so the controls follow it.
struct ChromeLayout: Equatable, Sendable {
    var zoom: CGFloat
    var inset: CGFloat
    var center: CGFloat
    var band: CGFloat
    var radius: CGFloat

    // The console's lg breakpoint, 64rem: below it the console shows its phone bar and no glass card.
    static let wideWidth: CGFloat = 1024

    static func make(style: SidebarStyle, zoom: CGFloat, width: CGFloat, showsConsole: Bool) -> ChromeLayout {
        let zoom = zoom > 0 ? zoom : 1
        let glassCard = style == .glass && showsConsole && isWide(width: width, zoom: zoom)
        let inset = glassCard ? Titlebar.glassInset * zoom : 0
        let half = Titlebar.height / 2 * zoom
        return ChromeLayout(zoom: zoom, inset: inset, center: inset + half, band: inset + half * 2, radius: Titlebar.glassRadius * zoom)
    }

    static func isWide(width: CGFloat, zoom: CGFloat) -> Bool {
        width / (zoom > 0 ? zoom : 1) >= wideWidth
    }

    func geometry(leading: CGFloat) -> ShellGeometry {
        ShellGeometry(titlebar: (band / zoom).rounded(), leading: (leading / zoom).rounded())
    }
}

enum PageCard {
    static func frame(in bounds: NSRect, style: SidebarStyle, layout: ChromeLayout, sidebar: CGFloat, wide: Bool) -> NSRect {
        guard wide else { return bounds }
        if style == .glass {
            let x = sidebar > 0 ? sidebar : layout.inset
            return NSRect(x: x, y: layout.inset, width: max(0, bounds.width - x - layout.inset), height: max(0, bounds.height - layout.inset * 2))
        }
        return NSRect(x: sidebar, y: 0, width: max(0, bounds.width - sidebar), height: bounds.height)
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
