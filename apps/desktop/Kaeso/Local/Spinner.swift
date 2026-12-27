import SwiftUI

// The console's own spinner, so the page before the console and the console itself wait alike: three routes on a ring that move
// on by a third of a turn per beat. Core Animation turns it, which costs the app nothing during a long download.
struct Spinner: NSViewRepresentable {
    var size: CGFloat = 14
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    func makeNSView(context: Context) -> SpinnerView { SpinnerView(size: size) }

    func updateNSView(_ view: SpinnerView, context: Context) { view.turns = !reduceMotion }

    func sizeThatFits(_ proposal: ProposedViewSize, nsView: SpinnerView, context: Context) -> CGSize? { CGSize(width: size, height: size) }
}

final class SpinnerView: NSView {
    var turns: Bool? { didSet { if turns != oldValue { move() } } }
    private let ring = CALayer()
    private let routes = [CAShapeLayer(), CAShapeLayer(), CAShapeLayer()]
    private static let shades: [Float] = [1, 0.22, 0.5]
    private static let turn: CFTimeInterval = 1.8

    init(size: CGFloat) {
        super.init(frame: NSRect(x: 0, y: 0, width: size, height: size))
        wantsLayer = true
        layer?.addSublayer(ring)
        ring.frame = bounds
        let line: CGFloat = size > 20 ? 2 : 1.5
        for (index, route) in routes.enumerated() {
            let path = CGMutablePath()
            let start = CGFloat(72 - 120 * index) * .pi / 180
            path.addArc(center: CGPoint(x: size / 2, y: size / 2), radius: (size - line) / 2 - 1, startAngle: start, endAngle: start - 84 * .pi / 180, clockwise: true)
            route.path = path
            route.fillColor = nil
            route.lineWidth = line
            route.lineCap = .round
            route.opacity = Self.shades[index]
            ring.addSublayer(route)
        }
        setAccessibilityElement(false)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not used") }

    override var wantsUpdateLayer: Bool { true }

    override func updateLayer() {
        effectiveAppearance.performAsCurrentDrawingAppearance {
            for route in routes { route.strokeColor = NSColor.labelColor.cgColor }
        }
    }

    override func viewDidChangeEffectiveAppearance() {
        super.viewDidChangeEffectiveAppearance()
        needsDisplay = true
    }

    // Leaving a window takes a layer's animations with it.
    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        for route in routes { route.contentsScale = window?.backingScaleFactor ?? 2 }
        if window != nil { move() }
    }

    private func move() {
        guard let turns else { return }
        ring.removeAllAnimations()
        for route in routes { route.removeAllAnimations() }
        if turns {
            ring.add(loop("transform.rotation.z", [0, 1, 2, 3].map { -$0 * 2 * .pi / 3 }), forKey: "turn")
        } else {
            for (index, route) in routes.enumerated() {
                let passing = [0, 1, 2, 3].map { Double(Self.shades[(index + 2 * $0) % 3]) }
                route.add(loop("opacity", passing), forKey: "pass")
            }
        }
    }

    private func loop(_ keyPath: String, _ values: [Double]) -> CAAnimation {
        let animation = CAKeyframeAnimation(keyPath: keyPath)
        animation.values = values
        animation.timingFunctions = Array(repeating: CAMediaTimingFunction(controlPoints: 0.4, 0, 0.6, 1), count: values.count - 1)
        animation.duration = Self.turn
        animation.repeatCount = .infinity
        animation.isRemovedOnCompletion = false
        return animation
    }
}
