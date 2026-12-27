import Foundation
import os
@testable import Kaeso

struct DefaultsSuite: Sendable {
    let name = "app.kaeso.desktop.tests.\(UUID().uuidString)"

    var defaults: UserDefaults { UserDefaults(suiteName: name)! }

    // Removing the domain leaves an empty file behind; without deleting it every run adds a hundred of them.
    func remove() {
        UserDefaults.standard.removePersistentDomain(forName: name)
        CFPreferencesAppSynchronize(name as CFString)
        try? FileManager.default.removeItem(at: URL.libraryDirectory.appending(path: "Preferences/\(name).plist"))
    }
}

final class SteppingClock {
    private(set) var now: Date

    init(_ start: Date = Date(timeIntervalSinceReferenceDate: 800_000_000)) {
        now = start
    }

    func advance(by seconds: TimeInterval) {
        now += seconds
    }

    var reading: () -> Date { { self.now } }
}

// URLSession hands requests to this class on its own queue, so its answer and the requests it saw sit behind a lock.
final class ProbeURLProtocol: URLProtocol {
    enum Answer: Sendable {
        case status(Int, String)
        case failure(URLError.Code)
    }

    private struct State: Sendable {
        var answer: Answer = .status(404, "")
        var seen: [URLRequest] = []
    }

    private static let state = OSAllocatedUnfairLock(initialState: State())

    static func answer(with next: Answer) {
        state.withLock { $0 = State(answer: next) }
    }

    static var requests: [URLRequest] { state.withLock { $0.seen } }

    static func session() -> URLSession {
        let configuration = URLSessionConfiguration.ephemeral
        configuration.protocolClasses = [ProbeURLProtocol.self]
        return URLSession(configuration: configuration)
    }

    override class func canInit(with request: URLRequest) -> Bool { true }

    override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }

    override func startLoading() {
        let request = request
        let answer = Self.state.withLock { state in
            state.seen.append(request)
            return state.answer
        }
        switch answer {
        case .status(let code, let body):
            let response = HTTPURLResponse(url: request.url!, statusCode: code, httpVersion: "HTTP/1.1", headerFields: ["Content-Type": "application/json"])!
            client?.urlProtocol(self, didReceive: response, cacheStoragePolicy: .notAllowed)
            client?.urlProtocol(self, didLoad: Data(body.utf8))
            client?.urlProtocolDidFinishLoading(self)
        case .failure(let code):
            client?.urlProtocol(self, didFailWithError: URLError(code))
        }
    }

    override func stopLoading() {}
}

func url(_ text: String) -> URL { URL(string: text)! }

// A Mac without a `kaeso` command: every request ends without an answer.
struct NoCommands: LocalCommands {
    func start(_ request: HelperRequest) -> LocalRun {
        LocalRun(output: AsyncThrowingStream { $0.finish(throwing: HelperProblem.unreachable) }, cancel: {})
    }
}
