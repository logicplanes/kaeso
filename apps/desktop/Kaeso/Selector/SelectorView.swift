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

    // The search icon and the problem's icon sit on the rows' icon column, so every line of text starts at the same edge.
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
    @ObservedObject var host: LocalHost
    var onHeightChange: @MainActor (CGFloat) -> Void = { _ in }
    var onEscape: @MainActor () -> Void = {}
    @FocusState private var focus: Focus?
    @Environment(\.colorSchemeContrast) private var contrast
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    private enum Focus { case field, choice }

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
        .onAppear { focus = model.asksHowToBegin ? .choice : .field }
        .onChange(of: model.asksHowToBegin) { _, asks in focus = asks ? .choice : .field }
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
            if model.asksHowToBegin {
                Welcome(title: String(localized: "Welcome to Kaeso"), text: String(localized: "One gateway for all your AI models, on a machine of your own."))
            } else {
                if first {
                    Welcome(title: String(localized: "Connect to a Kaeso"), text: String(localized: "Enter its address to open its console in this app."))
                        .overlay(alignment: .topLeading) { BackButton { _ = model.cancel() } }
                }
                field
                    .background { if first { FieldPlate() } }
                Hairline()
                    .opacity(first ? 0 : 1)
            }
            if model.asksHowToBegin {
                list(rows)
                    .focusable()
                    .focusEffectDisabled()
                    .focused($focus, equals: .choice)
                    .modifier(RowKeys(model: model, escape: onEscape))
                    .onKeyPress(.return) { model.activateSelection(); return .handled }
            } else if rows.isEmpty {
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
                ProblemBar(title: title, detail: model.problemDetail, icon: model.problemIcon, addAnyway: model.addAnyway)
            }
        }
    }

    private var field: some View {
        HStack(spacing: SelectorLayout.iconGap) {
            Image(icon)
                .foregroundStyle(.secondary)
                .frame(width: SelectorLayout.iconColumn)
                .accessibilityHidden(true)
            TextField("", text: $model.query, prompt: Text(prompt))
                .textFieldStyle(.plain)
                .font(.system(size: 20))
                .focused($focus, equals: .field)
                .autocorrectionDisabled()
                .textContentType(.URL)
                .accessibilityLabel(String(localized: "Search instances or enter an address"))
                .onSubmit(model.activateSelection)
                .modifier(RowKeys(model: model, escape: onEscape))
        }
        .padding(.leading, SelectorLayout.iconLeading)
        .padding(.trailing, 20)
        .frame(height: SelectorLayout.fieldHeight)
    }

    private var icon: ImageResource { store.instances.isEmpty ? .language20 : .search20 }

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
                        SelectorRow(row: row, index: index, model: model, host: host)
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
            if !store.instances.isEmpty {
                FooterLink(title: String(localized: "New Kaeso on this Mac…"), action: model.setUpHere)
            }
            if model.showsDemoLink {
                FooterLink(title: String(localized: "Try the demo"), action: model.openDemo)
            }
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

private struct RowKeys: ViewModifier {
    let model: SelectorModel
    let escape: @MainActor () -> Void

    func body(content: Content) -> some View {
        content
            .onKeyPress(.upArrow) { model.move(-1); return .handled }
            .onKeyPress(.downArrow) { model.move(1); return .handled }
            .onKeyPress(.escape) { escape(); return .handled }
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
    @ObservedObject var host: LocalHost
    @Environment(\.colorSchemeContrast) private var contrast

    private var selected: Bool { model.selection == row.id }

    var body: some View {
        Button { model.activate(row) } label: {
            HStack(spacing: SelectorLayout.rowGap) {
                RowIcon(row: row, busy: status?.mark == .busy)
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

    // How an install on this Mac is; an instance that is only an address has nothing to tell.
    private var status: LocalStatus? {
        if case .instance(let instance) = row { instance.install.map(model.locals.status) } else { nil }
    }

    private func settingUpDetail(_ name: InstallName) -> String {
        guard let work = host.works[name], let step = work.step else { return String(localized: "Setting up…") }
        return [step.title, work.detail].compactMap { $0 }.joined(separator: " · ")
    }

    private var accessibilityLabel: String {
        switch row {
        case .instance(let instance): [instance.name, status.map { String(localized: "On this Mac") + ", " + $0.text } ?? instance.detail].compactMap { $0 }.joined(separator: ", ")
        case .settingUp(let name): [String(localized: "Setting up “\(name.title)”"), settingUpDetail(name)].joined(separator: ", ")
        case .runHere: String(localized: "Run Kaeso on this Mac")
        case .connect: String(localized: "Connect to a Kaeso")
        case .add(let url): String(localized: "Add \(InstanceAddress.label(for: url))")
        case .demo: String(localized: "Try the demo")
        }
    }

    @ViewBuilder
    private var content: some View {
        switch row {
        case .instance(let instance):
            if let status {
                RowText(title: Text(instance.name), detail: String(localized: "On this Mac"), status: status)
            } else {
                RowText(title: Text(instance.name), detail: instance.detail)
            }
        case .settingUp(let name):
            RowText(title: Text("Setting up “\(name.title)”"), detail: settingUpDetail(name))
        case .runHere:
            RowText(title: Text("Run Kaeso on this Mac"), detail: String(localized: "A new one of your own, set up here in a few minutes"))
        case .connect:
            RowText(title: Text("Connect to a Kaeso"), detail: String(localized: "One that already runs, on a server or for your team"))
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
                if selected, instance.install != nil {
                    LocalMenuButton { menu }
                }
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
        if case .instance(let instance) = row, instance.install != nil {
            Button(String(localized: "Open")) { model.open(instance.id) }
            Button(String(localized: "Open in Browser")) { NSWorkspace.shared.open(instance.url) }
                .disabled(status?.mark != .running)
            Divider()
            ForEach(model.locals.commands(for: instance), id: \.self) { group in
                ForEach(group, id: \.self) { command in
                    if let isOn = model.locals.isOn(command, for: instance) {
                        Toggle(isOn: Binding(get: { isOn }, set: { _ in model.locals.perform(command, on: instance) })) {
                            Text(command.title)
                            if let remark = command.remark { Text(remark) }
                        }
                        .disabled(!command.canBeChosen)
                    } else {
                        Button(command.title, role: command == .delete ? .destructive : nil) { model.locals.perform(command, on: instance) }
                    }
                }
                if !group.contains(.delete) { Divider() }
            }
            Button(String(localized: "Rename…")) { model.renaming = instance }
        } else if case .instance(let instance) = row {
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
    var status: LocalStatus?

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            title
                .font(.system(size: 14, weight: .semibold))
                .lineLimit(1)
                .truncationMode(.middle)
            if let detail {
                HStack(spacing: 6) {
                    Text(detail)
                    if let status {
                        StatusMark(mark: status.mark)
                        Text(status.text)
                    }
                }
                .font(.system(size: 12))
                .foregroundStyle(.secondary)
                .lineLimit(1)
                .truncationMode(.middle)
            }
        }
    }
}

// Full, open or half: the shape tells the state without its colour, and the word beside it says it.
private struct StatusMark: View {
    let mark: LocalStatus.Mark

    var body: some View {
        ZStack {
            switch mark {
            case .running: Circle().fill(Color(nsColor: .systemGreen))
            case .stopped: Circle().strokeBorder(Color.secondary, lineWidth: 1.5)
            case .busy:
                Circle().strokeBorder(Color.secondary, lineWidth: 1.5)
                Circle().fill(Color.secondary).mask(alignment: .leading) { Rectangle().frame(width: 3.5) }
            }
        }
        .frame(width: 7, height: 7)
        .padding(.leading, 2)
        .accessibilityHidden(true)
    }
}

private struct LocalMenuButton<Items: View>: View {
    @ViewBuilder var items: Items
    @State private var hovering = false

    var body: some View {
        Menu { items } label: {
            Image(.more18)
        }
        .menuStyle(.button)
        .buttonStyle(.plain)
        .menuIndicator(.hidden)
        .foregroundStyle(hovering ? .primary : .secondary)
        .frame(width: 26, height: 26)
        .background(RoundedRectangle(cornerRadius: 8, style: .continuous).fill(Color.primary.opacity(hovering ? 0.08 : 0)))
        .onHover { hovering = $0 }
        .accessibilityLabel(String(localized: "Actions"))
    }
}

private struct BackButton: View {
    let action: () -> Void
    @State private var hovering = false

    var body: some View {
        Button(action: action) {
            Image(.chevronLeft18)
                .foregroundStyle(hovering ? .primary : .secondary)
                .frame(width: 32, height: 32)
                .background(Circle().fill(Color.primary.opacity(hovering ? 0.08 : 0)))
                .contentShape(Circle())
        }
        .buttonStyle(.plain)
        .onHover { hovering = $0 }
        .padding(12)
        .help(String(localized: "Back"))
        .accessibilityLabel(String(localized: "Back"))
    }
}

// What a person sees before the first instance: whose app this is and what the lines below are for.
private struct Welcome: View {
    let title: String
    let text: String

    var body: some View {
        VStack(spacing: 0) {
            Image(nsImage: NSApp.applicationIconImage)
                .resizable()
                .interpolation(.high)
                .frame(width: 96, height: 96)
                .accessibilityHidden(true)
            Text(title)
                .font(.system(size: 28, weight: .semibold))
                .padding(.top, 14)
                .accessibilityAddTraits(.isHeader)
            Text(text)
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
    var busy = false

    var body: some View {
        Group {
            switch row {
            case .settingUp:
                spinner
            case .instance where busy:
                spinner
            case .runHere:
                symbol(.instance18)
            case .connect:
                symbol(.language18)
            case .instance(let instance):
                Text(verbatim: monogram(instance.name))
                    .font(.system(size: 15, weight: .semibold))
                    .foregroundStyle(.primary)
                    .frame(width: SelectorLayout.rowIcon, height: SelectorLayout.rowIcon)
                    .background(Tile())
            case .add:
                symbol(.add18)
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

    private var spinner: some View {
        Spinner(size: 18)
            .frame(width: SelectorLayout.rowIcon, height: SelectorLayout.rowIcon)
            .background(Tile())
    }

    private func symbol(_ icon: ImageResource) -> some View {
        Image(icon)
            .foregroundStyle(.secondary)
            .frame(width: SelectorLayout.rowIcon, height: SelectorLayout.rowIcon)
            .background(Tile())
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
    let icon: ImageResource
    let addAnyway: () -> Void

    var body: some View {
        HStack(spacing: 12) {
            HStack(alignment: .firstTextBaseline, spacing: SelectorLayout.iconGap) {
                Image(icon)
                    .foregroundStyle(.secondary)
                    .alignmentGuide(.firstTextBaseline) { $0[VerticalAlignment.center] + NSFont.systemFont(ofSize: 13).capHeight / 2 }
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
    let action: () -> Void
    @State private var hovering = false

    var body: some View {
        Button(action: action) {
            Text(title)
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
