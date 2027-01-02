import Combine
import Foundation

struct LocalTrouble: Equatable, Sendable {
    var kind: LocalWork.Kind
    var failure: LocalFailure
    var step: LocalStep?
    var install: LocalInstall?
    var localServers = false
    var serversNotInEffect = false
}

// The Kaeso installs on this Mac and what the app does with them. It asks the `kaeso` command and remembers only its last answers.
@MainActor
final class LocalHost: ObservableObject {
    @Published private(set) var check: DockerCheck?
    @Published private(set) var installs: [LocalInstall] = []
    // Whether it is known which installs there are, or that the command can't tell.
    @Published private(set) var hasListed = false
    @Published private(set) var works: [InstallName: LocalWork] = [:]
    @Published private(set) var troubles: [InstallName: LocalTrouble] = [:]

    var began: (LocalWork) -> Void = { _ in }
    var finished: (LocalWork, LocalResult) -> Void = { _, _ in }
    var stopped: (LocalWork) -> Void = { _ in }
    var failed: (LocalWork, LocalFailure) -> Void = { _, _ in }
    // The install someone agreed to delete isn't the one that is there now.
    var notRemoved: (LocalInstall) -> Void = { _ in }
    private let commands: any LocalCommands
    private let pause: @Sendable () async throws -> Void
    private let patience: @Sendable (Duration) async -> Void
    private let now: () -> ContinuousClock.Instant
    private var runs: [InstallName: LocalRun] = [:]

    init(
        commands: any LocalCommands,
        pause: @escaping @Sendable () async throws -> Void = { try await Task.sleep(for: .seconds(3)) },
        patience: @escaping @Sendable (Duration) async -> Void = { try? await Task.sleep(for: $0) },
        now: @escaping () -> ContinuousClock.Instant = { .now }
    ) {
        self.commands = commands
        self.pause = pause
        self.patience = patience
        self.now = now
    }

    subscript(name: InstallName) -> LocalInstall? { installs.first { $0.name == name } }

    // The list doesn't wait for Docker, which the check asks and which can take its time.
    func look() async {
        async let check: DockerCheck? = answer(to: .check)
        async let list: Void = list()
        let newCheck = await check
        if let newCheck, newCheck != self.check { self.check = newCheck }
        await list
    }

    // Returns once it is known which installs there are. A command that takes longer than it may counts as one that finds none.
    func firstList(patience: @escaping () async -> Void = { try? await Task.sleep(for: .seconds(4)) }) async {
        guard !hasListed else { return }
        let limit = Task {
            await patience()
            hasListed = true
        }
        for await listed in $hasListed.values where listed { break }
        limit.cancel()
    }

    private func list() async {
        let list: LocalList? = await answer(to: .list)
        if let list, list.installs != installs { installs = list.installs }
        hasListed = true
    }

    // Whether the command still knows this very install, by its name and its address.
    private func stillHas(_ install: LocalInstall) async -> Bool {
        let list: LocalList? = await answer(to: .list)
        return list?.installs.contains { $0.name == install.name && $0.url == install.url } == true
    }

    // True once Docker is on this Mac; false when nobody waits for it anymore.
    func dockerArrives() async -> Bool {
        while !Task.isCancelled {
            do { try await pause() } catch { return false }
            await look()
            if let check, check.docker.state != .missing { return !Task.isCancelled }
        }
        return false
    }

    func setUp(_ name: InstallName, port: InstallPort?, localServers: Bool = false) { begin(.setUp, name, .up(name, port: port, localServers: localServers), localServers: localServers) }
    func start(_ name: InstallName, localServers: Bool = false) { begin(.start, name, .up(name, port: nil, localServers: localServers), localServers: localServers) }
    func open(_ name: InstallName) { begin(.open, name, .up(name, port: nil)) }
    func stop(_ name: InstallName) { begin(.stop, name, .down(name)) }
    func restart(_ name: InstallName) { begin(.restart, name, .restart(name)) }
    func reachServers(_ name: InstallName, _ on: Bool) { begin(.servers(on: on), name, .localServers(name, on: on)) }
    func update(_ name: InstallName, stepsByHandDone: Bool = false, automatic: Bool = false) {
        begin(.update, name, .update(name, stepsByHandDone: stepsByHandDone), automatic: automatic)
    }

    // The question before it can stand open for long, and so can the page after a deletion that failed. By then the name can
    // mean another install.
    func remove(_ install: LocalInstall) {
        Task {
            guard await stillHas(install) else {
                troubles[install.name] = nil
                return notRemoved(install)
            }
            begin(.remove, install.name, .remove(install.name), of: install)
        }
    }

    func again(_ name: InstallName) {
        switch troubles[name]?.kind {
        case .stop: stop(name)
        case .restart: restart(name)
        case .update: update(name)
        case .servers(let on): reachServers(name, on)
        case .remove: troubles[name]?.install.map(remove)
        // Its first start decides what it may reach; the command takes that choice only before.
        case .setUp, .start, .open, nil: start(name, localServers: troubles[name]?.localServers == true && self[name]?.localServers == nil)
        }
    }

    func reveal(_ name: InstallName) {
        let run = commands.start(.reveal(name))
        Task { do { for try await piece in run.output { piece.used() } } catch {} }
    }

    func logs(of name: InstallName) -> LocalRun { commands.start(.logs(name)) }

    func cancel(_ name: InstallName) {
        guard let run = runs[name] else { return }
        works[name]?.cancelling = true
        run.cancel()
    }

    // Before the app quits, which ends its commands: what goes on next time from where it was is cancelled, and anything else
    // would leave an install halfway, so it ends first. False when that takes long and nobody wants to quit anyway.
    func windUp(anyway: (LocalWork) -> Bool) async -> Bool {
        for (name, work) in works where work.goesOnLater { cancel(name) }
        await wait(.seconds(60)) { $0.values.allSatisfy(\.cancelling) }
        if let late = works.values.first(where: { !$0.cancelling }) {
            guard anyway(late) else { return false }
            runs.keys.forEach(cancel)
        }
        await wait(.seconds(10)) { $0.isEmpty }
        return true
    }

    private func wait(_ time: Duration, until isOver: @escaping ([InstallName: LocalWork]) -> Bool) async {
        let (ended, end) = AsyncStream.makeStream(of: Void.self)
        let limit = Task { [patience] in
            await patience(time)
            end.yield()
        }
        let watch = $works.sink { if isOver($0) { end.yield() } }
        for await _ in ended { break }
        watch.cancel()
        limit.cancel()
    }

    func forgetTrouble(of name: InstallName) { troubles[name] = nil }

    func report(on name: InstallName) -> String? {
        troubles[name].map { LocalReport.text($0, check: check, version: self[name]?.version) }
    }

    private func begin(_ kind: LocalWork.Kind, _ name: InstallName, _ request: HelperRequest, automatic: Bool = false, localServers: Bool = false, of install: LocalInstall? = nil) {
        guard works[name] == nil else { return }
        troubles[name] = nil
        var work = LocalWork(kind, name)
        work.isAutomatic = automatic
        work.install = install
        work.localServers = localServers
        works[name] = work
        let run = commands.start(request)
        runs[name] = run
        began(work)
        Task { await follow(run, name) }
    }

    private func follow(_ run: LocalRun, _ name: InstallName) async {
        var last: LocalEvent?
        do {
            for try await piece in run.output {
                defer { piece.used() }
                for line in piece.lines.split(separator: 0x0A) {
                    guard last == nil, let event = LocalEvent(line: Data(line)) else { continue }
                    works[name]?.take(event, at: now())
                    if event.isLast { last = event }
                }
            }
        } catch {
            last = last ?? .failed(LocalFailure(.commandLost))
        }
        runs[name] = nil
        await lookBriefly()
        // The command's word counts where the list didn't come in time.
        if case .done = last, works[name]?.kind == .stop, let index = installs.firstIndex(where: { $0.name == name && $0.state.answers }) { installs[index].state = .stopped }
        guard let work = works.removeValue(forKey: name) else { return }
        switch last {
        case .done(let result): finished(work, result)
        case .failed(let failure) where failure.reason == .cancelled: stopped(work)
        case .failed(let failure): fail(work, failure)
        default: fail(work, LocalFailure(.commandLost))
        }
    }

    // The list is fresh before the work leaves it, so an install never shows its state of before. A Docker that hangs keeps the
    // command from answering for seconds; what it says then comes later.
    private func lookBriefly() async {
        let (ended, end) = AsyncStream.makeStream(of: Void.self)
        Task {
            await look()
            end.yield()
        }
        let limit = Task { [patience] in
            await patience(.seconds(2))
            end.yield()
        }
        for await _ in ended { break }
        limit.cancel()
    }

    private func fail(_ work: LocalWork, _ failure: LocalFailure) {
        troubles[work.name] = LocalTrouble(kind: work.kind, failure: failure, step: work.step, install: work.install, localServers: work.localServers, serversNotInEffect: work.serversNotInEffect)
        failed(work, failure)
    }

    private func answer<Answer: Decodable & Sendable>(to request: HelperRequest) async -> Answer? {
        var all = Data()
        do {
            for try await piece in commands.start(request).output {
                all.append(piece.lines)
                piece.used()
            }
        } catch { return nil }
        return try? JSONDecoder().decode(Answer.self, from: all)
    }
}
