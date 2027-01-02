import AppKit
import XCTest
@testable import Kaeso

@MainActor
final class SetupModelTests: XCTestCase {
    private let directed = DirectedCommands()
    private var host: LocalHost!
    private var model: SetupModel!
    private var left = 0

    override func setUp() async throws {
        host = LocalHost(commands: directed.commands, pause: {})
        model = SetupModel(host: host)
        model.leave = { [unowned self] in left += 1 }
        host.stopped = { [unowned self] in model.wasStopped($0) }
        host.failed = { [unowned self] work, _ in model.ended(work) }
    }

    private func until(_ what: String, _ condition: () -> Bool) async {
        for _ in 0..<10_000 where !condition() { await Task.yield() }
        XCTAssertTrue(condition(), what)
    }

    private func fail(_ recording: String) async {
        await model.prepare()
        model.setUp()
        await until("it begins") { directed.requests.last == .up(.usual, port: InstallPort(Int(model.port)!)) }
        directed.say(recording)
        await until("it fails") { host.works.isEmpty }
    }

    private func words(freePort: Int? = nil) -> FailureWords? {
        guard case .failed(let failure) = model.stage else { return nil }
        return FailureWords(failure, at: .init(name: "Local", isNew: true, address: "localhost:8080", engine: .colima, freePort: freePort.flatMap(InstallPort.init)))
    }

    func testThePageHasLookedBeforeItAsks() async {
        XCTAssertEqual(model.stage, .looking)
        directed.installs = [("local", "running", 8080, nil)]
        directed.freePort = 8081
        await model.prepare()
        guard case .ready(let check) = model.stage else { return XCTFail("\(model.stage)") }
        XCTAssertEqual(check.docker.state, .running)
        XCTAssertEqual(model.name, "local-2")
        XCTAssertEqual(model.port, "8081")
        XCTAssertNil(model.nameProblem)
        XCTAssertNil(model.portProblem)
    }

    func testAWrongNameOrPortSaysWhatFits() async {
        directed.installs = [("local", "running", 8080, nil)]
        await model.prepare()
        for name in ["", "Mein Kaeso", "-a", "../a", String(repeating: "a", count: 33)] {
            model.name = name
            XCTAssertEqual(model.nameProblem, "Use 1 to 32 lowercase letters, digits and hyphens.", name)
        }
        model.name = "local"
        XCTAssertEqual(model.nameProblem, "“local” is already on this Mac.")
        model.name = "work"
        for port in ["", "80", "65536", "8080; ls"] {
            model.port = port
            XCTAssertEqual(model.portProblem, "Use a number from 1024 to 65535.", port)
        }
        model.setUp()
        XCTAssertTrue(model.showsOptions)
        XCTAssertNil(model.current)
    }

    func testMissingDockerGoesOnByItselfOnceItIsThere() async {
        directed.check = "check-missing"
        await model.prepare()
        XCTAssertEqual(model.stage, .needsDocker)
        let waiting = Task { await model.waitForDocker() }
        let looks = directed.requests.count
        await until("it keeps looking") { directed.requests.count > looks + 4 }
        XCTAssertNil(model.current)
        directed.check = "check-stopped"
        await waiting.value
        XCTAssertEqual(model.current, .usual)
        await until("it sets up") { directed.requests.last == .up(.usual, port: .first) }
    }

    func testNobodyIsSurprisedAfterChoosingAServer() async {
        directed.check = "check-missing"
        await model.prepare()
        model.onServer = true
        directed.check = "check-running"
        await model.waitForDocker()
        XCTAssertNil(model.current)
    }

    func testATakenPortOffersTheNextFreeOne() async {
        await fail("port-taken")
        XCTAssertEqual(words(freePort: 8081)?.title, "Port 8080 is taken")
        XCTAssertEqual(words(freePort: 8081)?.action.title, "Use Port 8081")
        XCTAssertEqual(words(freePort: 8080)?.action, .choosePort)
        model.act(.takePort(InstallPort(8081)!))
        await until("it goes on") { directed.requests.last == .up(.usual, port: InstallPort(8081)) }
    }

    func testAnotherPortIsChosenWhereNameAndPortAre() async {
        await fail("port-taken")
        model.act(.choosePort)
        guard case .ready = model.stage else { return XCTFail("\(model.stage)") }
        XCTAssertTrue(model.showsOptions)
    }

    func testAfterCancellingTheSameButtonGoesOn() async {
        await model.prepare()
        model.setUp()
        await until("it begins") { directed.requests.last == .up(.usual, port: .first) }
        model.cancel()
        await until("it is cancelled") { directed.cancelled == 1 }
        directed.installs = [("local", "stopped", 8080, nil)]
        directed.say("cancelled")
        await until("it stops") { model.stopped }
        XCTAssertEqual(left, 0)
        guard case .ready = model.stage else { return XCTFail("\(model.stage)") }
        XCTAssertNil(model.nameProblem, "its own name doesn't turn the button off")
        model.setUp()
        await until("it goes on") { directed.requests.last == .up(.usual, port: .first) }
    }

    func testAHalfFinishedSetupTakesAnotherPort() async {
        let next = InstallPort(8081)!
        await fail("port-taken")
        directed.installs = [("local", "stopped", 8080, nil)]
        await host.look()
        model.act(.takePort(next))
        await until("it goes on there") { directed.requests.last == .up(.usual, port: next) }
        directed.say("cancelled")
        await until("it stops") { model.stopped }
        model.port = "9090"
        model.setUp()
        await until("it takes the typed one") { directed.requests.last == .up(.usual, port: InstallPort(9090)) }
    }

    func testOneThatRanKeepsItsPort() async {
        await fail("did-not-start")
        model.act(.choosePort)
        model.port = "8081"
        XCTAssertEqual(model.portProblem, "“local” has run already and keeps port 8080.")
        let asked = directed.requests.count
        model.setUp()
        for _ in 0..<50 { await Task.yield() }
        XCTAssertEqual(directed.requests.count, asked)
        model.port = "8080"
        XCTAssertNil(model.portProblem)
        model.name = "work"
        model.port = "8081"
        XCTAssertNil(model.portProblem, "another one chooses its own")
        model.setUp()
        XCTAssertNil(model.keptPort)
        let words = FailureWords(LocalFailure(.portTaken(8080)), at: .init(name: "Local", isNew: true, keepsPort: true, address: "localhost:8080", freePort: InstallPort(8081)))
        XCTAssertEqual([words.action], [.tryAgain], "no port is offered that it can't take")
    }

    func testTheServersOnThisMacAreAllowedOnlyBySomebodyAndUntilItHasRun() async {
        await model.prepare()
        XCTAssertTrue(model.offersServers)
        XCTAssertFalse(model.reachesServers)
        model.reachesServers = true
        await attempt("disk-full", asks: true)
        model.act(.tryAgain)
        await until("the next try says so too") { directed.requests.count { $0 == .up(.usual, port: .first, localServers: true) } == 2 }
        directed.say(line: #"{"event":"note","reason":"local_servers_unreachable","message":"This Docker says no address.","hint":null,"details":null}"#)
        await until("the page hears of it") { host.works[.usual]?.serversNotice?.hasPrefix("Servers on this Mac stay out of reach") == true }
        directed.installs = [("local", "degraded", 8080, nil)]
        directed.servers = ["local": "off"]
        directed.say("did-not-start")
        await until("it fails") { host.works.isEmpty }
        XCTAssertFalse(model.offersServers, "its first start has decided it")
        model.act(.tryAgain)
        await until("it goes on without") { directed.requests.last == .up(.usual, port: .first) }
    }

    func testAFreshSetUpAllowsNothing() async {
        await model.prepare()
        model.reachesServers = true
        await model.prepare()
        XCTAssertFalse(model.reachesServers)
    }

    func testACommandThatDoesNotKnowTheChoiceIsNotAskedForIt() async {
        directed.knowsServers = false
        await model.prepare()
        XCTAssertFalse(model.offersServers)
        model.reachesServers = true
        await attempt("second-start", asks: false)
    }

    private func attempt(_ recording: String, asks localServers: Bool) async {
        model.setUp()
        await until("it begins") { directed.requests.last == .up(.usual, port: .first, localServers: localServers) }
        directed.say(recording)
        await until("it ends") { host.works.isEmpty }
    }

    func testWhatIsTypedWhileDockerIsLookedForStays() async {
        directed.installs = [("local", "running", 8080, nil)]
        directed.freePort = 8085
        let looking = Task { await model.prepare() }
        await until("it looks") { !directed.requests.isEmpty }
        model.name = "work"
        await looking.value
        XCTAssertEqual([model.name, model.port], ["work", "8085"])
        let again = Task { await model.prepare() }
        await until("it looks again") { directed.requests.count > 2 }
        model.port = "9090"
        await again.value
        XCTAssertEqual([model.name, model.port], ["local-2", "9090"])
    }

    func testEveryFailureHasANextStep() {
        let reasons: [LocalFailure.Reason] = [
            .dockerMissing, .dockerStopped, .dockerNotAllowed, .dockerOld, .otherDocker(holds: .orbstack, answers: .colima), .otherDocker(holds: nil, answers: .colima), .composeMissing, .composeOld, .architecture, .diskFull(needed: 5_000_000_000, free: 1_800_000_000),
            .diskFull(needed: nil, free: nil), .portTaken(8080), .portTaken(nil), .releaseUnreachable, .imageUnreachable, .didNotStart(service: "gateway"), .didNotStart(service: nil), .noAnswer,
            .stepsByHand(version: "2.0.0", notes: nil), .updateRunning, .commandLost, .other,
        ]
        for reason in reasons {
            for isNew in [true, false] {
                var failure = LocalFailure(reason)
                failure.message = "The settings can’t be read."
                let words = FailureWords(failure, at: .init(name: "Local", isNew: isNew, answers: !isNew, address: "localhost:8080", engine: nil, freePort: nil))
                XCTAssertFalse(words.title.isEmpty, "\(reason)")
                XCTAssertFalse(words.text.isEmpty, "\(reason)")
                XCTAssertFalse(words.text.contains("--"), "\(reason): \(words.text)")
                XCTAssertFalse(words.text.contains(failure.message), "\(reason): \(words.text)")
                XCTAssertEqual(words.others.last, isNew ? .giveUp : .notNow, "\(reason)")
            }
        }
    }

    func testAnInstallInAnotherDockerNamesBoth() {
        guard case .failed(let failure)? = DirectedCommands.events("other-docker").last.flatMap({ LocalEvent(line: Data($0.utf8)) }) else { return XCTFail("not a failure") }
        XCTAssertEqual(failure.reason, .otherDocker(holds: .orbstack, answers: .colima))
        XCTAssertFalse(failure.reason.leavesAnInstallChanged)
        let place = FailureWords.Place(name: "Local", isNew: false, address: "localhost:8080")
        let words = FailureWords(failure, at: place)
        XCTAssertEqual(words.title, "“Local” is in OrbStack")
        XCTAssertEqual(words.text, "This Mac uses Colima now, so nothing was started.\nStart OrbStack, or restart it if it’s running, then try again.")
        XCTAssertNil(words.quote)
        for (holds, answers) in [(nil, DockerEngine.colima), (.colima, .colima)] as [(DockerEngine?, DockerEngine?)] {
            XCTAssertEqual(FailureWords(LocalFailure(.otherDocker(holds: holds, answers: answers)), at: place).title, "“Local” is in another Docker")
        }
    }

    func testAFailureTheAppDoesNotKnowShowsTheCommandsWords() throws {
        let line = #"{"event":"failed","error":{"reason":"something_new","message":"The settings can't be read.","hint":"Look at the file.","details":null}}"#
        guard case .failed(let failure) = LocalEvent(line: Data(line.utf8)) else { return XCTFail("not a failure") }
        let words = FailureWords(failure, at: .init(name: "Local", isNew: false, address: "localhost:8080"))
        XCTAssertEqual(words.text, "Kaeso reports:")
        XCTAssertEqual(words.quote, "The settings can't be read.\nLook at the file.")
        XCTAssertEqual(words.others, [.copyDetails, .showLogs])
        XCTAssertEqual(FailureWords(failure, at: .init(name: "Local", isNew: true, hasLogs: false, address: "localhost:8080")).others, [.copyDetails, .giveUp])
        XCTAssertEqual(FailureWords(LocalFailure(.other), at: .init(name: "Local", isNew: true, address: "localhost:8080")).text, "Kaeso didn’t say why.")
    }

    func testTheDetailsToSendAlongNameNobodyAndHoldNoLink() async {
        await model.prepare()
        model.setUp()
        await until("it begins") { directed.requests.last == .up(.usual, port: .first) }
        directed.say("first-install", through: #""release","state":"running""#)
        directed.say(line: #"{"event":"failed","error":{"reason":"something_new","message":"Can't read /Users/somebody/Library/x.yaml.","hint":"Open http://localhost:8080/setup#token=abc123 again.","details":null}}"#)
        directed.end()
        await until("it fails") { host.works.isEmpty }
        model.pasteboard = NSPasteboard(name: NSPasteboard.Name("kaeso.tests.\(UUID().uuidString)"))
        defer { model.pasteboard.releaseGlobally() }
        model.act(.copyDetails)
        let text = model.pasteboard.string(forType: .string) ?? ""
        XCTAssertTrue(text.hasPrefix("Kaeso for Mac "), text)
        for line in ["Docker: engine, 29.1.0, Compose 2.40.0", "During: setUp, release", "Reason: something_new", "Can't read ~/Library/x.yaml.", "Open http://localhost:8080/setup#token=… again."] {
            XCTAssertTrue(text.split(separator: "\n").contains(Substring(line)), text)
        }
        XCTAssertFalse(text.contains("somebody") || text.contains("abc123"), text)
    }

    func testTheServersCommandTakesOnlyADomain() {
        let example = "curl -fsSL https://kaeso.app/install.sh | sh -s -- --domain kaeso.example.com"
        XCTAssertEqual(model.serverCommand, example)
        for domain in ["$(id).example.com", "a.example.com;id", "a.example.com`id`", "a b.example.com", "localhost", "192.168.1.2", "http://ai.example.com", "ai.example.com:8443", "example"] {
            model.domain = domain
            XCTAssertNil(model.serverAddress, domain)
            XCTAssertEqual(model.serverCommand, example, domain)
        }
        model.domain = " https://AI.example.com/ "
        XCTAssertEqual(model.serverCommand, "curl -fsSL https://kaeso.app/install.sh | sh -s -- --domain ai.example.com")
        XCTAssertEqual(model.serverAddress?.absoluteString, "https://ai.example.com")
    }
}
