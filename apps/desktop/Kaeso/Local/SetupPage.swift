import SwiftUI

struct SetupPage: View {
    @ObservedObject var model: SetupModel
    @ObservedObject var host: LocalHost
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        LocalColumn {
            VStack(spacing: 0) {
                switch model.stage {
                case .looking: Start(model: model, check: nil)
                case .ready(let check): Start(model: model, check: check)
                case .needsDocker: DockerMissing(text: String(localized: "Docker runs Kaeso and its databases on your Mac.\nInstall one of these, and setting up goes on by itself."), open: model.openURL, cancel: model.leave, wait: model.waitForDocker)
                case .working(let work): Working(model: model, work: work)
                case .finished: Finished()
                case .failed(let failure): Failed(model: model, host: host, failure: failure)
                case .server: OnServer(model: model)
                }
            }
            .id(place)
            .transition(.opacity)
        } foot: {
            if offersServer {
                Button(String(localized: "Set up on a server instead")) { model.onServer = true }
                    .buttonStyle(QuietButtonStyle())
            }
        }
        .animation(reduceMotion ? nil : .easeOut(duration: 0.18), value: place)
        .onExitCommand { model.onServer ? model.onServer = false : model.cancel() }
    }

    private var offersServer: Bool {
        switch model.stage {
        case .looking, .ready, .needsDocker: true
        default: false
        }
    }

    // What the person sees change as a new page; the steps move on within theirs.
    private var place: Int {
        switch model.stage {
        case .looking, .ready: 0
        case .needsDocker: 1
        case .working: 2
        case .finished: 3
        case .failed: 4
        case .server: 5
        }
    }
}

private struct Start: View {
    @ObservedObject var model: SetupModel
    let check: DockerCheck?
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        LocalHead(picture: .app, title: String(localized: "Set up Kaeso on this Mac"), text: text)
        if model.showsOptions {
            Options(model: model)
                .padding(.top, 24)
        }
        Button(String(localized: "Set Up"), action: model.setUp)
            .buttonStyle(WideButtonStyle())
            .keyboardShortcut(.defaultAction)
            .disabled(check == nil || model.nameProblem != nil || model.portProblem != nil)
            .padding(.top, model.showsOptions ? 20 : 28)
        HStack(spacing: 14) {
            Button {
                withAnimation(reduceMotion ? nil : .snappy(duration: 0.2)) { model.showsOptions.toggle() }
            } label: {
                HStack(spacing: 4) {
                    Text("Options")
                    Image(model.showsOptions ? .chevronUp16 : .chevronDown16)
                        .accessibilityHidden(true)
                }
            }
            .accessibilityValue(model.showsOptions ? String(localized: "Shown") : String(localized: "Hidden"))
            Button(String(localized: "Cancel"), action: model.leave)
        }
        .buttonStyle(QuietButtonStyle())
        .padding(.top, 12)
    }

    private var text: String {
        if model.stopped { return String(localized: "Stopped. What was downloaded stays,\nand Set Up goes on from there.") }
        if check?.hasLittleMemory == true { return String(localized: "Docker has less than 4 GB of memory, so Kaeso may be slow.\nYou can give it more in Docker’s settings.") }
        if check?.docker.state == .stopped, let engine = check?.engine {
            return String(localized: "It runs in \(engine.name), and its data stays on this Mac.\nThe download takes a few minutes.")
        }
        return String(localized: "It runs in Docker, and its data stays on this Mac.\nThe download takes a few minutes.")
    }
}

private struct Options: View {
    @ObservedObject var model: SetupModel

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(alignment: .top, spacing: 12) {
                LocalField(label: String(localized: "Name"), text: $model.name, isWrong: model.nameProblem != nil, submit: model.setUp)
                LocalField(label: String(localized: "Port"), text: $model.port, isWrong: model.portProblem != nil, submit: model.setUp)
                    .frame(width: 104)
            }
            Text(model.nameProblem ?? model.portProblem ?? String(localized: "It will answer at http://localhost:\(model.port)."))
                .font(.system(size: 12))
                .foregroundStyle(.secondary)
                .fixedSize(horizontal: false, vertical: true)
            if model.offersServers {
                Toggle(isOn: $model.reachesServers) {
                    VStack(alignment: .leading, spacing: 2) {
                        Text("Reach Servers on This Mac")
                            .font(.system(size: 13))
                        Text(ServersQuestion.consequence)
                            .font(.system(size: 12))
                            .foregroundStyle(.secondary)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
                .toggleStyle(.switch)
                .padding(.top, 8)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

struct DockerMissing: View {
    let text: String
    let open: (URL) -> Void
    var cancel: (() -> Void)?
    let wait: () async -> Void

    private static let choices: [(name: String, address: String, url: URL)] = [
        ("Docker Desktop", "docker.com", URL(link: "https://www.docker.com/products/docker-desktop/")),
        ("OrbStack", "orbstack.dev", URL(link: "https://orbstack.dev")),
        ("Colima", "colima.run", URL(link: "https://colima.run")),
    ]

    var body: some View {
        LocalHead(
            picture: .app,
            title: String(localized: "Kaeso needs Docker"),
            text: text
        )
        VStack(spacing: 0) {
            ForEach(Self.choices, id: \.name) { choice in
                if choice.name != Self.choices[0].name { LocalHairline() }
                DockerChoice(name: choice.name, detail: choice.name == "Colima" ? String(localized: "\(choice.address), with Homebrew") : choice.address) { open(choice.url) }
            }
        }
        .padding(.top, 20)
        HStack(spacing: 8) {
            Spinner().frame(width: 16, height: 16)
            Text("Looking for Docker…")
                .font(.system(size: 13))
                .foregroundStyle(.secondary)
        }
        .accessibilityElement(children: .combine)
        .padding(.top, 18)
        .task { await wait() }
        if let cancel {
            Button(String(localized: "Cancel"), action: cancel)
                .buttonStyle(QuietButtonStyle())
                .padding(.top, 10)
        }
    }
}

private struct DockerChoice: View {
    let name: String
    let detail: String
    let open: () -> Void
    @State private var hovering = false
    @Environment(\.showsPicture) private var hasRoom

    var body: some View {
        Button(action: open) {
            HStack(spacing: 12) {
                VStack(alignment: .leading, spacing: 2) {
                    Text(verbatim: name).font(.system(size: 14, weight: .medium))
                    Text(detail).font(.system(size: 12)).foregroundStyle(.secondary)
                }
                Spacer(minLength: 12)
                Image(.externalLink14)
                    .foregroundStyle(hovering ? .primary : .secondary)
                    .accessibilityHidden(true)
            }
            .padding(.horizontal, 4)
            .frame(height: hasRoom ? 54 : 46)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .onHover { hovering = $0 }
        .accessibilityLabel(name)
        .accessibilityHint(String(localized: "Opens its website in your browser"))
    }
}

struct LocalHairline: View {
    @Environment(\.colorSchemeContrast) private var contrast

    var body: some View {
        Rectangle()
            .fill(Color.primary.opacity(SelectorLayout.ink(0.09, contrast: contrast)))
            .frame(height: 1)
    }
}

private struct Working: View {
    @ObservedObject var model: SetupModel
    let work: LocalWork

    var body: some View {
        LocalHead(picture: .app, title: String(localized: "Setting up Kaeso"), text: text)
        StepList(work: work)
            .padding(.top, 24)
        Button(String(localized: "Cancel"), action: model.cancel)
            .buttonStyle(QuietButtonStyle())
            .disabled(work.cancelling)
            .padding(.top, 20)
    }

    private var text: String {
        if work.isStartingDocker {
            return work.engine == .dockerDesktop
                ? String(localized: "Docker Desktop is starting.\nIf it asks you something, answer it in its own window.")
                : String(localized: "\(work.engine?.name ?? "Docker") is starting. That can take a minute.")
        }
        if work.serversStayApart { return String(localized: "Servers on this Mac stay out of reach for now.\nYou can allow them later in the Instance menu.") }
        return String(localized: "You can close this window. It goes on meanwhile.")
    }
}

private struct Finished: View {
    var body: some View {
        LocalHead(picture: .app, title: String(localized: "Kaeso is ready"), text: String(localized: "Next, you create your account."))
        Spinner(size: 18)
            .padding(.top, 28)
    }
}

private struct Failed: View {
    @ObservedObject var model: SetupModel
    @ObservedObject var host: LocalHost
    let failure: LocalFailure

    var body: some View {
        let address = "localhost:\(model.port)"
        let place = FailureWords.Place(name: model.name, isNew: true, keepsPort: model.keptPort != nil, hasLogs: model.current.flatMap { host[$0] } != nil, address: address, engine: host.check?.engine, freePort: host.check.flatMap { InstallPort($0.port) })
        FailureBody(words: FailureWords(failure, at: place), act: model.act)
    }
}

struct FailureBody: View {
    let words: FailureWords
    let act: (LocalAction) -> Void
    @State private var copied = false

    var body: some View {
        LocalHead(picture: .icon(words.icon), title: words.title, text: words.text)
        if let quote = words.quote {
            Text(verbatim: quote)
                .font(.system(size: 12.5))
                .lineSpacing(3)
                .textSelection(.enabled)
                .fixedSize(horizontal: false, vertical: true)
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.horizontal, 14)
                .padding(.vertical, 12)
                .background(Plate(radius: 12))
                .padding(.top, 16)
        }
        Button { act(words.action) } label: {
            HStack(spacing: 6) {
                Text(words.action.title)
                if case .readSteps = words.action { Image(.externalLink14).accessibilityHidden(true) }
            }
        }
        .buttonStyle(WideButtonStyle())
        .keyboardShortcut(.defaultAction)
        .padding(.top, 28)
        HStack(spacing: 14) {
            ForEach(words.others, id: \.title) { other in
                Button(other == .copyDetails && copied ? String(localized: "Copied") : other.title) {
                    act(other)
                    if other == .copyDetails { copied = true }
                }
                .buttonStyle(QuietButtonStyle())
            }
        }
        .padding(.top, 12)
    }
}

private struct OnServer: View {
    @ObservedObject var model: SetupModel
    @State private var copied = false

    var body: some View {
        LocalHead(
            picture: .app,
            title: String(localized: "Set up Kaeso on a server"),
            text: String(localized: "Point a domain at your server and run this command there.\nIt ends with a link to create your account.")
        )
        LocalField(label: String(localized: "Domain"), text: $model.domain, prompt: "kaeso.example.com", submit: connect)
            .padding(.top, 24)
        HStack(alignment: .center, spacing: 12) {
            Text(verbatim: model.serverCommand)
                .font(.system(size: 12, design: .monospaced))
                .lineSpacing(3)
                .textSelection(.enabled)
                .fixedSize(horizontal: false, vertical: true)
                .frame(maxWidth: .infinity, alignment: .leading)
            Button {
                model.copyServerCommand()
                copied = true
            } label: {
                Image(copied ? .check16 : .copy16)
                    .frame(width: 28, height: 28)
                    .contentShape(Rectangle())
            }
            .buttonStyle(QuietButtonStyle())
            .help(String(localized: "Copy Command"))
            .accessibilityLabel(copied ? String(localized: "Command copied") : String(localized: "Copy Command"))
        }
        .padding(.leading, 14)
        .padding(.trailing, 6)
        .padding(.vertical, 12)
        .background(Plate(radius: 12))
        .padding(.top, 16)
        .onChange(of: model.serverCommand) { copied = false }
        Button(String(localized: "Connect"), action: connect)
            .buttonStyle(WideButtonStyle())
            .disabled(model.serverAddress == nil)
            .padding(.top, 20)
        HStack(spacing: 14) {
            Button {
                model.openURL(SetupModel.guide)
            } label: {
                HStack(spacing: 3) {
                    Text("Installation Guide")
                    Image(.externalLink14).accessibilityHidden(true)
                }
            }
            Button(String(localized: "Set Up on This Mac")) { model.onServer = false }
        }
        .buttonStyle(QuietButtonStyle())
        .padding(.top, 12)
    }

    private func connect() {
        if let url = model.serverAddress { model.connect(url) }
    }
}
