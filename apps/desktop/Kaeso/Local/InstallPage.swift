import SwiftUI

// Stands where the console of an install on this Mac would, while it isn't running.
struct InstallPage: View {
    let title: String
    let name: InstallName
    let address: String
    @ObservedObject var host: LocalHost
    let act: Actions
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    struct Actions {
        var switchInstance: () -> Void
        var showLogs: () -> Void
        var copy: (String) -> Void
        var showConsole: () -> Void
        var openURL: (URL) -> Void
    }

    // It is `opening` once it runs, for the moment until its console shows.
    enum Stage: Equatable {
        case working, failed, opening, stopped

        @MainActor
        init(of name: InstallName, in host: LocalHost) {
            self = if host.works[name] != nil { .working } else if host.troubles[name] != nil { .failed } else if host[name]?.state.answers == true { .opening } else { .stopped }
        }
    }

    var body: some View {
        LocalColumn {
            VStack(spacing: 0) { content }
                .id(stage)
                .transition(.opacity)
        }
        .animation(reduceMotion ? nil : .easeOut(duration: 0.18), value: stage)
    }

    private var stage: Stage { Stage(of: name, in: host) }

    @ViewBuilder
    private var content: some View {
        if let work = host.works[name] {
            if work.isLong {
                LongWork(title: title, work: work, version: host[name]?.update) { host.cancel(name) }
            } else {
                ShortWork(title: title, work: work) { host.cancel(name) }
            }
        } else if let trouble = host.troubles[name] {
            if trouble.failure.reason == .dockerMissing {
                DockerMissing(text: String(localized: "Docker isn’t on this Mac anymore.\nInstall one of these, and “\(title)” starts by itself."), open: act.openURL) {
                    if await host.dockerArrives() { host.start(name) }
                }
            } else {
                FailureBody(words: words(for: trouble), act: perform)
            }
        } else if stage == .opening {
            LocalHead(picture: .working, title: String(localized: "Opening “\(title)”"), text: String(localized: "“\(title)” is running on this Mac."))
        } else {
            Stopped(title: title, dockerIsOff: host.check?.docker.state == .stopped, engine: host.check?.engine, start: { host.start(name) }, switchInstance: act.switchInstance)
        }
    }

    private func words(for trouble: LocalTrouble) -> FailureWords {
        FailureWords(trouble.failure, at: .init(name: title, isNew: false, answers: host[name]?.state.answers ?? false, address: address, engine: host.check?.engine, freePort: nil, keepsServers: trouble.serversNotInEffect))
    }

    private func perform(_ action: LocalAction) {
        switch action {
        case .tryAgain, .takePort, .choosePort, .setUpOnServer: host.again(name)
        case .updateNow: host.update(name, stepsByHandDone: true)
        case .readSteps(let url): act.openURL(url)
        case .showLogs: act.showLogs()
        case .copyDetails: if let report = host.report(on: name) { act.copy(report) }
        case .giveUp, .notNow: act.showConsole()
        }
    }
}

private struct Stopped: View {
    let title: String
    let dockerIsOff: Bool
    let engine: DockerEngine?
    let start: () -> Void
    let switchInstance: () -> Void

    var body: some View {
        LocalHead(picture: .icon(.instance24), title: String(localized: "“\(title)” isn’t running"), text: text)
        Button(String(localized: "Start"), action: start)
            .buttonStyle(WideButtonStyle())
            .keyboardShortcut(.defaultAction)
            .padding(.top, 28)
        Button(String(localized: "Switch Instance…"), action: switchInstance)
            .buttonStyle(QuietButtonStyle())
            .padding(.top, 12)
    }

    private var text: String {
        dockerIsOff
            ? String(localized: "This Kaeso is on your Mac and stopped, and so is \(engine?.name ?? "Docker").\nStart brings up both.")
            : String(localized: "This Kaeso is on your Mac and stopped.\nIts data is kept.")
    }
}

// A start or a stop that needs nobody: one line that says what it waits for.
private struct ShortWork: View {
    let title: String
    let work: LocalWork
    let cancel: () -> Void

    var body: some View {
        LocalHead(picture: .working, title: heading, text: work.serversNotice ?? work.line)
            .accessibilityElement(children: .combine)
            .accessibilityAddTraits(.updatesFrequently)
        if [.start, .open, .restart].contains(work.kind) {
            Button(String(localized: "Cancel"), action: cancel)
                .buttonStyle(QuietButtonStyle())
                .disabled(work.cancelling)
                .padding(.top, 20)
        }
    }

    private var heading: String {
        switch work.kind {
        case .stop: String(localized: "Stopping “\(title)”")
        case .restart: String(localized: "Restarting “\(title)”")
        case .servers: String(localized: "Changing “\(title)”")
        case .remove: String(localized: "Deleting “\(title)”")
        case .open: String(localized: "Opening “\(title)”")
        case .setUp, .start, .update: String(localized: "Starting “\(title)”")
        }
    }
}

private struct LongWork: View {
    let title: String
    let work: LocalWork
    let version: String?
    let cancel: () -> Void

    var body: some View {
        LocalHead(picture: .app, title: heading, text: work.serversNotice ?? String(localized: "The console opens by itself when it is done."))
        StepList(work: work)
            .padding(.top, 24)
        Button(String(localized: "Cancel"), action: cancel)
            .buttonStyle(QuietButtonStyle())
            .disabled(work.cancelling)
            .padding(.top, 20)
    }

    private var heading: String {
        guard work.kind == .update else { return String(localized: "Starting “\(title)”") }
        return version.map { String(localized: "Updating “\(title)” to \($0)") } ?? String(localized: "Updating “\(title)”")
    }
}
