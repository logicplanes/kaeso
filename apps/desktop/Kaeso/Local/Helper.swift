import Foundation
import os

// One run of the `kaeso` command, as whole lines while it works. The output ends when the command has.
struct LocalRun: Sendable {
    let output: AsyncThrowingStream<LocalPiece, any Error>
    // Asks the command to stop; the output still brings what it says last.
    let cancel: @Sendable () -> Void
}

// The helper sends the next lines only after these were used, so a reader that is slow slows the command instead of the app.
struct LocalPiece: Sendable {
    let lines: Data
    var used: @Sendable () -> Void = {}
}

protocol LocalCommands: Sendable {
    func start(_ request: HelperRequest) -> LocalRun
}

enum HelperProblem: Error, Equatable {
    case unreachable
    case refused
}

// Reaches the helper in the app's own bundle, the only part of the app outside the sandbox.
struct Helper: LocalCommands {
    static let name = (Bundle.main.bundleIdentifier ?? "app.kaeso.desktop") + ".helper"

    var language: @Sendable () -> HelperCall.Language = { .preferred }

    func start(_ request: HelperRequest) -> LocalRun {
        let (output, sink) = AsyncThrowingStream.makeStream(of: LocalPiece.self)
        let connection = NSXPCConnection(serviceName: Self.name)
        connection.remoteObjectInterface = NSXPCInterface(with: HelperService.self)
        connection.exportedInterface = NSXPCInterface(with: HelperListening.self)
        connection.exportedObject = Ear(sink: sink)
        connection.invalidationHandler = { sink.finish(throwing: HelperProblem.unreachable) }
        // The helper died with the command it ran; a new one would know nothing of this run.
        connection.interruptionHandler = { sink.finish(throwing: HelperProblem.unreachable) }
        connection.resume()
        let line = HelperLine(connection)
        sink.onTermination = { _ in line.close() }
        guard let call = try? JSONEncoder().encode(HelperCall(request: request, language: language())) else {
            sink.finish(throwing: HelperProblem.refused)
            return LocalRun(output: output, cancel: {})
        }
        line.use { connection in
            let helper = connection.remoteObjectProxyWithErrorHandler { _ in sink.finish(throwing: HelperProblem.unreachable) } as? any HelperService
            helper?.run(call) { status in
                if status == HelperEnd.refused || status == HelperEnd.notStarted { sink.finish(throwing: HelperProblem.refused) } else { sink.finish() }
            }
        }
        return LocalRun(output: output, cancel: { line.use { ($0.remoteObjectProxy as? any HelperService)?.cancel() } })
    }
}

final class Ear: NSObject, HelperListening, Sendable {
    private let sink: AsyncThrowingStream<LocalPiece, any Error>.Continuation

    init(sink: AsyncThrowingStream<LocalPiece, any Error>.Continuation) {
        self.sink = sink
    }

    func received(_ lines: Data, taken: @escaping @Sendable () -> Void) {
        sink.yield(LocalPiece(lines: lines, used: taken))
    }
}

extension HelperCall.Language {
    // The language the app shows, not the Mac's: the command's messages stand among the app's own words.
    static var preferred: Self {
        switch Bundle.main.preferredLocalizations.first?.prefix(2) {
        case "de": .de
        case "zh": .zh
        default: .en
        }
    }
}
