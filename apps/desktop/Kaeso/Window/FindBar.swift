import AppKit

@MainActor
final class FindBar: NSView, NSSearchFieldDelegate {
    static let size = NSSize(width: 360, height: 40)

    var onFind: (_ text: String, _ backwards: Bool) -> Void = { _, _ in }
    var onRecount: () -> Void = {}
    var onClose: () -> Void = {}
    let field = NSSearchField()
    private let status = NSTextField(labelWithString: "")
    private lazy var previous = Self.button(.chevronUp16, String(localized: "Previous Match"), self, #selector(findPrevious(_:)))
    private lazy var next = Self.button(.chevronDown16, String(localized: "Next Match"), self, #selector(findNext(_:)))
    private lazy var done = Self.button(.close16, String(localized: "Done"), self, #selector(close(_:)))

    override init(frame: NSRect) {
        super.init(frame: frame)
        isHidden = true
        setAccessibilityElement(true)
        setAccessibilityRole(.group)
        setAccessibilityLabel(String(localized: "Find in Page"))

        field.placeholderString = String(localized: "Find in Page")
        field.setAccessibilityLabel(String(localized: "Find in Page"))
        field.sendsSearchStringImmediately = true
        field.sendsWholeSearchString = false
        field.focusRingType = .none
        field.controlSize = .regular
        field.delegate = self
        if let cell = field.cell as? NSSearchFieldCell {
            cell.searchButtonCell?.image = NSImage(resource: .search14)
            cell.cancelButtonCell?.image = NSImage(resource: .close14)
        }
        field.target = self
        field.action = #selector(search(_:))
        status.font = .monospacedDigitSystemFont(ofSize: 11, weight: .regular)
        status.textColor = .secondaryLabelColor
        status.setContentCompressionResistancePriority(.required, for: .horizontal)
        status.isHidden = true

        let row = NSStackView(views: [field, status, previous, next, done])
        row.orientation = .horizontal
        row.spacing = 2
        row.setCustomSpacing(8, after: field)
        row.setCustomSpacing(6, after: status)
        row.setCustomSpacing(6, after: next)
        row.edgeInsets = NSEdgeInsets(top: 0, left: 8, bottom: 0, right: 6)
        row.translatesAutoresizingMaskIntoConstraints = false

        let surface = Self.surface(around: row)
        surface.translatesAutoresizingMaskIntoConstraints = false
        addSubview(surface)
        NSLayoutConstraint.activate([
            surface.leadingAnchor.constraint(equalTo: leadingAnchor),
            surface.trailingAnchor.constraint(equalTo: trailingAnchor),
            surface.topAnchor.constraint(equalTo: topAnchor),
            surface.bottomAnchor.constraint(equalTo: bottomAnchor),
        ])
        shadow = NSShadow()
        wantsLayer = true
        layer?.shadowColor = NSColor.black.cgColor
        layer?.shadowOpacity = 0.12
        layer?.shadowRadius = 12
        layer?.shadowOffset = CGSize(width: 0, height: -4)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not used") }

    private static func surface(around row: NSView) -> NSView {
        if #available(macOS 26.0, *) {
            let glass = NSGlassEffectView()
            glass.cornerRadius = size.height / 2
            let content = NSView()
            content.addSubview(row)
            pin(row, to: content)
            glass.contentView = content
            return glass
        }
        let effect = NSVisualEffectView()
        effect.material = .popover
        effect.blendingMode = .withinWindow
        effect.state = .active
        effect.wantsLayer = true
        effect.layer?.cornerRadius = 12
        effect.layer?.cornerCurve = .continuous
        effect.layer?.masksToBounds = true
        effect.addSubview(row)
        pin(row, to: effect)
        return effect
    }

    private static func pin(_ view: NSView, to container: NSView) {
        NSLayoutConstraint.activate([
            view.leadingAnchor.constraint(equalTo: container.leadingAnchor),
            view.trailingAnchor.constraint(equalTo: container.trailingAnchor),
            view.centerYAnchor.constraint(equalTo: container.centerYAnchor),
        ])
    }

    private static func button(_ icon: ImageResource, _ label: String, _ target: AnyObject, _ action: Selector) -> NSButton {
        let button = NSButton(image: NSImage(resource: icon), target: target, action: action)
        button.isBordered = false
        button.bezelStyle = .accessoryBarAction
        button.toolTip = label
        button.setAccessibilityLabel(label)
        button.contentTintColor = .secondaryLabelColor
        button.translatesAutoresizingMaskIntoConstraints = false
        NSLayoutConstraint.activate([button.widthAnchor.constraint(equalToConstant: 26), button.heightAnchor.constraint(equalToConstant: 26)])
        return button
    }

    var isShown: Bool { !isHidden }
    var text: String { field.stringValue }

    // As in Safari, showing the bar again on the text it holds keeps the current match and only counts again.
    func show(with text: String? = nil, searching: Bool = true) {
        let changed = text.map { !$0.isEmpty && $0 != field.stringValue } ?? false
        if changed, let text { field.stringValue = text }
        let appearing = isHidden
        isHidden = false
        if appearing && !NSWorkspace.shared.accessibilityDisplayShouldReduceMotion {
            alphaValue = 0
            NSAnimationContext.runAnimationGroup { context in
                context.duration = 0.15
                animator().alphaValue = 1
            }
        }
        window?.makeFirstResponder(field)
        field.currentEditor()?.selectAll(nil)
        guard searching, !field.stringValue.isEmpty else { return }
        if changed { onFind(field.stringValue, false) } else { onRecount() }
    }

    var summary: String { status.isHidden ? "" : status.stringValue }

    func report(_ matches: FindMatches?) {
        status.stringValue = field.stringValue.isEmpty ? "" : matches?.summary ?? ""
        status.isHidden = status.stringValue.isEmpty
    }

    @objc func search(_ sender: Any?) {
        if field.stringValue.isEmpty { return report(nil) }
        onFind(field.stringValue, false)
    }

    @objc func findNext(_ sender: Any?) {
        guard !field.stringValue.isEmpty else { return show() }
        onFind(field.stringValue, false)
    }

    @objc func findPrevious(_ sender: Any?) {
        guard !field.stringValue.isEmpty else { return show() }
        onFind(field.stringValue, true)
    }

    @objc func close(_ sender: Any?) {
        isHidden = true
        report(nil)
        onClose()
    }

    func control(_ control: NSControl, textView: NSTextView, doCommandBy selector: Selector) -> Bool {
        switch selector {
        case #selector(NSResponder.insertNewline(_:)):
            NSApp.currentEvent?.modifierFlags.contains(.shift) == true ? findPrevious(nil) : findNext(nil)
            return true
        case #selector(NSResponder.cancelOperation(_:)):
            close(nil)
            return true
        default:
            return false
        }
    }
}
