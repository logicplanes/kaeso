import AppKit

// The one bar on the app's Dock icon, for what takes minutes and goes on without a window.
@MainActor
final class DockTile {
    static let shared = DockTile()

    // In the order in which one of them gets the bar.
    enum Source: CaseIterable { case locals, downloads }

    struct Load: Equatable {
        // Nil while nobody knows how much there is.
        var fraction: Double?
        var count = 1
    }

    private(set) var loads: [Source: Load] = [:]
    private let bar = DockProgressView()

    var shown: Load? { Source.allCases.lazy.compactMap { self.loads[$0] }.first }

    func show(_ load: Load?, from source: Source) {
        guard loads[source] != load else { return }
        loads[source] = load
        let dock = NSApp.dockTile
        guard let shown else {
            dock.contentView = nil
            dock.badgeLabel = nil
            return dock.display()
        }
        bar.fraction = shown.fraction
        if dock.contentView !== bar { dock.contentView = bar }
        dock.badgeLabel = shown.count > 1 ? NumberFormatter.localizedString(from: NSNumber(value: shown.count), number: .none) : nil
        dock.display()
    }
}

@MainActor
private final class DockProgressView: NSView {
    var fraction: Double? { didSet { needsDisplay = true } }

    override func draw(_ dirtyRect: NSRect) {
        NSApp.applicationIconImage?.draw(in: bounds)
        let track = NSRect(x: bounds.width * 0.14, y: bounds.height * 0.1, width: bounds.width * 0.72, height: max(6, bounds.height * 0.085))
        let radius = track.height / 2
        NSColor.black.withAlphaComponent(0.55).setFill()
        NSBezierPath(roundedRect: track, xRadius: radius, yRadius: radius).fill()
        let inner = track.insetBy(dx: 1.5, dy: 1.5)
        let share = fraction ?? 0.1
        let fill = NSRect(x: inner.minX, y: inner.minY, width: max(inner.height, inner.width * share), height: inner.height)
        NSColor.white.setFill()
        NSBezierPath(roundedRect: fill, xRadius: inner.height / 2, yRadius: inner.height / 2).fill()
    }
}
