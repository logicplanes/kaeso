import AppKit
import SwiftUI

enum SelectorLayout {
    static let width: CGFloat = 560
    static let fieldHeight: CGFloat = 58
    static let rowHeight: CGFloat = 40
    static let visibleRows = 7
    static let footerHeight: CGFloat = 40
}

struct SelectorHeightKey: PreferenceKey {
    static let defaultValue: CGFloat = 0
    static func reduce(value: inout CGFloat, nextValue: () -> CGFloat) { value = nextValue() }
}

struct SelectorView: View {
    @ObservedObject var model: SelectorModel
    @ObservedObject var store: InstanceStore
    @FocusState private var fieldFocused: Bool

    var body: some View {
        let rows = model.rows
        VStack(spacing: 0) {
            field
            if !rows.isEmpty {
                Hairline()
                list(rows)
            }
            if let text = model.problemText {
                ProblemBar(text: text, addAnyway: model.addAnyway)
            }
            Hairline()
            footer
        }
        .frame(width: SelectorLayout.width)
        .fixedSize(horizontal: false, vertical: true)
        .background(GeometryReader { proxy in Color.clear.preference(key: SelectorHeightKey.self, value: proxy.size.height) })
        .animation(.snappy(duration: 0.18), value: rows)
        .animation(.snappy(duration: 0.18), value: model.problem)
        .onAppear { fieldFocused = true }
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
            Text("The app signs you out of this instance and forgets its address. The install itself doesn't change.")
        }
    }

    private var field: some View {
        HStack(spacing: 12) {
            Image(systemName: "magnifyingglass")
                .font(.system(size: 17, weight: .medium))
                .foregroundStyle(.secondary)
                .accessibilityHidden(true)
            TextField(
                "",
                text: $model.query,
                prompt: Text(store.instances.isEmpty ? String(localized: "Enter the address of your Kaeso install") : String(localized: "Search instances or enter an address"))
            )
            .textFieldStyle(.plain)
            .font(.system(size: 19))
            .focused($fieldFocused)
            .autocorrectionDisabled()
            .textContentType(.URL)
            .accessibilityLabel(String(localized: "Search instances or enter an address"))
            .onSubmit(model.activateSelection)
            .onKeyPress(.upArrow) { model.move(-1); return .handled }
            .onKeyPress(.downArrow) { model.move(1); return .handled }
            if model.checking != nil {
                ProgressView()
                    .controlSize(.small)
                    .transition(.opacity)
            }
        }
        .padding(.horizontal, 20)
        .frame(height: SelectorLayout.fieldHeight)
    }

    private func list(_ rows: [SelectorModel.Row]) -> some View {
        ScrollViewReader { proxy in
            ScrollView {
                VStack(spacing: 2) {
                    ForEach(Array(rows.enumerated()), id: \.element.id) { index, row in
                        SelectorRow(row: row, index: index, model: model)
                            .id(row.id)
                    }
                }
                .padding(8)
            }
            .scrollIndicators(.automatic)
            .scrollBounceBehavior(.basedOnSize)
            .frame(height: CGFloat(min(rows.count, SelectorLayout.visibleRows)) * (SelectorLayout.rowHeight + 2) + 14)
            .onChange(of: model.selection) { _, id in
                guard let id else { return }
                withAnimation(.snappy(duration: 0.15)) { proxy.scrollTo(id) }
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
            KeyHint(key: "↩", label: hintLabel)
        }
        .padding(.horizontal, 16)
        .frame(height: SelectorLayout.footerHeight)
    }

    private var hintLabel: String {
        switch model.rows.first(where: { $0.id == model.selection }) {
        case .add: model.problem == nil ? String(localized: "Add") : String(localized: "Try again")
        case .demo: String(localized: "Open the demo")
        default: String(localized: "Open")
        }
    }
}

private struct SelectorRow: View {
    let row: SelectorModel.Row
    let index: Int
    @ObservedObject var model: SelectorModel
    @State private var hovering = false

    private var selected: Bool { model.selection == row.id }

    var body: some View {
        Button { model.activate(row) } label: {
            HStack(spacing: 8) {
                content
                Spacer(minLength: 12)
                trailing
            }
            .padding(.horizontal, 12)
            .frame(height: SelectorLayout.rowHeight)
            .contentShape(Rectangle())
            .background(
                RoundedRectangle(cornerRadius: 10, style: .continuous)
                    .fill(Color.primary.opacity(selected ? 0.09 : hovering ? 0.045 : 0))
            )
        }
        .buttonStyle(.plain)
        .onHover { inside in
            hovering = inside
            if inside { model.selection = row.id }
        }
        .contextMenu { menu }
        .accessibilityAddTraits(selected ? .isSelected : [])
    }

    @ViewBuilder
    private var content: some View {
        switch row {
        case .instance(let instance):
            Text(instance.name)
                .font(.system(size: 14, weight: .medium))
                .lineLimit(1)
                .layoutPriority(1)
            if let detail = instance.detail {
                Text(detail)
                    .font(.system(size: 14))
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
                    .truncationMode(.middle)
            }
        case .add(let url):
            Text("Add \(InstanceAddress.label(for: url))")
                .font(.system(size: 14, weight: .medium))
                .lineLimit(1)
                .truncationMode(.middle)
            if model.checking == url {
                Text("Checking…")
                    .font(.system(size: 14))
                    .foregroundStyle(.secondary)
            }
        case .demo:
            Text("Try the demo")
                .font(.system(size: 14, weight: .medium))
            Text(InstanceAddress.label(for: SelectorModel.demo))
                .font(.system(size: 14))
                .foregroundStyle(.secondary)
        }
    }

    @ViewBuilder
    private var trailing: some View {
        if case .instance(let instance) = row {
            if instance.id == model.returnTo {
                Text("Current")
                    .font(.system(size: 12))
                    .foregroundStyle(.secondary)
            }
            if index < 9, case .instance = row, model.query.isEmpty {
                Text(verbatim: "⌘\(index + 1)")
                    .font(.system(size: 12).monospacedDigit())
                    .foregroundStyle(.tertiary)
            }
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

private struct ProblemBar: View {
    let text: String
    let addAnyway: () -> Void

    var body: some View {
        HStack(spacing: 10) {
            Text(text)
                .font(.system(size: 12))
                .foregroundStyle(.secondary)
                .lineLimit(2)
                .fixedSize(horizontal: false, vertical: true)
            Spacer(minLength: 8)
            Button(String(localized: "Add Anyway"), action: addAnyway)
                .controlSize(.small)
                .keyboardShortcut(.return, modifiers: .command)
        }
        .padding(.horizontal, 20)
        .padding(.vertical, 10)
        .transition(.opacity)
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
                .frame(minWidth: 20, minHeight: 18)
                .background(RoundedRectangle(cornerRadius: 5, style: .continuous).fill(Color.primary.opacity(0.07)))
        }
        .accessibilityHidden(true)
    }
}

private struct Hairline: View {
    var body: some View {
        Rectangle()
            .fill(Color.primary.opacity(0.08))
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
