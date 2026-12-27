import Foundation

// Plays the part of the `kaeso` command in Debug builds: the same calls, the same stream, and no Docker. Installs live in one
// file in the settings folder. scripts/package.sh puts the real command in its place.

setvbuf(stdout, nil, _IOLBF, 0)

struct Book: Codable {
    struct Install: Codable {
        var name: String
        var port: Int
        var running: Bool
    }

    var installs: [Install] = []

    static var file: URL {
        let folder = ProcessInfo.processInfo.environment["KAESO_CONFIG_DIR"].map { URL(filePath: $0) }
            ?? URL.temporaryDirectory.appending(path: "kaeso-stand-in")
        try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        return folder.appending(path: "stand-in.json")
    }

    static func read() -> Book {
        (try? JSONDecoder().decode(Book.self, from: Data(contentsOf: file))) ?? Book()
    }

    func write() { try? JSONEncoder().encode(self).write(to: Self.file, options: .atomic) }

    func json(_ install: Install) -> [String: Any] {
        [
            "name": install.name, "state": install.running ? "running" : "stopped", "url": "http://localhost:\(install.port)", "port": install.port,
            "version": "0.12.0", "project": "kaeso-\(install.name)", "updater": false, "update": NSNull(),
        ]
    }
}

func say(_ object: [String: Any]) {
    let data = try! JSONSerialization.data(withJSONObject: object, options: [.sortedKeys, .withoutEscapingSlashes])
    print(String(decoding: data, as: UTF8.self))
}

func finish(_ code: Int32) -> Never {
    fflush(stdout)
    exit(code)
}

func fail(_ reason: String, _ message: String, details: [String: Any] = [:], code: Int32 = 1) -> Never {
    say(["event": "failed", "error": ["code": code == 11 ? "cancelled" : "failed", "message": message, "reason": reason, "details": details]])
    finish(code)
}

let words = CommandLine.arguments.dropFirst().filter { !["--json", "--events", "--no-open", "--yes"].contains($0) }
let events = CommandLine.arguments.contains("--events")

func option(_ name: String) -> String? {
    guard let index = words.firstIndex(of: name), words.index(after: index) < words.endIndex else { return nil }
    return words[words.index(after: index)]
}

if events {
    signal(SIGTERM, SIG_IGN)
    let asked = DispatchSource.makeSignalSource(signal: SIGTERM, queue: .global())
    asked.setEventHandler { fail("cancelled", "Stopped.", code: 11) }
    asked.resume()
    Thread.detachNewThread {
        withExtendedLifetime(asked) {
            while !FileHandle.standardInput.availableData.isEmpty {}
            fail("cancelled", "Stopped.", code: 11)
        }
    }
}

func play(_ steps: [String], name: String, change: (inout Book) -> [String: Any]) -> Never {
    let pause = Double(ProcessInfo.processInfo.environment["KAESO_STAND_IN_PAUSE"] ?? "") ?? 0.25
    say(["event": "hello", "protocol": 1, "version": "0.12.0", "steps": steps])
    for step in steps {
        say(["event": "step", "step": step, "state": "running"])
        if step == "images" {
            let total = 1_610_612_736
            for part in 1...16 {
                Thread.sleep(forTimeInterval: pause)
                say(["event": "step", "step": step, "state": "running", "done": total / 16 * part, "total": total, "unit": "bytes"])
            }
        }
        Thread.sleep(forTimeInterval: pause * 2)
        say(["event": "step", "step": step, "state": "done"])
    }
    var book = Book.read()
    let data = change(&book)
    book.write()
    say(["event": "done", "data": data])
    finish(0)
}

let command = words.first ?? ""
switch (command, words.dropFirst().first) {
case ("local", "check"):
    say([
        "docker": ["state": "running", "engine": "docker_desktop", "version": "29.1.3", "compose": "5.0.1", "memory": 8_589_934_592, "free": 64_424_509_440],
        "found": [["engine": "docker_desktop", "running": true]], "problems": [], "port": 8080,
    ])
case ("local", "list"):
    let book = Book.read()
    say(["installs": book.installs.map(book.json)])
case ("local", "remove"):
    let name = words.dropFirst(2).first ?? ""
    play(["docker", "delete"], name: name) { book in
        let gone = book.installs.first { $0.name == name }
        book.installs.removeAll { $0.name == name }
        return ["removed": gone.map(book.json) ?? [:]]
    }
case ("up", let name?):
    let new = !Book.read().installs.contains { $0.name == name }
    play(new ? ["docker", "release", "images", "databases", "gateway", "answer"] : ["docker", "databases", "gateway", "answer"], name: name) { book in
        if new { book.installs.append(.init(name: name, port: option("--port").flatMap(Int.init) ?? 8080, running: true)) }
        let index = book.installs.firstIndex { $0.name == name }!
        book.installs[index].running = true
        var data = book.json(book.installs[index])
        data["created"] = new
        data["setup_url"] = new ? "http://localhost:\(book.installs[index].port)/setup#token=example" : NSNull()
        return data
    }
case ("down", _):
    let name = option("--instance") ?? ""
    play(["stop"], name: name) { book in
        guard let index = book.installs.firstIndex(where: { $0.name == name }) else { return [:] }
        book.installs[index].running = false
        return book.json(book.installs[index])
    }
case ("restart", _), ("update", _):
    let name = option("--instance") ?? ""
    play(["databases", "gateway", "answer"], name: name) { book in
        book.installs.first { $0.name == name }.map(book.json) ?? [:]
    }
case ("logs", _):
    for number in 1...(Int(option("--tail") ?? "") ?? 100) {
        say(["service": ["gateway", "postgres", "clickhouse"][number % 3], "line": "2026-12-27T18:00:00.000Z line \(number)"])
    }
    if words.contains("--follow") { while true { Thread.sleep(forTimeInterval: 60) } }
default:
    fail("usage", "Unknown call.", code: 2)
}
finish(0)
