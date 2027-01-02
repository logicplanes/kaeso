import AppKit

enum Arguments {
    // A name never starts with a hyphen and a port is a number, so nothing the app sends can become an option.
    static func of(_ request: HelperRequest) -> [String]? {
        switch request {
        case .check: ["--json", "local", "check"]
        case .list: ["--json", "local", "list"]
        // Without --no-use an install that is new to the list would become the one `kaeso` in a terminal works with.
        case .up(let name, let port, let localServers):
            events + ["up", name.text, "--no-open", "--no-use"] + (port.map { ["--port", String($0.number)] } ?? []) + (localServers ? ["--local-servers"] : [])
        case .down(let name): events + ["down", "--instance", name.text]
        case .restart(let name): events + ["restart", "--instance", name.text]
        case .update(let name, let stepsByHandDone): events + ["update", "--instance", name.text] + (stepsByHandDone ? ["--yes"] : [])
        case .localServers(let name, let on): events + ["local", "servers", on ? "on" : "off", "--instance", name.text]
        case .remove(let name): events + ["local", "remove", name.text, "--yes"]
        case .logs(let name): ["--json", "logs", "--instance", name.text, "--follow", "--timestamps", "--tail", "10000"]
        case .reveal: nil
        }
    }

    private static let events = ["--json", "--events"]
}

enum Installs {
    static func reveal(_ name: InstallName) -> Bool {
        let folder = Command.settings.appending(path: "local").appending(path: name.text)
        guard FileManager.default.fileExists(atPath: folder.path) else { return false }
        NSWorkspace.shared.activateFileViewerSelecting([folder])
        return true
    }
}
