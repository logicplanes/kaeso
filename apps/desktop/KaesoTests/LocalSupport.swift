import Foundation
import os
@testable import Kaeso

// The `kaeso` command as a test directs it: what it says comes from the real command's recordings, line by line.
@MainActor
final class DirectedCommands {
    private(set) var requests: [HelperRequest] = []
    private(set) var cancelled = 0
    // How many of the pieces it said the app has used.
    let used = OSAllocatedUnfairLock(initialState: 0)
    // Docker takes the question and never answers.
    var hangs = false
    var check = "check-running"
    var freePort = 8080
    var installs: [(name: String, state: String, port: Int, update: String?)] = []
    // By name, what the command says of the servers on this Mac; nothing for an install that isn't here.
    var servers: [String: String] = [:]
    // A command from before that choice says nothing of it.
    var knowsServers = true
    private var working: AsyncThrowingStream<LocalPiece, any Error>.Continuation?

    var commands: any LocalCommands { Line(director: self) }

    static func recording(_ path: String) -> Data {
        let folder = Bundle(for: LocalEventTests.self).url(forResource: "fixtures", withExtension: nil)!
        return try! Data(contentsOf: folder.appending(path: path))
    }

    static func events(_ name: String) -> [String] {
        String(decoding: recording("events/\(name).jsonl"), as: UTF8.self).split(separator: "\n").map(String.init)
    }

    // Says the recording's next lines, up to the first one that holds the text, or to its end.
    func say(_ name: String, from first: String? = nil, through last: String? = nil) {
        var lines = Self.events(name)[...]
        if let first, let index = lines.firstIndex(where: { $0.contains(first) }) { lines = lines[index...] }
        if let last, let index = lines.firstIndex(where: { $0.contains(last) }) { lines = lines[...index] }
        working?.yield(LocalPiece(lines: Data(lines.joined(separator: "\n").utf8 + [0x0A])))
        if last == nil { end() }
    }

    func say(line: String) {
        working?.yield(LocalPiece(lines: Data(line.utf8 + [0x0A]), used: { [used] in used.withLock { $0 += 1 } }))
    }

    func end() {
        working?.finish()
        working = nil
    }

    fileprivate func take(_ request: HelperRequest, _ sink: AsyncThrowingStream<LocalPiece, any Error>.Continuation) {
        requests.append(request)
        switch request {
        case .check where hangs, .list where hangs: break
        case .check:
            let recorded = String(decoding: Self.recording("looking/\(check).json"), as: UTF8.self)
            let answer = knowsServers ? recorded : recorded.replacing("local_servers", with: "something_else")
            sink.yield(LocalPiece(lines: Data(answer.replacing("8080", with: "\(freePort)").utf8)))
            sink.finish()
        case .list:
            let entries = installs.map { one in
                let update = one.update.map { "\"\($0)\"" } ?? "null"
                let servers = servers[one.name].map { #","local_servers":"\#($0)""# } ?? ""
                return #"{"name":"\#(one.name)","state":"\#(one.state)","url":"http://localhost:\#(one.port)","port":\#(one.port),"version":"1.3.0","update":\#(update)\#(servers)}"#
            }
            sink.yield(LocalPiece(lines: Data("{\"installs\":[\(entries.joined(separator: ","))]}".utf8)))
            sink.finish()
        case .reveal: sink.finish()
        case .up, .down, .restart, .update, .localServers, .remove, .logs: working = sink
        }
    }

    fileprivate func cancel() { cancelled += 1 }

    private struct Line: LocalCommands {
        let director: DirectedCommands

        func start(_ request: HelperRequest) -> LocalRun {
            let (output, sink) = AsyncThrowingStream.makeStream(of: LocalPiece.self)
            Task { @MainActor in director.take(request, sink) }
            return LocalRun(output: output, cancel: { Task { @MainActor in director.cancel() } })
        }
    }
}
