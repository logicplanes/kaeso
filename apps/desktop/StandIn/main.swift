import Foundation

// Plays the part of the `kaeso` command in Debug builds: the same calls answered from the recordings of the real one, with the
// name and port asked for, and no Docker. Which installs there are lies in one file in the settings folder.
// scripts/embed-command.sh puts the real command in its place.

setvbuf(stdout, nil, _IOLBF, 0)

let environment = ProcessInfo.processInfo.environment
let recordings = Bundle.main.executableURL!.resolvingSymlinksInPath().deletingLastPathComponent().deletingLastPathComponent().appending(path: "Resources/fixtures")
let words = CommandLine.arguments.dropFirst().filter { !["--json", "--events", "--no-open", "--no-use", "--yes"].contains($0) }

struct Install: Codable {
    var name: String
    var port: Int
    var running = true
    var servers: Bool?

    func fits(_ text: String) -> String {
        text.replacing("\"current\":true", with: "\"current\":\(!CommandLine.arguments.contains("--no-use"))")
            .replacing("kaeso-local", with: "kaeso-\(name)").replacing("\"name\":\"local\"", with: "\"name\":\"\(name)\"")
            .replacing("\\\"local\\\"", with: "\\\"\(name)\\\"").replacing("local/local", with: "local/\(name)").replacing("8080", with: "\(port)")
    }
}

let book: URL = {
    let folder = environment["KAESO_CONFIG_DIR"].map { URL(filePath: $0) } ?? URL.temporaryDirectory.appending(path: "kaeso-stand-in")
    try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    return folder.appending(path: "stand-in.json")
}()
var installs = (try? JSONDecoder().decode([Install].self, from: Data(contentsOf: book))) ?? []

@MainActor func save() { try? JSONEncoder().encode(installs).write(to: book, options: .atomic) }

func recording(_ name: String) -> String {
    (try? String(contentsOf: recordings.appending(path: name), encoding: .utf8)) ?? ""
}

func finish(_ code: Int32) -> Never {
    fflush(stdout)
    exit(code)
}

func option(_ name: String) -> String? {
    guard let index = words.firstIndex(of: name), words.index(after: index) < words.endIndex else { return nil }
    return words[words.index(after: index)]
}

func cancel() -> Never {
    print(recording("events/cancelled.jsonl").split(separator: "\n").map(String.init).last ?? "")
    finish(11)
}

func listen() {
    signal(SIGTERM, SIG_IGN)
    let asked = DispatchSource.makeSignalSource(signal: SIGTERM, queue: .global())
    asked.setEventHandler { cancel() }
    asked.resume()
    Thread.detachNewThread {
        withExtendedLifetime(asked) {
            while !FileHandle.standardInput.availableData.isEmpty {}
            cancel()
        }
    }
}

@MainActor func play(_ name: String, for install: Install, then done: @MainActor () -> Void) -> Never {
    listen()
    let lines = recording("events/\(name).jsonl").split(separator: "\n").map(String.init)
    for line in lines {
        if line.hasPrefix(#"{"event":"done""#) { done() }
        print(install.fits(line))
        Thread.sleep(forTimeInterval: line.contains("bytes") ? 0.3 : 0.1)
    }
    finish(lines.last?.contains(#""event":"done""#) == true ? 0 : 1)
}

@MainActor func change(_ name: String, _ update: (inout Install) -> Void) {
    if let index = installs.firstIndex(where: { $0.name == name }) { update(&installs[index]) }
    save()
}

let allowsServers = CommandLine.arguments.contains("--local-servers")
let name = option("--instance") ?? words.last { !$0.hasPrefix("-") && Int($0) == nil } ?? "local"
let install = installs.first { $0.name == name } ?? Install(name: name, port: option("--port").flatMap(Int.init) ?? 8080)

switch (words.first, words.dropFirst().first) {
case ("local", "check"):
    print(recording("looking/check-running.json"))
case ("local", "list"):
    let entries = installs.map { one in
        #"{"name":"\#(one.name)","state":"\#(one.running ? "running" : "stopped")","url":"http://localhost:\#(one.port)","port":\#(one.port),"version":"1.4.0","update":null,"local_servers":"\#(one.servers == true ? "on" : "off")"}"#
    }
    print("{\"installs\":[\(entries.joined(separator: ","))]}")
case ("local", "remove"):
    play("remove", for: install) {
        installs.removeAll { $0.name == name }
        save()
    }
case ("local", "servers"):
    play("second-start", for: install) { change(name) { $0.servers = words.contains("on") } }
case ("up", _):
    let new = !installs.contains { $0.name == name }
    play(new ? "first-install" : "second-start", for: install) {
        if new { installs.append(install) }
        change(name) {
            $0.running = true
            if new { $0.servers = allowsServers }
        }
    }
case ("down", _):
    play("down", for: install) { change(name) { $0.running = false } }
case ("restart", _):
    play("second-start", for: install) { change(name) { $0.running = true } }
case ("update", _):
    play("update", for: install) { change(name) { $0.running = true } }
case ("logs", _):
    for number in 1...200 {
        print(#"{"service":"\#(["gateway", "postgres", "clickhouse"][number % 3])","line":"2026-12-27T18:00:00.000000000Z line \#(number)"}"#)
    }
    while true { Thread.sleep(forTimeInterval: 60) }
default:
    finish(2)
}
finish(0)
