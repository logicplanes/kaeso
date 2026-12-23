import AppKit
import SwiftUI

enum SelectorLayout {
    static let width: CGFloat = 600
    static let cornerRadius: CGFloat = 26
    static let clipRadius: CGFloat = cornerRadius - 2
    static let fieldHeight: CGFloat = 60
    static let welcomeHeight: CGFloat = 232
    static let rowHeight: CGFloat = 56
    static let rowSpacing: CGFloat = 2
    static let listInset: CGFloat = 10
    static let footerHeight: CGFloat = 44
    static let emptyHeight: CGFloat = 56

    static let rowLeading: CGFloat = 10
    static let rowIcon: CGFloat = 36
    static let rowGap: CGFloat = 12
    static let textLeading = listInset + rowLeading + rowIcon + rowGap

    // The search symbol and the problem's symbol sit on the rows' icon column, so every line of text starts at the same edge.
    static let iconColumn: CGFloat = 22
    static let iconLeading = listInset + rowLeading + rowIcon / 2 - iconColumn / 2
    static let iconGap = textLeading - iconLeading - iconColumn

    // Lines and fills are a shade of the text color; Increase Contrast asks for edges that hold against any background.
    static func ink(_ standard: Double, contrast: ColorSchemeContrast) -> Double {
        contrast == .increased ? min(1, max(standard * 2.5, 0.25)) : standard
    }

    static func scrollAnimation(reduceMotion: Bool) -> Animation? {
        reduceMotion ? nil : .snappy(duration: 0.16)
    }

    // Six rows and half of the next, so a longer list shows that it scrolls.
    static let visibleRows = 6.5

    static func listHeight(rows: Int) -> CGFloat {
        let shown = min(Double(rows), visibleRows)
        let gaps = max(0, ceil(shown) - 1)
        let inset = Double(rows) > visibleRows ? listInset : listInset * 2
        return (shown * rowHeight + gaps * rowSpacing + inset).rounded(.up)
    }

    // The tallest the panel gets, so it is placed where it can grow down without leaving the screen.
    static let tallest: CGFloat = fieldHeight + 1 + listHeight(rows: 100) + 64 + 1 + footerHeight
}

struct SelectorView: View {
    @ObservedObject var model: SelectorModel
    @ObservedObject var store: InstanceStore
    var onHeightChange: @MainActor (CGFloat) -> Void = { _ in }
    var onEscape: @MainActor () -> Void = {}
    @FocusState private var fieldFocused: Bool
    @Environment(\.colorSchemeContrast) private var contrast
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        VStack(spacing: 0) {
            head
                .fixedSize(horizontal: false, vertical: true)
                .onGeometryChange(for: CGFloat.self) { $0.size.height.rounded(.up) } action: { height in
                    onHeightChange(height + 1 + SelectorLayout.footerHeight)
                }
                .frame(maxHeight: .infinity, alignment: .top)
                .clipped()
            Hairline()
            footer
        }
        .frame(width: SelectorLayout.width)
        .overlay {
            if !Self.onGlass {
                RoundedRectangle(cornerRadius: SelectorLayout.cornerRadius, style: .circular)
                    .strokeBorder(Color.primary.opacity(SelectorLayout.ink(0.12, contrast: contrast)), lineWidth: 1)
                    .allowsHitTesting(false)
            }
        }
        .onAppear { fieldFocused = true }
        .onChange(of: model.problem) { _, problem in
            guard problem != nil, let title = model.problemTitle else { return }
            AccessibilityNotification.Announcement(title).post()
        }
        .alert(String(localized: "Rename Instance"), isPresented: Binding(get: { model.renaming != nil }, set: { if !$0 { model.renaming = nil } }), presenting: model.renaming) { instance in
            RenameField(instance: instance) { name in store.rename(instance.id, to: name) }
            Button(String(localized: "Cancel"), role: .cancel) {}
        } message: { _ in
            Text("The name shows only in this app; the install keeps its own.")
        }
        .alert(
            model.removing.map { String(localized: "Remove “\($0.name)”?") } ?? "",
            isPresented: Binding(get: { model.removing != nil }, set: { if !$0 { model.removing = nil } }),
            presenting: model.removing
        ) { instance in
            Button(String(localized: "Remove"), role: .destructive) { model.remove(instance) }
            Button(String(localized: "Cancel"), role: .cancel) {}
        } message: { _ in
            Text("The app signs you out of this instance and forgets its address. The install itself doesn’t change.")
        }
    }

    private var head: some View {
        let rows = model.rows
        let first = store.instances.isEmpty
        return VStack(spacing: 0) {
            if first { Welcome() }
            field
                .background { if first { FieldPlate() } }
            Hairline()
                .opacity(first ? 0 : 1)
            if rows.isEmpty {
                Text(model.addressNote ?? String(localized: "No matching instances"))
                    .font(.system(size: 13))
                    .foregroundStyle(.secondary)
                    .fixedSize(horizontal: false, vertical: true)
                    .frame(maxWidth: .infinity, minHeight: SelectorLayout.emptyHeight, alignment: .leading)
                    .padding(.leading, SelectorLayout.textLeading)
                    .padding(.trailing, 20)
            } else {
                list(rows)
            }
            if let title = model.problemTitle {
                Hairline()
                ProblemBar(title: title, detail: model.problemDetail, symbol: model.problemSymbol, addAnyway: model.addAnyway)
            }
        }
    }

    private var field: some View {
        HStack(spacing: SelectorLayout.iconGap) {
            Image(systemName: symbol)
                .font(.system(size: 18, weight: .medium))
                .foregroundStyle(.secondary)
                .frame(width: SelectorLayout.iconColumn)
                .accessibilityHidden(true)
            TextField("", text: $model.query, prompt: Text(prompt))
                .textFieldStyle(.plain)
                .font(.system(size: 20))
                .focused($fieldFocused)
                .autocorrectionDisabled()
                .textContentType(.URL)
                .accessibilityLabel(String(localized: "Search instances or enter an address"))
                .onSubmit(model.activateSelection)
                .onKeyPress(.upArrow) { model.move(-1); return .handled }
                .onKeyPress(.downArrow) { model.move(1); return .handled }
                .onKeyPress(.escape) { onEscape(); return .handled }
        }
        .padding(.leading, SelectorLayout.iconLeading)
        .padding(.trailing, 20)
        .frame(height: SelectorLayout.fieldHeight)
    }

    private var symbol: String { store.instances.isEmpty ? "globe" : "magnifyingglass" }

    // Liquid Glass draws its own edge; the older popover material needs one to stand off a background of the same tone.
    private static var onGlass: Bool {
        if #available(macOS 26.0, *) { true } else { false }
    }

    private var prompt: String {
        store.instances.isEmpty ? String(localized: "Enter the address of your Kaeso install") : String(localized: "Search instances or enter an address")
    }

    private func list(_ rows: [SelectorModel.Row]) -> some View {
        ScrollViewReader { proxy in
            ScrollView {
                VStack(spacing: SelectorLayout.rowSpacing) {
                    ForEach(Array(rows.enumerated()), id: \.element.id) { index, row in
                        SelectorRow(row: row, index: index, model: model)
                            .id(row.id)
                    }
                }
                .padding(SelectorLayout.listInset)
            }
            .scrollIndicators(.automatic)
            .scrollBounceBehavior(.basedOnSize)
            .modifier(ScrollFade())
            .frame(height: SelectorLayout.listHeight(rows: rows.count))
            .accessibilityElement(children: .contain)
            .accessibilityLabel(String(localized: "Instances"))
            .onChange(of: model.selection) { _, id in
                guard let id else { return }
                withAnimation(SelectorLayout.scrollAnimation(reduceMotion: reduceMotion)) { proxy.scrollTo(id) }
            }
        }
    }

    private var footer: some View {
        HStack(spacing: 16) {
            if model.showsDemoLink {
                FooterLink(title: String(localized: "Try the demo"), action: model.openDemo)
            }
            FooterLink(title: String(localized: "Install Kaeso"), external: true, action: model.openInstallGuide)
            Spacer(minLength: 0)
            if let hint = model.returnHint {
                KeyHint(key: "↩", label: hint)
            }
        }
        .padding(.leading, 20)
        .padding(.trailing, 14)
        .frame(height: SelectorLayout.footerHeight)
    }
}

// Rows fade out where the list continues past an edge, so the half row that shows a longer list scrolls doesn't end in a hard cut.
private struct ScrollFade: ViewModifier {
    @State private var edges = Edges()

    struct Edges: Equatable {
        var top = false
        var bottom = false
    }

    func body(content: Content) -> some View {
        if #available(macOS 15.0, *) {
            content
                .onScrollGeometryChange(for: Edges.self) { geometry in
                    Edges(top: geometry.visibleRect.minY > 0.5, bottom: geometry.visibleRect.maxY < geometry.contentSize.height - 0.5)
                } action: { _, new in
                    edges = new
                }
                .mask {
                    VStack(spacing: 0) {
                        LinearGradient(colors: [.black.opacity(edges.top ? 0 : 1), .black], startPoint: .top, endPoint: .bottom)
                            .frame(height: 20)
                        Color.black
                        LinearGradient(colors: [.black, .black.opacity(edges.bottom ? 0 : 1)], startPoint: .top, endPoint: .bottom)
                            .frame(height: 28)
                    }
                    .animation(.easeOut(duration: 0.15), value: edges)
                }
        } else {
            content
        }
    }
}

private struct SelectorRow: View {
    let row: SelectorModel.Row
    let index: Int
    @ObservedObject var model: SelectorModel
    @Environment(\.colorSchemeContrast) private var contrast

    private var selected: Bool { model.selection == row.id }

    var body: some View {
        Button { model.activate(row) } label: {
            HStack(spacing: SelectorLayout.rowGap) {
                RowIcon(row: row)
                content
                Spacer(minLength: 12)
                trailing
            }
            .padding(.leading, SelectorLayout.rowLeading)
            .padding(.trailing, 12)
            .frame(height: SelectorLayout.rowHeight)
            .contentShape(Rectangle())
            .background(
                RoundedRectangle(cornerRadius: SelectorLayout.cornerRadius - SelectorLayout.listInset, style: .continuous)
                    .fill(Color.primary.opacity(selected ? SelectorLayout.ink(0.085, contrast: contrast) : 0))
            )
        }
        .buttonStyle(.plain)
        .onContinuousHover { phase in
            if case .active = phase { model.point(at: row) }
        }
        .contextMenu { menu }
        .accessibilityLabel(accessibilityLabel)
        .accessibilityValue(model.returnTo != nil && rowInstanceID == model.returnTo ? String(localized: "Current") : "")
        .accessibilityAddTraits(selected ? .isSelected : [])
    }

    private var rowInstanceID: UUID? {
        if case .instance(let instance) = row { instance.id } else { nil }
    }

    private var accessibilityLabel: String {
        switch row {
        case .instance(let instance): [instance.name, instance.detail].compactMap { $0 }.joined(separator: ", ")
        case .add(let url): String(localized: "Add \(InstanceAddress.label(for: url))")
        case .demo: String(localized: "Try the demo")
        }
    }

    @ViewBuilder
    private var content: some View {
        switch row {
        case .instance(let instance):
            RowText(title: Text(instance.name), detail: instance.detail)
        case .add(let url):
            RowText(title: Text("Add \(InstanceAddress.label(for: url))"), detail: nil)
        case .demo:
            RowText(title: Text("Try the demo"), detail: InstanceAddress.label(for: SelectorModel.demo))
        }
    }

    @ViewBuilder
    private var trailing: some View {
        switch row {
        case .instance(let instance):
            HStack(spacing: 10) {
                if instance.id == model.returnTo {
                    Text("Current")
                        .font(.system(size: 11, weight: .medium))
                        .foregroundStyle(.secondary)
                        .padding(.horizontal, 8)
                        .frame(height: 20)
                        .background(Capsule().fill(Color.primary.opacity(SelectorLayout.ink(0.07, contrast: contrast))))
                }
                if index < 9, model.query.isEmpty {
                    Text(verbatim: "⌘\(index + 1)")
                        .font(.system(size: 12).monospacedDigit())
                        .foregroundStyle(.tertiary)
                        .accessibilityHidden(true)
                }
            }
        case .add(let url) where model.checking == url:
            HStack(spacing: 8) {
                Text("Checking…")
                    .font(.system(size: 12))
                    .foregroundStyle(.secondary)
                ProgressView()
                    .controlSize(.small)
                    .scaleEffect(0.8)
                    .frame(width: 16, height: 16)
            }
        default:
            EmptyView()
        }
    }

    @ViewBuilder
    private var menu: some View {
        if case .instance(let instance) = row {
            Button(String(localized: "Open")) { model.open(instance.id) }
            Button(String(localized: "Open in Browser")) { NSWorkspace.shared.open(instance.url) }
            Button(String(localized: "Copy Address")) {
                NSPasteboard.general.clearContents()
                NSPasteboard.general.setString(instance.url.absoluteString, forType: .string)
            }
            Divider()
            Button(String(localized: "Rename…")) { model.renaming = instance }
            Button(String(localized: "Remove…"), role: .destructive) { model.removing = instance }
        }
    }
}

// The name over its address, so a long address never takes room from the name.
private struct RowText: View {
    let title: Text
    let detail: String?

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            title
                .font(.system(size: 14, weight: .semibold))
                .lineLimit(1)
                .truncationMode(.middle)
            if let detail {
                Text(detail)
                    .font(.system(size: 12))
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
                    .truncationMode(.middle)
            }
        }
    }
}

// What a person sees before the first instance: whose app this is and what the field below is for.
private struct Welcome: View {
    var body: some View {
        VStack(spacing: 0) {
            Image(nsImage: NSApp.applicationIconImage)
                .resizable()
                .interpolation(.high)
                .frame(width: 96, height: 96)
                .accessibilityHidden(true)
            Text("Welcome to Kaeso")
                .font(.system(size: 28, weight: .semibold))
                .padding(.top, 14)
                .accessibilityAddTraits(.isHeader)
            Text("Connect to your install to open its console in this app.")
                .font(.system(size: 14))
                .foregroundStyle(.secondary)
                .padding(.top, 6)
        }
        .lineLimit(1)
        .padding(.top, 8)
        .frame(maxWidth: .infinity)
        .frame(height: SelectorLayout.welcomeHeight)
    }
}

// Before the first instance the field is the one thing to use, so it stands out as a field instead of a heading over the list.
private struct FieldPlate: View {
    @Environment(\.colorSchemeContrast) private var contrast

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: SelectorLayout.cornerRadius - SelectorLayout.listInset, style: .continuous)
        shape
            .fill(Color.primary.opacity(0.05))
            .overlay(shape.strokeBorder(Color.primary.opacity(SelectorLayout.ink(0.12, contrast: contrast)), lineWidth: 1))
            .padding(.horizontal, SelectorLayout.listInset)
    }
}

private struct RowIcon: View {
    let row: SelectorModel.Row

    var body: some View {
        Group {
            switch row {
            case .instance(let instance):
                Text(verbatim: monogram(instance.name))
                    .font(.system(size: 15, weight: .semibold))
                    .foregroundStyle(.primary)
                    .frame(width: SelectorLayout.rowIcon, height: SelectorLayout.rowIcon)
                    .background(Tile())
            case .add:
                Image(systemName: "plus")
                    .font(.system(size: 14, weight: .semibold))
                    .foregroundStyle(.secondary)
                    .frame(width: SelectorLayout.rowIcon, height: SelectorLayout.rowIcon)
                    .background(Tile())
            case .demo:
                Image(nsImage: NSApp.applicationIconImage)
                    .resizable()
                    .interpolation(.high)
                    .frame(width: SelectorLayout.rowIcon + 2, height: SelectorLayout.rowIcon + 2)
                    .frame(width: SelectorLayout.rowIcon, height: SelectorLayout.rowIcon)
            }
        }
        .accessibilityHidden(true)
    }

    private func monogram(_ name: String) -> String {
        name.first { $0.isLetter || $0.isNumber }.map { String($0).uppercased() } ?? "•"
    }
}

private struct Tile: View {
    @Environment(\.colorSchemeContrast) private var contrast

    var body: some View {
        RoundedRectangle(cornerRadius: 10, style: .continuous)
            .fill(Color.primary.opacity(0.07))
            .overlay(RoundedRectangle(cornerRadius: 10, style: .continuous).strokeBorder(Color.primary.opacity(SelectorLayout.ink(0.06, contrast: contrast)), lineWidth: 1))
    }
}

private struct ProblemBar: View {
    let title: String
    let detail: String?
    let symbol: String
    let addAnyway: () -> Void

    var body: some View {
        HStack(spacing: 12) {
            HStack(alignment: .firstTextBaseline, spacing: SelectorLayout.iconGap) {
                Image(systemName: symbol)
                    .font(.system(size: 13, weight: .medium))
                    .foregroundStyle(.secondary)
                    .frame(width: SelectorLayout.iconColumn)
                    .accessibilityHidden(true)
                VStack(alignment: .leading, spacing: 3) {
                    Text(title)
                        .font(.system(size: 13, weight: .medium))
                        .fixedSize(horizontal: false, vertical: true)
                    if let detail {
                        Text(detail)
                            .font(.system(size: 12))
                            .foregroundStyle(.secondary)
                            .lineLimit(2)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                }
                .accessibilityElement(children: .combine)
            }
            Spacer(minLength: 12)
            Button(action: addAnyway) {
                HStack(spacing: 6) {
                    Text("Add Anyway")
                    Text(verbatim: "⌘↩")
                        .foregroundStyle(.secondary)
                        .accessibilityHidden(true)
                }
            }
            .controlSize(.small)
            .keyboardShortcut(.return, modifiers: .command)
        }
        .padding(.leading, SelectorLayout.iconLeading)
        .padding(.trailing, 16)
        .padding(.vertical, 12)
    }
}

private struct FooterLink: View {
    let title: String
    var external = false
    let action: () -> Void
    @State private var hovering = false

    var body: some View {
        Button(action: action) {
            HStack(spacing: 3) {
                Text(title)
                if external {
                    Image(systemName: "arrow.up.right")
                        .font(.system(size: 9, weight: .semibold))
                        .accessibilityHidden(true)
                }
            }
            .font(.system(size: 12))
            .foregroundStyle(hovering ? .primary : .secondary)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .onHover { hovering = $0 }
    }
}

private struct KeyHint: View {
    let key: String
    let label: String

    var body: some View {
        HStack(spacing: 6) {
            Text(label)
                .font(.system(size: 12))
                .foregroundStyle(.secondary)
            Text(verbatim: key)
                .font(.system(size: 11, weight: .medium))
                .foregroundStyle(.secondary)
                .padding(.horizontal, 5)
                .frame(minWidth: 22, minHeight: 20)
                .background(RoundedRectangle(cornerRadius: 6, style: .continuous).fill(Color.primary.opacity(0.07)))
        }
        .accessibilityHidden(true)
    }
}

private struct Hairline: View {
    @Environment(\.colorSchemeContrast) private var contrast

    var body: some View {
        Rectangle()
            .fill(Color.primary.opacity(SelectorLayout.ink(0.08, contrast: contrast)))
            .frame(height: 1)
    }
}

private struct RenameField: View {
    let instance: Instance
    let save: (String) -> Void
    @State private var name: String

    init(instance: Instance, save: @escaping (String) -> Void) {
        self.instance = instance
        self.save = save
        _name = State(initialValue: instance.name)
    }

    var body: some View {
        TextField(String(localized: "Name"), text: $name)
        Button(String(localized: "Rename")) { save(name) }
            .keyboardShortcut(.defaultAction)
    }
}
