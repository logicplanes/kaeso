import SwiftUI

struct PageOverlay: View {
    @ObservedObject var status: PageStatus
    let host: String
    let retry: () -> Void
    let switchInstance: () -> Void

    var body: some View {
        ZStack {
            switch status.phase {
            case .loading, .ready:
                Color.clear
            case .failed(let problem):
                ProblemView(problem: problem, host: host, retrying: false, retry: retry, switchInstance: switchInstance)
                    .transition(.opacity)
            case .retrying(let problem):
                ProblemView(problem: problem, host: host, retrying: true, retry: retry, switchInstance: switchInstance)
                    .transition(.opacity)
            }
        }
        // An ideal size of zero keeps the hosting view from asking the window to grow to the problem's natural height.
        .frame(minWidth: 0, idealWidth: 0, maxWidth: .infinity, minHeight: 0, idealHeight: 0, maxHeight: .infinity)
        .allowsHitTesting(problem != nil)
        .animation(Self.fade == .zero ? nil : .easeOut(duration: 0.2), value: problem)
    }

    static var fade: Duration { NSWorkspace.shared.accessibilityDisplayShouldReduceMotion ? .zero : .milliseconds(200) }

    private var problem: PageProblem? { status.phase.problem }
}

private struct ProblemView: View {
    let problem: PageProblem
    let host: String
    let retrying: Bool
    let retry: () -> Void
    let switchInstance: () -> Void

    var body: some View {
        VStack(spacing: 0) {
            Image(systemName: problem.symbol)
                .font(.system(size: 28, weight: .regular))
                .symbolRenderingMode(.hierarchical)
                .foregroundStyle(.secondary)
                .frame(width: 72, height: 72)
                .background(RoundedRectangle(cornerRadius: 20, style: .continuous).fill(Color.primary.opacity(0.06)))
                .accessibilityHidden(true)
            Text(problem.title(host: host))
                .font(.system(size: 24, weight: .semibold))
                .multilineTextAlignment(.center)
                .padding(.top, 20)
                .accessibilityAddTraits(.isHeader)
            Text(problem.message)
                .font(.system(size: 14))
                .foregroundStyle(.secondary)
                .multilineTextAlignment(.center)
                .fixedSize(horizontal: false, vertical: true)
                .frame(maxWidth: 440)
                .padding(.top, 8)
            HStack(spacing: 10) {
                Button(String(localized: "Switch Instance…"), action: switchInstance)
                Button(action: retry) {
                    Text(String(localized: "Try Again"))
                        .opacity(retrying ? 0 : 1)
                        .overlay {
                            if retrying { ProgressView().controlSize(.small) }
                        }
                }
                .keyboardShortcut(.defaultAction)
                .disabled(retrying)
            }
            .controlSize(.large)
            .padding(.top, 28)
            Text(problem.waitingNote ?? " ")
                .font(.system(size: 12))
                .foregroundStyle(.secondary)
                .padding(.top, 16)
                .opacity(problem.waitingNote == nil ? 0 : 1)
                .accessibilityHidden(problem.waitingNote == nil)
        }
        .padding(40)
        .frame(maxWidth: 520)
        .accessibilityElement(children: .contain)
    }
}
