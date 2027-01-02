import AppKit

enum LocalAction: Equatable {
    case tryAgain
    case takePort(InstallPort)
    case choosePort
    case showLogs
    case copyDetails
    case readSteps(URL)
    case updateNow(String?)
    case setUpOnServer
    case giveUp
    case notNow

    var title: String {
        switch self {
        case .tryAgain: String(localized: "Try Again")
        case .takePort(let port): String(localized: "Use Port \(port.text)")
        case .choosePort: String(localized: "Choose Another Port…")
        case .showLogs: String(localized: "Show Logs")
        case .copyDetails: String(localized: "Copy Details")
        case .readSteps: String(localized: "Read the Steps")
        case .updateNow(let version?): String(localized: "Update to \(version)")
        case .updateNow(nil): String(localized: "Update Now")
        case .setUpOnServer: String(localized: "Set Up on a Server…")
        case .giveUp: String(localized: "Cancel")
        case .notNow: String(localized: "Not Now")
        }
    }
}

extension InstallPort {
    // Without a separator: 8,080 is no port.
    var text: String { String(number) }
}

// What went wrong in the app's own words, and what to do about it as the button. Only a failure the app has no words for quotes
// the command's.
struct FailureWords: Equatable {
    var icon: ImageResource = .warning24
    var title: String
    var text: String
    var quote: String?
    var action: LocalAction = .tryAgain
    var others: [LocalAction] = []

    struct Place {
        var name: String
        var isNew: Bool
        var keepsPort = false
        // Whether the install is there already; a set-up can fail before it is.
        var hasLogs = true
        // Whether its console still answers, so there is a page to go back to.
        var answers = false
        var address: String
        var engine: DockerEngine?
        var freePort: InstallPort?
        // Its gateway may still run with what was chosen before about the servers on this Mac.
        var keepsServers = false
    }

    init(_ failure: LocalFailure, at place: Place) {
        switch failure.reason {
        // Without Docker the pages list the ways to get it instead.
        case .dockerMissing, .dockerStopped:
            title = String(localized: "Docker didn’t start")
            text = String(localized: "Open \(place.engine?.name ?? "Docker") and see whether it asks for something, then try again.")
        case .dockerNotAllowed:
            icon = .blocked24
            title = String(localized: "Docker doesn’t let Kaeso in")
            text = String(localized: "Your account on this Mac can’t use Docker.\nAllow it in Docker’s settings, then try again.")
        case .dockerOld:
            title = String(localized: "Docker is too old for Kaeso")
            text = String(localized: "Update \(place.engine?.name ?? "Docker"), then try again.")
        case .otherDocker(let holds?, let answers?) where holds != answers:
            title = String(localized: "“\(place.name)” is in \(holds.name)")
            text = String(localized: "This Mac uses \(answers.name) now, so nothing was started.\nStart \(holds.name), or restart it if it’s running, then try again.")
        case .otherDocker:
            title = String(localized: "“\(place.name)” is in another Docker")
            text = String(localized: "The Docker in use doesn’t have its data, so nothing was started.\nStart the Docker it was set up in, then try again.")
        case .composeMissing:
            title = String(localized: "Docker Compose is missing")
            text = String(localized: "Kaeso starts its parts with it. Docker Desktop and OrbStack bring it along; with Homebrew, install docker-compose.")
        case .composeOld:
            title = String(localized: "Docker Compose is too old for Kaeso")
            text = String(localized: "Update \(place.engine?.name ?? "Docker"), then try again.")
        case .architecture:
            icon = .blocked24
            title = String(localized: "Kaeso can’t run on this Mac")
            text = String(localized: "Docker runs on a processor Kaeso isn’t made for.")
            action = .setUpOnServer
        case .diskFull(let needed, let free):
            title = String(localized: "Docker’s disk is full")
            text = if let needed, let free, needed > free {
                String(localized: "Kaeso needs \(LocalAmount.size(needed)), and \(LocalAmount.size(free)) are free.\nMake room for \(LocalAmount.size(needed - free)) more, then try again.")
            } else if let needed {
                String(localized: "Kaeso needs \(LocalAmount.size(needed)). Delete images you no longer use, or give Docker a larger disk in its settings, then try again.")
            } else {
                String(localized: "Delete images you no longer use, or give Docker a larger disk in its settings, then try again.")
            }
        case .portTaken(let port):
            let taken = port.map { String($0) } ?? place.address
            title = String(localized: "Port \(taken) is taken")
            if place.isNew, !place.keepsPort {
                text = String(localized: "Another program on this Mac uses it.\nKaeso can use the next free one.")
                action = place.freePort.flatMap { Int($0.number) == port ? nil : .takePort($0) } ?? .choosePort
                if action != .choosePort { others = [.choosePort] }
            } else {
                text = String(localized: "Another program on this Mac uses the port “\(place.name)” answers on. Quit it, then try again.")
            }
        case .releaseUnreachable, .imageUnreachable:
            icon = .offline24
            title = String(localized: "Can’t download Kaeso")
            text = String(localized: "Check this Mac’s internet connection, then try again.\nWhat is already here stays.")
        case .didNotStart(let service):
            icon = .error24
            title = String(localized: "Kaeso didn’t start")
            text = Self.whatDidNotStart(service)
            others = [.showLogs]
        case .noAnswer:
            icon = .unreachable24
            title = String(localized: "Kaeso doesn’t answer yet")
            text = String(localized: "It has started, but nothing answers at \(place.address).\nIt may need a little longer.")
            others = [.showLogs]
        case .stepsByHand(let version, let notes):
            icon = .help24
            title = version.map { String(localized: "Steps before Kaeso \($0)") } ?? String(localized: "Steps before the update")
            text = String(localized: "Do what the release notes say, then update.\nNothing has changed yet.")
            if let notes {
                action = .readSteps(notes)
                others = [.updateNow(version)]
            } else {
                action = .updateNow(version)
            }
        case .updateRunning:
            title = String(localized: "An update is running")
            text = String(localized: "Kaeso is installing a new version right now.\nWait until it is done, then try again.")
        case .commandLost:
            icon = .error24
            title = String(localized: "That stopped halfway")
            text = String(localized: "What is done stays.\nTry again to go on from there.")
        case .nameInvalid, .releaseUnknown, .neverBack, .cancelled, .other:
            icon = .error24
            title = String(localized: "That didn’t work")
            quote = failure.said
            text = quote == nil ? String(localized: "Kaeso didn’t say why.") : String(localized: "Kaeso reports:")
            others = place.hasLogs ? [.copyDetails, .showLogs] : [.copyDetails]
        }
        if place.keepsServers {
            let notYet = String(localized: "Until Kaeso restarts, what was chosen before about servers on this Mac may still count.")
            text = quote == nil ? "\(text)\n\(notYet)" : "\(notYet)\n\(text)"
        }
        if place.isNew { others.append(.giveUp) } else if place.answers { others.append(.notNow) }
    }

    private static func whatDidNotStart(_ service: String?) -> String {
        switch service {
        case "gateway": String(localized: "The gateway didn’t get ready.\nThe logs say why.")
        case "console": String(localized: "The console didn’t get ready.\nThe logs say why.")
        case "caddy": String(localized: "The web server didn’t get ready.\nThe logs say why.")
        case "postgres", "clickhouse", "valkey": String(localized: "One of the databases didn’t get ready.\nThe logs say why.")
        default: String(localized: "One of its parts didn’t get ready.\nThe logs say why.")
        }
    }
}
