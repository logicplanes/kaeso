import Foundation

enum PageProblem: Equatable, Sendable {
    case offline
    case hostNotFound
    case unreachable
    case timedOut
    case gateway(Int)
    case certificate
    case secureConnection
    case restrictedPort
    case crashed
    case other(String)

    enum Recovery: Equatable, Sendable {
        case whenOnline
        case keepTrying
        case manual
    }

    private static let webKitDomain = "WebKitErrorDomain"

    // A cancelled load, a load WebKit handed to a download or a plug-in, and a navigation the app itself stopped are no problem.
    static func classify(_ error: Error) -> PageProblem? {
        let error = error as NSError
        if error.domain == webKitDomain {
            switch error.code {
            case 102, 204: return nil
            case 103: return .restrictedPort
            default: return .other(error.localizedDescription)
            }
        }
        guard error.domain == NSURLErrorDomain else { return .other(error.localizedDescription) }
        switch error.code {
        case NSURLErrorCancelled:
            return nil
        case NSURLErrorNotConnectedToInternet, NSURLErrorDataNotAllowed, NSURLErrorInternationalRoamingOff, NSURLErrorCallIsActive:
            return .offline
        case NSURLErrorCannotFindHost, NSURLErrorDNSLookupFailed:
            return .hostNotFound
        case NSURLErrorCannotConnectToHost, NSURLErrorNetworkConnectionLost, NSURLErrorBadServerResponse, NSURLErrorZeroByteResource, NSURLErrorResourceUnavailable:
            return .unreachable
        case NSURLErrorTimedOut:
            return .timedOut
        case NSURLErrorServerCertificateHasBadDate, NSURLErrorServerCertificateUntrusted, NSURLErrorServerCertificateHasUnknownRoot,
             NSURLErrorServerCertificateNotYetValid, NSURLErrorClientCertificateRejected, NSURLErrorClientCertificateRequired:
            return .certificate
        case NSURLErrorSecureConnectionFailed, NSURLErrorAppTransportSecurityRequiresSecureConnection:
            return .secureConnection
        default:
            return .other(error.localizedDescription)
        }
    }

    // A proxy in front of the install answers 502, 503 or 504 while the console behind it is down or restarting.
    static func gateway(status: Int) -> PageProblem? {
        (502...504).contains(status) ? .gateway(status) : nil
    }

    var recovery: Recovery {
        switch self {
        case .offline: .whenOnline
        case .hostNotFound, .unreachable, .timedOut, .gateway: .keepTrying
        case .certificate, .secureConnection, .restrictedPort, .crashed, .other: .manual
        }
    }

    // A changed network can cure everything but a port no page may use and a page that keeps crashing.
    var retriesWhenNetworkChanges: Bool {
        switch self {
        case .restrictedPort, .crashed: false
        default: true
        }
    }

    var symbol: String {
        switch self {
        case .offline: "wifi.slash"
        case .hostNotFound: "questionmark.circle"
        case .unreachable, .timedOut: "network.slash"
        case .gateway: "server.rack"
        case .certificate, .secureConnection: "lock.trianglebadge.exclamationmark"
        case .restrictedPort: "nosign"
        case .crashed: "exclamationmark.triangle"
        case .other: "exclamationmark.circle"
        }
    }

    func title(host: String) -> String {
        switch self {
        case .offline: String(localized: "You’re offline")
        case .hostNotFound: String(localized: "Can’t find \(host)")
        case .unreachable: String(localized: "Can’t reach \(host)")
        case .timedOut: String(localized: "\(host) isn’t responding")
        case .gateway: String(localized: "\(host) is unavailable")
        case .certificate, .secureConnection: String(localized: "Can’t connect securely to \(host)")
        case .restrictedPort: String(localized: "Can’t open \(host)")
        case .crashed: String(localized: "This page stopped working")
        case .other: String(localized: "Can’t open \(host)")
        }
    }

    var message: String {
        switch self {
        case .offline: String(localized: "Connect this Mac to the internet and the console comes back on its own.")
        case .hostNotFound: String(localized: "No server answers to this address. Check the address, or your network’s DNS.")
        case .unreachable: String(localized: "The install isn’t answering. It may be restarting, or it’s stopped.")
        case .timedOut: String(localized: "The install took too long to answer.")
        case .gateway(let status): String(localized: "The server in front of Kaeso answered with error \(status). The gateway may be restarting.")
        case .certificate: String(localized: "The install’s certificate isn’t valid, or this Mac doesn’t trust it.")
        case .secureConnection: String(localized: "A secure connection to the install couldn’t be made.")
        case .restrictedPort: String(localized: "Web pages can’t use this port. Use the port your install listens on.")
        case .crashed: String(localized: "The page closed unexpectedly several times in a row.")
        case .other(let reason): reason
        }
    }

    var waitingNote: String? {
        switch recovery {
        case .whenOnline: String(localized: "Waiting for a connection…")
        case .keepTrying: String(localized: "Trying again automatically…")
        case .manual: nil
        }
    }
}

// Retries back off so a stopped install isn't hammered: soon after the failure, then once a minute.
enum RetrySchedule {
    static let delays: [TimeInterval] = [2, 5, 10, 20, 30, 60]

    static func delay(after attempt: Int) -> TimeInterval {
        delays[min(max(attempt, 0), delays.count - 1)]
    }
}

// A page whose web process keeps dying shows why instead of reloading forever.
enum CrashGuard {
    static let limit = 3
    static let window: TimeInterval = 60

    static func shouldGiveUp(after crashes: [Date], now: Date) -> Bool {
        crashes.filter { now.timeIntervalSince($0) < window }.count >= limit
    }
}
