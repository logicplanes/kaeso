import Foundation

// What somebody sends along when they ask about a failure: what the app was doing, on what, and what the command said. It stays in
// English, whoever reads it.
enum LocalReport {
    static func text(_ trouble: LocalTrouble, check: DockerCheck?, version: String?) -> String {
        let system = ProcessInfo.processInfo.operatingSystemVersion
        let app = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? ""
        let docker = check.map { check in
            [check.docker.engine ?? check.docker.state.rawValue, check.docker.version, check.docker.compose.map { "Compose \($0)" }].compactMap { $0 }.joined(separator: ", ")
        }
        return [
            "Kaeso for Mac \(app), macOS \(system.majorVersion).\(system.minorVersion).\(system.patchVersion)",
            version.map { "Installed: \($0)" },
            docker.map { "Docker: \($0)" },
            "During: \(trouble.kind)" + (trouble.step.map { ", \($0.rawValue)" } ?? ""),
            trouble.failure.name.map { "Reason: \($0)" },
            trouble.failure.said,
        ].compactMap { $0 }.map(plain).joined(separator: "\n")
    }

    // The command says neither, but its hints can quote other programs, and this text goes to strangers.
    private static func plain(_ text: String) -> String {
        text.replacing(#/\/Users\/[^\/\s"']+/#, with: "~").replacing(#/token=[^\s"'&]+/#, with: "token=…")
    }
}
