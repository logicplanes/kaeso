import SwiftUI

struct PageOverlay: View {
    @ObservedObject var status: PageStatus
    let host: String
    let retry: () -> Void
    let switchInstance: () -> Void

    var body: some View {
        ZStack {
            switch status.phase {
            case .loading:
                ProgressView()
                    .controlSize(.small)
                    .transition(.opacity)
            case .ready:
                Color.clear
            case .failed(let reason):
                VStack(spacing: 0) {
                    Text("Can't reach \(host)")
                        .font(.system(size: 17, weight: .semibold))
                        .multilineTextAlignment(.center)
                    Text(reason)
                        .font(.system(size: 13))
                        .foregroundStyle(.secondary)
                        .multilineTextAlignment(.center)
                        .frame(maxWidth: 360)
                        .padding(.top, 6)
                    HStack(spacing: 8) {
                        Button("Switch instance", action: switchInstance)
                        Button("Try again", action: retry)
                            .keyboardShortcut(.defaultAction)
                    }
                    .controlSize(.large)
                    .padding(.top, 20)
                }
                .padding(32)
                .transition(.opacity)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .allowsHitTesting(status.phase != .ready && status.phase != .loading)
        .animation(.easeOut(duration: 0.2), value: status.phase)
    }
}
