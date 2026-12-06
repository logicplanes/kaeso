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
}

@MainActor
final class AppearanceSettings: ObservableObject {
    @Published var sidebar: SidebarStyle { didSet { save() } }
    @Published var transparency: Double { didSet { save() } }

    static let defaultTransparency = 0.5
    private let defaults: UserDefaults

    private enum Key {
        static let sidebar = "appearance.sidebar"
        static let transparency = "appearance.transparency"
    }

    init(defaults: UserDefaults = .standard) {
        self.defaults = defaults
        let saved = defaults.string(forKey: Key.sidebar).flatMap(SidebarStyle.init(rawValue:)) ?? .translucent
        sidebar = SidebarStyle.available.contains(saved) ? saved : .translucent
        transparency = defaults.object(forKey: Key.transparency) == nil ? Self.defaultTransparency : min(1, max(0, defaults.double(forKey: Key.transparency)))
    }

    func choose(_ value: String) {
        guard let style = SidebarStyle(rawValue: value), SidebarStyle.available.contains(style) else { return }
        sidebar = style
    }

    var shellState: ShellAppearance {
        ShellAppearance(sidebar: sidebar.rawValue, transparency: transparency, styles: SidebarStyle.available.map(\.rawValue))
    }

    private func save() {
        defaults.set(sidebar.rawValue, forKey: Key.sidebar)
        defaults.set(transparency, forKey: Key.transparency)
    }
}

// How strongly the window's material shows: at the middle of the slider the system material as it is, toward
// "less" a veil of the window's color over it, toward "more" the material itself thins out.
enum Translucency {
    static func veil(_ transparency: Double) -> Double { max(0, 0.5 - transparency) * 1.7 }
    static func materialAlpha(_ transparency: Double) -> Double { transparency <= 0.5 ? 1 : 1 - (transparency - 0.5) * 1.1 }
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
