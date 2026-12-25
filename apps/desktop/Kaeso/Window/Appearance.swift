import AppKit
import Combine

enum SidebarStyle: String, CaseIterable, Identifiable, Sendable {
    case translucent
    case glass
    case solid

    var id: String { rawValue }

    var title: String {
        switch self {
        case .translucent: String(localized: "Translucent")
        case .glass: String(localized: "Liquid Glass")
        case .solid: String(localized: "Solid")
        }
    }

    static var glassAvailable: Bool {
        if #available(macOS 26.0, *) { true } else { false }
    }

    static var available: [SidebarStyle] { allCases.filter { $0 != .glass || glassAvailable } }

    // Reduce Transparency asks for opaque windows, so every look draws as solid while it's on.
    static func effective(_ chosen: SidebarStyle, glassAvailable: Bool = glassAvailable, reduceTransparency: Bool) -> SidebarStyle {
        if reduceTransparency { return .solid }
        return chosen == .glass && !glassAvailable ? .translucent : chosen
    }
}

@MainActor
final class AppearanceSettings: ObservableObject {
    @Published var sidebar: SidebarStyle { didSet { save() } }
    @Published var transparency: Double { didSet { save() } }
    @Published private(set) var reducesTransparency: Bool

    static let defaultTransparency = 0.5
    private let defaults: UserDefaults
    private let systemReducesTransparency: () -> Bool
    private var accessibility: NSObjectProtocol?

    private enum Key {
        static let sidebar = "appearance.sidebar"
        static let transparency = "appearance.transparency"
    }

    init(defaults: UserDefaults = .standard, reduceTransparency: @escaping () -> Bool = { NSWorkspace.shared.accessibilityDisplayShouldReduceTransparency }) {
        self.defaults = defaults
        systemReducesTransparency = reduceTransparency
        reducesTransparency = reduceTransparency()
        let saved = defaults.string(forKey: Key.sidebar).flatMap(SidebarStyle.init(rawValue:)) ?? .translucent
        sidebar = SidebarStyle.available.contains(saved) ? saved : .translucent
        transparency = defaults.object(forKey: Key.transparency) == nil ? Self.defaultTransparency : min(1, max(0, defaults.double(forKey: Key.transparency)))
        accessibility = NSWorkspace.shared.notificationCenter.addObserver(forName: NSWorkspace.accessibilityDisplayOptionsDidChangeNotification, object: nil, queue: .main) { [weak self] _ in
            MainActor.assumeIsolated { self?.systemSettingsChanged() }
        }
    }

    func systemSettingsChanged() {
        let reduce = systemReducesTransparency()
        if reduce != reducesTransparency { reducesTransparency = reduce }
    }

    var effective: SidebarStyle { SidebarStyle.effective(sidebar, reduceTransparency: reducesTransparency) }

    func choose(_ value: String) {
        guard let style = SidebarStyle(rawValue: value), SidebarStyle.available.contains(style) else { return }
        sidebar = style
    }

    // While Reduce Transparency is on, the console offers solid alone, so its choice can't promise a look the window won't draw.
    var shellState: ShellAppearance {
        let styles = reducesTransparency ? [SidebarStyle.solid] : SidebarStyle.available
        return ShellAppearance(sidebar: effective.rawValue, transparency: transparency, styles: styles.map(\.rawValue))
    }

    private func save() {
        defaults.set(sidebar.rawValue, forKey: Key.sidebar)
        defaults.set(transparency, forKey: Key.transparency)
    }
}

// How strongly the window's material shows: at the middle of the slider the system material as it is, toward
// "less" a veil of the window's color over it, toward "more" the material itself thins out, no further than text on it still reads over any picture.
enum Translucency {
    static func veil(_ transparency: Double) -> Double { max(0, 0.5 - transparency) * 1.7 }
    // How strongly the ground tints the glass that lies on the desktop alone.
    static func groundTint(_ transparency: Double) -> Double { 0.9 - transparency * 0.6 }
    static func materialAlpha(_ transparency: Double) -> Double { transparency <= 0.5 ? 1 : 1 - (transparency - 0.5) * 0.6 }
}

@MainActor
final class VeilView: NSView {
    var color: NSColor = .windowBackgroundColor { didSet { needsDisplay = true } }
    var amount: Double = 0 { didSet { needsDisplay = true; isHidden = amount <= 0 } }

    override var wantsUpdateLayer: Bool { true }

    override func updateLayer() {
        layer?.backgroundColor = color.withAlphaComponent(amount).cgColor
    }

    override func viewDidChangeEffectiveAppearance() {
        super.viewDidChangeEffectiveAppearance()
        needsDisplay = true
    }

    override func hitTest(_ point: NSPoint) -> NSView? { nil }
}

enum CSSColor {
    // The console reports its panel color as getComputedStyle gives it: rgb(…) or rgba(…), in sRGB.
    static func parse(_ text: String?) -> NSColor? {
        guard let text, let open = text.firstIndex(of: "("), let close = text.lastIndex(of: ")"), text.hasPrefix("rgb") else { return nil }
        let parts = text[text.index(after: open)..<close]
            .split(whereSeparator: { $0 == "," || $0 == " " || $0 == "/" })
            .compactMap { Double($0) }
        guard parts.count >= 3 else { return nil }
        let alpha = parts.count >= 4 ? parts[3] : 1
        guard alpha > 0 else { return nil }
        return NSColor(srgbRed: parts[0] / 255, green: parts[1] / 255, blue: parts[2] / 255, alpha: alpha)
    }
}
