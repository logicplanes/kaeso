import AppKit
import os

// One connection's part of the helper: it runs one request, tells the app its lines and ends it when the app says so or goes away.
final class Desk: NSObject, HelperService, Sendable {
    private struct State {
        var taken = false
        var cancelled = false
        var command: Command?
    }

    private let connection: HelperLine
    private let state = OSAllocatedUnfairLock(initialState: State())

    init(connection: NSXPCConnection) {
        self.connection = HelperLine(connection)
    }

    func run(_ call: Data, reply: @escaping @Sendable (Int32) -> Void) {
        let first = state.withLock { state in
            defer { state.taken = true }
            return !state.taken
        }
        guard first, call.count <= HelperCall.largest, let call = try? JSONDecoder().decode(HelperCall.self, from: call) else {
            return reply(HelperEnd.refused)
        }
        if case .reveal(let name) = call.request {
            return reply(Installs.reveal(name) ? 0 : HelperEnd.notStarted)
        }
        let isLogs = if case .logs = call.request { true } else { false }
        guard let arguments = Arguments.of(call.request), let command = Command(arguments: arguments, language: call.language, endsAtInterrupt: isLogs) else {
            return reply(HelperEnd.notStarted)
        }
        let cancelled = state.withLock { state in
            state.command = command
            return state.cancelled
        }
        if cancelled { command.cancel() }
        Task {
            for await lines in command.lines { await connection.send(lines) }
            reply(await command.end())
        }
    }

    func close() {
        connection.close()
        cancel()
    }

    func cancel() {
        state.withLock { state in
            state.cancelled = true
            return state.command
        }?.cancel()
    }
}

extension HelperLine {
    // Exactly one of the reply and the error handler is called, so the wait always ends.
    func send(_ lines: Data) async {
        await withCheckedContinuation { (done: CheckedContinuation<Void, Never>) in
            var sent = false
            use { connection in
                let app = connection.remoteObjectProxyWithErrorHandler { _ in done.resume() } as? any HelperListening
                app?.received(lines) { done.resume() }
                sent = app != nil
            }
            if !sent { done.resume() }
        }
    }
}
