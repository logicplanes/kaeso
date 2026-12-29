import AppKit

// The card's left edge on its way between the rail and the window's own edge. Everything is laid out for its end at once; what the
// window draws itself is carried there by its layers, and the page's part by the page (ShellScript.swift), both on this one curve.
struct CardGlide: Equatable, Sendable {
    // The curve of the console's own sidebar, --k-ease-drawer, so that the two feel like one thing, and longer than its
    // --k-duration-overlay, since the card moves once per sign-in and not at every press. The page's part takes this time too.
    static let duration: TimeInterval = 0.32
    static let curve = (x1: 0.32, y1: 0.72, x2: 0.0, y2: 1.0)
    // The window and the page draw apart, and what a page starts takes a few frames to the screen. Both wait that long, so that
    // they leave together and none of the way is lost.
    static let lead: TimeInterval = 0.05

    let from: CGFloat
    let to: CGFloat
    let announced: CFTimeInterval

    private var leaves: CFTimeInterval { announced + Self.lead }

    func isOver(at now: CFTimeInterval) -> Bool { now >= leaves + Self.duration }
    func edge(at now: CFTimeInterval) -> CGFloat { from + (to - from) * Self.progress((now - leaves) / Self.duration) }

    static func progress(_ time: Double) -> CGFloat {
        guard time > 0 else { return 0 }
        guard time < 1 else { return 1 }
        let along = { (a: Double, b: Double, t: Double) in 3 * a * t * (1 - t) * (1 - t) + 3 * b * t * t * (1 - t) + t * t * t }
        var low = 0.0, high = 1.0
        for _ in 0..<30 {
            let middle = (low + high) / 2
            if along(curve.x1, curve.x2, middle) < time { low = middle } else { high = middle }
        }
        return along(curve.y1, curve.y2, (low + high) / 2)
    }

    enum Part {
        // The card itself, whose right edge stands still.
        case card
        // A card that shows more or less of what lies in it, which stands still too.
        case window
        // Words in the card's middle, and those that leave with it.
        case words, wordsLeaving
    }

    @MainActor
    func carry(_ layer: CALayer?, as part: Part) {
        guard let layer else { return }
        let way = from - to
        let pieces: [(String, CGFloat, CGFloat)] = switch part {
        case .card: [("position.x", way * (1 - layer.anchorPoint.x), 0), ("bounds.size.width", -way, 0)]
        case .window: [("position.x", way * (1 - layer.anchorPoint.x), 0), ("bounds.size.width", -way, 0), ("bounds.origin.x", way, 0)]
        case .words: [("position.x", way / 2, 0)]
        case .wordsLeaving: [("position.x", 0, -way / 2)]
        }
        for (path, start, end) in pieces { animate(layer, path, from: start, to: end, adding: true, in: Self.duration) }
    }

    // What comes does so all the way; what leaves is gone in its first third, before the other stands there.
    @MainActor
    func fade(_ layer: CALayer?, from start: Float, to end: Float) {
        guard let layer, start != end else { return }
        animate(layer, "opacity", from: CGFloat(start), to: CGFloat(end), adding: false, in: end < start ? Self.duration / 3 : Self.duration)
    }

    @MainActor
    private func animate(_ layer: CALayer, _ path: String, from start: CGFloat, to end: CGFloat, adding: Bool, in time: TimeInterval) {
        let move = CABasicAnimation(keyPath: path)
        move.isAdditive = adding
        move.fromValue = start
        move.toValue = end
        move.beginTime = layer.convertTime(leaves, from: nil)
        move.fillMode = .backwards
        move.duration = time
        move.timingFunction = CAMediaTimingFunction(controlPoints: Float(Self.curve.x1), Float(Self.curve.y1), Float(Self.curve.x2), Float(Self.curve.y2))
        layer.add(move, forKey: Self.key(path))
    }

    @MainActor
    static func stop(_ layer: CALayer?) {
        for path in ["position.x", "bounds.size.width", "bounds.origin.x", "opacity"] { layer?.removeAnimation(forKey: key(path)) }
    }

    private static func key(_ path: String) -> String { "card.\(path)" }
}
