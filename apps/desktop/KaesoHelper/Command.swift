import Foundation
import os

// The `kaeso` command in the helper's own bundle, running. Its output comes in whole lines, and its standard input stays open:
// closing it is how the command is told to stop.
final class Command: Sendable {
    let lines: AsyncStream<Data>
    private let input: FileHandle
    private let ending: Task<Int32, Never>
    private let signal: @Sendable (Int32) -> Void
    private let cancelled = OSAllocatedUnfairLock(initialState: false)
    private let endsAtInterrupt: Bool

    // The command ends within a few seconds of losing its input; one that doesn't is asked, then made to.
    static let patience: Duration = .seconds(8)

    static var settings: URL {
        #if AD_HOC_SIGNED
        if let other = Bundle.main.object(forInfoDictionaryKey: "KaesoConfigDirectory") as? String, other.hasPrefix("/") {
            return URL(filePath: other)
        }
        #endif
        return URL.applicationSupportDirectory.appending(path: "Kaeso")
    }

    // `endsAtInterrupt` is for a command that doesn't look at its input. Any other signal leaves its Docker processes behind.
    init?(arguments: [String], language: HelperCall.Language, program: URL = Command.bundled, endsAtInterrupt: Bool = false) {
        let process = Process()
        let input = Pipe()
        let output = Pipe()
        process.executableURL = program
        process.arguments = arguments
        process.environment = Self.environment(language: language)
        process.currentDirectoryURL = URL(filePath: NSHomeDirectory())
        process.standardInput = input
        process.standardOutput = output
        process.standardError = FileHandle.nullDevice
        let (ended, end) = AsyncStream.makeStream(of: Int32.self)
        process.terminationHandler = { process in
            end.yield(process.terminationStatus)
            end.finish()
        }
        do { try process.run() } catch { return nil }
        let pid = process.processIdentifier
        self.input = input.fileHandleForWriting
        self.endsAtInterrupt = endsAtInterrupt
        ending = Task {
            for await status in ended { return status }
            return HelperEnd.notStarted
        }
        let running = OSAllocatedUnfairLock(initialState: true)
        signal = { number in running.withLock { if $0 { kill(pid, number) } } }
        let ending = ending
        Task {
            _ = await ending.value
            running.withLock { $0 = false }
        }
        lines = Self.lines(of: output.fileHandleForReading)
    }

    func end() async -> Int32 {
        let status = await ending.value
        cancel()
        return status
    }

    func cancel() {
        let first = cancelled.withLock { cancelled in
            defer { cancelled = true }
            return !cancelled
        }
        guard first else { return }
        try? input.close()
        if endsAtInterrupt { signal(SIGINT) }
        Task { [signal] in
            try? await Task.sleep(for: Self.patience)
            signal(SIGTERM)
            try? await Task.sleep(for: Self.patience)
            signal(SIGKILL)
        }
    }

    static var bundled: URL {
        Bundle.main.bundleURL.appending(path: "Contents/Helpers/kaeso")
    }

    // Nothing the app says gets into the environment but the language.
    private static let passed = ["HOME", "USER", "LOGNAME", "TMPDIR", "SSH_AUTH_SOCK", "DOCKER_HOST", "DOCKER_CONTEXT", "DOCKER_CONFIG"]

    static func environment(language: HelperCall.Language, from own: [String: String] = ProcessInfo.processInfo.environment) -> [String: String] {
        var environment = own.filter { passed.contains($0.key) }
        environment["PATH"] = "/usr/bin:/bin:/usr/sbin:/sbin"
        environment["KAESO_LANG"] = language.rawValue
        #if AD_HOC_SIGNED
        if settings != URL.applicationSupportDirectory.appending(path: "Kaeso") { environment["KAESO_CONFIG_DIR"] = settings.path }
        #endif
        return environment
    }

    // The stream asks for the next piece only when the last was taken, so nothing piles up here.
    private static func lines(of output: FileHandle) -> AsyncStream<Data> {
        let cutter = OSAllocatedUnfairLock(initialState: LineCutter())
        return AsyncStream {
            while true {
                guard let piece = await piece(of: output) else {
                    return cutter.withLock { $0.rest() }
                }
                if let lines = cutter.withLock({ $0.take(piece) }) { return lines }
            }
        }
    }

    private static func piece(of output: FileHandle) async -> Data? {
        await withCheckedContinuation { done in
            DispatchQueue.global(qos: .userInitiated).async {
                let piece = output.availableData
                done.resume(returning: piece.isEmpty ? nil : piece)
            }
        }
    }
}

struct LineCutter {
    // Longer than any line of the command; a line without an end must not fill the memory.
    static let longest = 1 << 20

    private var open = Data()

    mutating func take(_ piece: Data) -> Data? {
        guard let end = piece.lastIndex(of: 0x0A) else {
            open.append(piece)
            if open.count > Self.longest { open.removeAll() }
            return nil
        }
        let lines = open + piece[...end]
        open = Data(piece[piece.index(after: end)...])
        return lines
    }

    mutating func rest() -> Data? {
        defer { open.removeAll() }
        return open.isEmpty ? nil : open
    }
}
