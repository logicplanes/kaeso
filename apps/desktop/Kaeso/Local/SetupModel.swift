import AppKit
import Combine

// The page that sets up a new Kaeso on this Mac.
@MainActor
final class SetupModel: ObservableObject {
    enum Stage: Equatable {
        case looking
        case ready(DockerCheck)
        case needsDocker
        case working(LocalWork)
        case finished
        case failed(LocalFailure)
        case server
    }

    @Published var name = InstallName.usual.text
    @Published var port = InstallPort.first.text
    @Published var reachesServers = false
    @Published var showsOptions = false
    @Published var onServer = false
    @Published var domain = ""
    @Published private(set) var stopped = false
    @Published private(set) var current: InstallName?
    @Published private(set) var isFinished = false
    // The port of a set-up that got as far as its databases: from then on the command keeps it.
    @Published private(set) var keptPort: InstallPort?

    let host: LocalHost
    var leave: () -> Void = {}
    var showLogs: (InstallName) -> Void = { _ in }
    var connect: (URL) -> Void = { _ in }
    var openURL: (URL) -> Void = { NSWorkspace.shared.open($0) }
    var pasteboard = NSPasteboard.general

    static let guide = URL(link: "https://docs.kaeso.app/self-hosting/installation")

    init(host: LocalHost) {
        self.host = host
    }

    var stage: Stage {
        if onServer { return .server }
        if isFinished { return .finished }
        if let current {
            if let work = host.works[current] { return .working(work) }
            if let failure = host.troubles[current]?.failure {
                switch failure.reason {
                case .dockerMissing: return .needsDocker
                default: return .failed(failure)
                }
            }
        }
        guard let check = host.check else { return .looking }
        return check.docker.state == .missing ? .needsDocker : .ready(check)
    }

    // A fresh page: the first free name and port, unless a setup is on its way.
    func prepare() async {
        if let current, host.works[current] != nil { return }
        current = nil
        isFinished = false
        stopped = false
        onServer = false
        keptPort = nil
        reachesServers = false
        // Docker can take a while to answer, and what someone typed meanwhile stays.
        let (oldName, oldPort) = (name, port)
        await host.look()
        if name == oldName { name = freeName.text }
        if port == oldPort, let port = host.check.flatMap({ InstallPort($0.port) }) { self.port = port.text }
    }

    private var freeName: InstallName {
        let taken = Set(host.installs.map(\.name))
        let candidates = [InstallName.usual] + (2...99).compactMap { InstallName("\(InstallName.usual)-\($0)") }
        return candidates.first { !taken.contains($0) } ?? .usual
    }

    var nameProblem: String? {
        guard let name = InstallName(name) else { return String(localized: "Use 1 to 32 lowercase letters, digits and hyphens.") }
        return host[name] == nil || name == current ? nil : String(localized: "“\(name.text)” is already on this Mac.")
    }

    var portProblem: String? {
        if let keptPort, name == current?.text, chosenPort != keptPort { return String(localized: "“\(name)” has run already and keeps port \(keptPort.text).") }
        return chosenPort == nil ? String(localized: "Use a number from 1024 to 65535.") : nil
    }

    // Its first start decides whether it reaches servers on this Mac; from then on that is changed in its menu.
    var offersServers: Bool {
        host.check?.localServers != nil && InstallName(name).flatMap { host[$0] }?.localServers == nil
    }

    private var chosenPort: InstallPort? { Int(port).flatMap(InstallPort.init) }

    // A name that is there already belongs to a setup that stopped halfway when it is this page's own; the command goes on from there.
    func setUp() {
        guard let name = InstallName(name), let port = chosenPort, host[name] == nil || name == current, portProblem == nil else {
            showsOptions = true
            return
        }
        stopped = false
        if current != name { keptPort = nil }
        current = name
        host.setUp(name, port: port, localServers: reachesServers && offersServers)
    }

    func cancel() {
        guard let current, host.works[current] != nil else { return leave() }
        host.cancel(current)
    }

    func wasStopped(_ work: LocalWork) {
        stopped = true
        ended(work)
    }

    func ended(_ work: LocalWork) {
        if work.name == current, work.hasRun { keptPort = chosenPort }
    }

    // Goes on by itself once Docker is there, which the page has said before.
    func waitForDocker() async {
        if await host.dockerArrives(), !onServer { setUp() }
    }

    func act(_ action: LocalAction) {
        switch action {
        case .tryAgain, .updateNow: setUp()
        case .takePort(let port):
            self.port = port.text
            setUp()
        case .choosePort:
            if let current { host.forgetTrouble(of: current) }
            showsOptions = true
        case .setUpOnServer: onServer = true
        case .readSteps(let url): openURL(url)
        case .giveUp, .notNow: leave()
        case .showLogs: if let current { showLogs(current) }
        case .copyDetails: if let report = current.flatMap(host.report) { copy(report) }
        }
    }

    func finish() { isFinished = true }

    var serverAddress: URL? {
        guard let url = try? InstanceAddress.normalize(domain), let host = url.host(), !InstanceAddress.isLocal(host), url.scheme == "https", url.port == nil,
              host.contains("."), host.utf8.allSatisfy(Self.isPlain)
        else { return nil }
        return url
    }

    // A URL's host may hold $, ( and ;, which a shell would act on; the command to copy takes only what a domain is made of.
    private static func isPlain(_ byte: UInt8) -> Bool {
        (0x30...0x39).contains(byte) || (0x61...0x7A).contains(byte) || byte == UInt8(ascii: ".") || byte == UInt8(ascii: "-")
    }

    var serverCommand: String {
        let domain = serverAddress?.host() ?? "kaeso.example.com"
        return "curl -fsSL https://kaeso.app/install.sh | sh -s -- --domain \(domain)"
    }

    func copyServerCommand() { copy(serverCommand) }

    private func copy(_ text: String) {
        pasteboard.clearContents()
        pasteboard.setString(text, forType: .string)
    }
}
