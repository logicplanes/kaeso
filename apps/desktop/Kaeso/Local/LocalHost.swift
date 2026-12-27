import Combine
import Foundation

struct LocalTrouble: Equatable, Sendable {
    var kind: LocalWork.Kind
    var failure: LocalFailure
}

// The Kaeso installs on this Mac and what the app does with them. It asks the `kaeso` command and remembers only its last answers.
@MainActor
final class LocalHost: ObservableObject {
    @Published private(set) var check: DockerCheck?
    @Published private(set) var installs: [LocalInstall] = []
    @Published private(set) var works: [InstallName: LocalWork] = [:]
    @Published private(set) var troubles: [InstallName: LocalTrouble] = [:]

    var began: (LocalWork) -> Void = { _ in }
    var finished: (LocalWork, LocalResult) -> Void = { _, _ in }
    var stopped: (LocalWork) -> Void = { _ in }
    private let commands: any LocalCommands
    private let pause: @Sendable () async throws -> Void
    private var runs: [InstallName: LocalRun] = [:]

    init(commands: any LocalCommands, pause: @escaping @Sendable () async throws -> Void = { try await Task.sleep(for: .seconds(3)) }) {
        self.commands = commands
        self.pause = pause
    }

    subscript(name: InstallName) -> LocalInstall? { installs.first { $0.name == name } }

    func look() async {
        async let check: DockerCheck? = answer(to: .check)
        async let list: LocalList? = answer(to: .list)
        let (newCheck, newList) = await (check, list)
        if let newCheck, newCheck != self.check { self.check = newCheck }
        if let newList, newList.installs != installs { installs = newList.installs }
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

    func setUp(_ name: InstallName, port: InstallPort?) { begin(.setUp, name, .up(name, port: port)) }
    func start(_ name: InstallName) { begin(.start, name, .up(name, port: nil)) }
    func stop(_ name: InstallName) { begin(.stop, name, .down(name)) }
    func restart(_ name: InstallName) { begin(.restart, name, .restart(name)) }
    func update(_ name: InstallName, stepsByHandDone: Bool = false) { begin(.update, name, .update(name, stepsByHandDone: stepsByHandDone)) }
    func remove(_ name: InstallName) { begin(.remove, name, .remove(name)) }

    func again(_ name: InstallName) {
        switch troubles[name]?.kind {
        case .stop: stop(name)
        case .restart: restart(name)
        case .update: update(name)
        case .remove: remove(name)
        case .setUp, .start, nil: start(name)
        }
    }

    func reveal(_ name: InstallName) {
        let run = commands.start(.reveal(name))
        Task { do { for try await _ in run.output {} } catch {} }
    }

    func logs(of name: InstallName) -> LocalRun { commands.start(.logs(name)) }

    func cancel(_ name: InstallName) {
        guard let run = runs[name] else { return }
        works[name]?.cancelling = true
        run.cancel()
    }

    func forgetTrouble(of name: InstallName) { troubles[name] = nil }

    private func begin(_ kind: LocalWork.Kind, _ name: InstallName, _ request: HelperRequest) {
        guard works[name] == nil else { return }
        troubles[name] = nil
        let work = LocalWork(kind, name)
        works[name] = work
        let run = commands.start(request)
        runs[name] = run
        began(work)
        Task { await follow(run, name) }
    }

    private func follow(_ run: LocalRun, _ name: InstallName) async {
        var last: LocalEvent?
        do {
            for try await lines in run.output {
                for line in lines.split(separator: 0x0A) {
                    guard last == nil, let event = LocalEvent(line: Data(line)) else { continue }
                    works[name]?.take(event)
                    if event.isLast { last = event }
                }
            }
        } catch {
            last = last ?? .failed(LocalFailure(.commandLost))
        }
        runs[name] = nil
        // The list is fresh before the work leaves it, so an install never shows its state of before.
        await look()
        guard let work = works.removeValue(forKey: name) else { return }
        switch last {
        case .done(let result): finished(work, result)
        case .failed(let failure) where failure.reason == .cancelled: stopped(work)
        case .failed(let failure): troubles[name] = LocalTrouble(kind: work.kind, failure: failure)
        default: troubles[name] = LocalTrouble(kind: work.kind, failure: LocalFailure(.commandLost))
        }
    }

    private func answer<Answer: Decodable & Sendable>(to request: HelperRequest) async -> Answer? {
        var all = Data()
        do {
            for try await piece in commands.start(request).output { all.append(piece) }
        } catch { return nil }
        return try? JSONDecoder().decode(Answer.self, from: all)
    }
}
