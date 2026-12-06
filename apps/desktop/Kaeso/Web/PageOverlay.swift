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
        .animation(NSWorkspace.shared.accessibilityDisplayShouldReduceMotion ? nil : .easeOut(duration: 0.2), value: problem)
    }

    private var problem: PageProblem? {
        switch status.phase {
        case .failed(let problem), .retrying(let problem): problem
        case .loading, .ready: nil
        }
    }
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
                .font(.system(size: 40, weight: .light))
                .symbolRenderingMode(.hierarchical)
                .foregroundStyle(.secondary)
                .frame(height: 48)
                .accessibilityHidden(true)
            Text(problem.title(host: host))
                .font(.system(size: 20, weight: .semibold))
                .multilineTextAlignment(.center)
                .padding(.top, 16)
                .accessibilityAddTraits(.isHeader)
            Text(problem.message)
                .font(.system(size: 13))
                .foregroundStyle(.secondary)
                .multilineTextAlignment(.center)
                .fixedSize(horizontal: false, vertical: true)
                .frame(maxWidth: 440)
                .padding(.top, 6)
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
            .padding(.top, 22)
            Text(problem.waitingNote ?? " ")
                .font(.system(size: 12))
                .foregroundStyle(.tertiary)
                .padding(.top, 14)
                .opacity(problem.waitingNote == nil ? 0 : 1)
                .accessibilityHidden(problem.waitingNote == nil)
        }
        .padding(40)
        .frame(maxWidth: 520)
        .accessibilityElement(children: .contain)
    }
}
