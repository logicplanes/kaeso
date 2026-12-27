import SwiftUI

// What the window shows in place of a console: a Kaeso being set up on this Mac, or one that is here and doesn't run.
struct LocalPage: View {
    enum Subject: Equatable {
        case setUp
        case install(UUID)
    }

    let subject: Subject
    let locals: LocalInstances
    @ObservedObject var store: InstanceStore
    let switchInstance: () -> Void

    var body: some View {
        GeometryReader { proxy in
            page.environment(\.showsPicture, proxy.size.height >= LocalLayout.roomForPicture)
        }
        // An ideal size of zero keeps the hosting view from asking the window to grow to the page's natural height.
        .frame(minWidth: 0, idealWidth: 0, maxWidth: .infinity, minHeight: 0, idealHeight: 0, maxHeight: .infinity)
    }

    @ViewBuilder
    private var page: some View {
        switch subject {
        case .setUp:
            SetupPage(model: locals.setup, host: locals.host)
        case .install(let id):
            if let instance = store[id], let name = instance.install {
                InstallPage(title: instance.name, name: name, address: instance.host, host: locals.host, act: .init(
                    switchInstance: switchInstance,
                    showLogs: { locals.showLogs(instance) },
                    copy: locals.copy,
                    showConsole: {
                        locals.host.forgetTrouble(of: name)
                        locals.show(locals.place(for: id, starting: false))
                    },
                    openURL: locals.openURL
                ))
            }
        }
    }
}
