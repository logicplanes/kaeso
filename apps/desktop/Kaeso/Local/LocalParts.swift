import SwiftUI

enum LocalLayout {
    static let column: CGFloat = 400
    static let picture: CGFloat = 64
    // Below it the page leaves its picture out, so the steps and the button stay in the smallest window.
    static let roomForPicture: CGFloat = 520
    static let margin: CGFloat = 20
    static let foot: CGFloat = 44
    static let step: CGFloat = 32
    static let control: CGFloat = 44
}

// One column in the page's card. Its first line stands at the same height whatever follows it, so a page that turns into the
// next one doesn't move its title; what is too tall for the window scrolls.
struct LocalColumn<Content: View, Foot: View>: View {
    @ViewBuilder var content: Content
    // A quiet way elsewhere at the page's bottom. Its room stays on pages without one, or the first line would move.
    @ViewBuilder var foot: Foot

    var body: some View {
        ViewThatFits(in: .vertical) {
            Lifted { content.frame(maxWidth: LocalLayout.column) }
            ScrollView {
                content
                    .frame(maxWidth: LocalLayout.column)
                    .padding(.vertical, LocalLayout.margin)
                    .frame(maxWidth: .infinity)
            }
        }
        .padding(.horizontal, 24)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .safeAreaInset(edge: .bottom, spacing: 0) {
            ZStack { foot }
                .frame(maxWidth: .infinity)
                .frame(height: LocalLayout.foot, alignment: .top)
        }
    }
}

extension LocalColumn where Foot == EmptyView {
    init(@ViewBuilder content: () -> Content) {
        self.init(content: content, foot: { EmptyView() })
    }
}

private struct Lifted: Layout {
    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let size = content(subviews, proposal.width).height + 2 * LocalLayout.margin
        return CGSize(width: proposal.width ?? LocalLayout.column, height: max(proposal.height ?? 0, size))
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        let size = content(subviews, bounds.width)
        let top = max(LocalLayout.margin, min(bounds.height * 0.16, bounds.height - size.height - LocalLayout.margin)).rounded()
        for view in subviews {
            view.place(at: CGPoint(x: bounds.midX, y: bounds.minY + top), anchor: .top, proposal: ProposedViewSize(width: size.width, height: size.height))
        }
    }

    private func content(_ subviews: Subviews, _ width: CGFloat?) -> CGSize {
        let sizes = subviews.map { $0.sizeThatFits(ProposedViewSize(width: width.map { min($0, LocalLayout.column) }, height: nil)) }
        return CGSize(width: sizes.map(\.width).max() ?? 0, height: sizes.map(\.height).max() ?? 0)
    }
}

struct LocalHead: View {
    enum Picture: Equatable { case app, icon(ImageResource), working }

    let picture: Picture
    let title: String
    let text: String
    @Environment(\.showsPicture) private var showsPicture

    var body: some View {
        VStack(spacing: 0) {
            if showsPicture {
                drawing
                    .frame(width: LocalLayout.picture, height: LocalLayout.picture)
                    .padding(.bottom, 18)
                    .accessibilityHidden(true)
            }
            Text(title)
                .font(.system(size: 26, weight: .semibold))
                .foregroundStyle(Color.ink)
                .multilineTextAlignment(.center)
                .fixedSize(horizontal: false, vertical: true)
                .accessibilityAddTraits(.isHeader)
            Text(text)
                .font(.system(size: 14))
                .lineSpacing(2)
                .foregroundStyle(.secondary)
                .multilineTextAlignment(.center)
                .fixedSize(horizontal: false, vertical: true)
                .padding(.top, 8)
        }
        .frame(maxWidth: .infinity)
    }

    @ViewBuilder
    private var drawing: some View {
        switch picture {
        case .app:
            // The icon's own margin makes its drawing smaller than its frame.
            Image(nsImage: NSApp.applicationIconImage)
                .resizable()
                .interpolation(.high)
                .frame(width: LocalLayout.picture + 14, height: LocalLayout.picture + 14)
        case .icon(let icon):
            Image(icon)
                .foregroundStyle(.secondary)
                .frame(width: 56, height: 56)
                .background(Plate(radius: 16))
        case .working:
            Spinner(size: 24)
                .frame(width: 56, height: 56)
                .background(Plate(radius: 16))
        }
    }
}

extension Color {
    // The console's ink: the text colour in full, where the label's lets a little of the page through.
    static let ink = Color(nsColor: .textColor)
}

extension EnvironmentValues {
    @Entry var showsPicture = true
}

struct Plate: View {
    let radius: CGFloat

    var body: some View {
        RoundedRectangle(cornerRadius: radius, style: .continuous).fill(Color.primary.opacity(0.06))
    }
}

// The one button a page is about, as wide as its column, as the console's sign-in page has it.
struct WideButtonStyle: ButtonStyle {
    @Environment(\.isEnabled) private var enabled

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(.system(size: 15, weight: .medium))
            .foregroundStyle(enabled ? Color(nsColor: .textBackgroundColor) : Color.secondary)
            .lineLimit(1)
            .padding(.horizontal, 20)
            .frame(maxWidth: .infinity)
            .frame(height: LocalLayout.control)
            .background(Capsule(style: .circular).fill(enabled ? Color.ink : Color.primary.opacity(0.08)))
            .opacity(configuration.isPressed ? 0.75 : 1)
            .contentShape(Capsule())
            .contentShape(.focusEffect, Capsule())
    }
}

struct QuietButtonStyle: ButtonStyle {
    @State private var hovering = false

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(.system(size: 13))
            .foregroundStyle(hovering ? .primary : .secondary)
            .opacity(configuration.isPressed ? 0.6 : 1)
            .padding(.horizontal, 6)
            .frame(minHeight: 24)
            .contentShape(Rectangle())
            .contentShape(.focusEffect, RoundedRectangle(cornerRadius: 6, style: .continuous))
            .onHover { hovering = $0 }
    }
}

struct LocalField: View {
    let label: String
    @Binding var text: String
    var prompt = ""
    var isWrong = false
    var submit: () -> Void = {}
    @FocusState private var focused: Bool
    @Environment(\.colorSchemeContrast) private var contrast

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(label)
                .font(.system(size: 12, weight: .medium))
                .accessibilityHidden(true)
            TextField("", text: $text, prompt: Text(prompt))
                .textFieldStyle(.plain)
                .font(.system(size: 14))
                .autocorrectionDisabled()
                .focused($focused)
                .onSubmit(submit)
                .accessibilityLabel(label)
                .padding(.horizontal, 12)
                .frame(height: 36)
                .background(shape.fill(Color.primary.opacity(0.04)))
                .overlay(shape.strokeBorder(edge, lineWidth: focused ? 1.5 : 1))
        }
    }

    private var shape: RoundedRectangle { RoundedRectangle(cornerRadius: 10, style: .continuous) }

    private var edge: Color {
        if isWrong { return Color(nsColor: .systemRed) }
        return Color.primary.opacity(focused ? 0.7 : SelectorLayout.ink(0.14, contrast: contrast))
    }
}

struct StepList: View {
    let work: LocalWork
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        VStack(spacing: 0) {
            ForEach(work.lines, id: \.step) { line in
                StepRow(line: line, work: work)
            }
        }
        .animation(reduceMotion ? nil : .snappy(duration: 0.2), value: work.lines)
        .animation(reduceMotion ? nil : .snappy(duration: 0.2), value: work.bar == nil)
        .accessibilityElement(children: .contain)
        .accessibilityLabel(String(localized: "Steps"))
    }
}

private struct StepRow: View {
    let line: LocalWork.Line
    let work: LocalWork
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    private var bar: Double? { line.state == .running ? work.bar : nil }
    private var detail: String? { line.state == .running ? work.detail : nil }

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 10) {
                mark.frame(width: 18, height: 18)
                Text(line.step.title)
                    .font(.system(size: 14, weight: line.state == .running ? .medium : .regular))
                    .foregroundStyle(line.state == .waiting ? .secondary : .primary)
                    .lineLimit(1)
                Spacer(minLength: 12)
                if let detail, bar == nil { Text(detail).modifier(Small()) }
            }
            .frame(height: LocalLayout.step)
            if let bar {
                VStack(spacing: 6) {
                    ProgressTrack(value: bar)
                    HStack(spacing: 12) {
                        Text(detail ?? "")
                        Spacer(minLength: 0)
                        // Nothing tells the page when nothing arrives anymore, so it looks by itself.
                        TimelineView(.periodic(from: .now, by: 2)) { _ in time }
                    }
                    .modifier(Small())
                }
                .padding(.leading, 28)
                .padding(.top, 2)
                .padding(.bottom, 10)
            }
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(line.step.title)
        .accessibilityValue([line.state.word, detail, remaining].compactMap { $0 }.joined(separator: ", "))
    }

    private var remaining: String? { bar == nil || work.cancelling ? nil : work.remaining.said(at: .now)?.text }

    private var time: some View {
        ZStack {
            if let remaining { Text(verbatim: remaining).transition(.opacity) }
        }
        .animation(reduceMotion ? nil : .easeOut(duration: 0.2), value: remaining == nil)
    }

    @ViewBuilder
    private var mark: some View {
        switch line.state {
        case .waiting:
            Circle().strokeBorder(Color.primary.opacity(0.22), lineWidth: 1.5).frame(width: 12, height: 12)
        case .running:
            Spinner()
        case .done:
            Image(.check16)
        }
    }
}

private struct Small: ViewModifier {
    func body(content: Content) -> some View {
        content
            .font(.system(size: 13).monospacedDigit())
            .foregroundStyle(.secondary)
            .lineLimit(1)
    }
}

struct ProgressTrack: View {
    let value: Double
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        GeometryReader { proxy in
            Capsule().fill(Color.primary.opacity(0.1))
            Capsule().fill(Color.ink)
                .frame(width: max(4, proxy.size.width * value))
                .animation(reduceMotion ? nil : .linear(duration: 0.25), value: value)
        }
        .frame(height: 4)
        .accessibilityHidden(true)
    }
}
