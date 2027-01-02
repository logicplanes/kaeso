import AppKit

extension InstallName {
    var title: String { InstanceAddress.title(of: text) }
}

extension LocalStep {
    // The same words before, while and after a step runs; the mark in front says which.
    var title: String {
        switch self {
        case .docker: String(localized: "Start Docker")
        case .release: String(localized: "Find the newest version")
        case .images: String(localized: "Download Kaeso")
        case .settings: String(localized: "Check the settings")
        case .databases: String(localized: "Start the databases")
        case .gateway: String(localized: "Start the gateway")
        case .answer: String(localized: "Check that Kaeso answers")
        case .stop: String(localized: "Stop Kaeso")
        case .delete: String(localized: "Delete Kaeso and its data")
        }
    }

    // A single line for a start that needs no list.
    var doing: String {
        switch self {
        case .docker: String(localized: "Looking for Docker…")
        case .release: String(localized: "Looking for the newest version…")
        case .images: String(localized: "Downloading Kaeso…")
        case .settings: String(localized: "Checking the settings…")
        case .databases: String(localized: "Starting the databases…")
        case .gateway: String(localized: "Starting the gateway…")
        case .answer: String(localized: "Checking that Kaeso answers…")
        case .stop: String(localized: "Stopping…")
        case .delete: String(localized: "Deleting…")
        }
    }
}

extension LocalWork.StepState {
    var word: String {
        switch self {
        case .waiting: String(localized: "Waiting")
        case .running: String(localized: "In progress")
        case .done: String(localized: "Done")
        }
    }
}

extension LocalAmount {
    var text: String {
        switch unit {
        case .bytes: String(localized: "\(Self.size(done)) of \(Self.size(total))")
        case .images: String(localized: "Part \(min(done + 1, total)) of \(total)")
        }
    }

    // Whole megabytes, since a decimal that changes four times a second only flickers.
    static func size(_ bytes: Int64) -> String {
        let value = Double(bytes)
        guard value >= 999_500_000 else { return "\((value / 1_000_000).formatted(.number.precision(.fractionLength(0)).locale(.app))) MB" }
        return "\((value / 1_000_000_000).formatted(.number.precision(.fractionLength(0...2)).locale(.app))) GB"
    }
}

extension RemainingTime.Guess {
    var text: String {
        switch self {
        case .underAMinute: String(localized: "less than a minute left")
        case .minutes(1): String(localized: "about a minute left")
        case .minutes(let minutes): String(localized: "about \(minutes) minutes left")
        case .overAnHour: String(localized: "over an hour left")
        }
    }
}

extension Locale {
    static var app: Locale { Locale(identifier: Bundle.main.preferredLocalizations.first ?? "en") }
}

extension LocalWork {
    var bar: Double? {
        guard step == .images, let amount, amount.unit == .bytes, !amount.isWhole else { return nil }
        return Double(amount.done) / Double(amount.total)
    }

    // For the Dock: the download, the one part with a size, empty before it and full after it. In whole percent, so the icon
    // isn't drawn anew for every line of the command.
    var dock: DockTile.Load? {
        guard isWaitedFor else { return nil }
        let images = lines.first { $0.step == .images }?.state ?? .waiting
        let fraction = images == .waiting ? 0 : images == .done || amount?.isWhole == true ? 1 : bar ?? 0
        return DockTile.Load(fraction: (fraction * 100).rounded(.down) / 100)
    }

    // Once everything is here Docker still unpacks it, which can take as long; the numbers would stand still.
    var detail: String? {
        if cancelling { return String(localized: "Stopping…") }
        if isStartingDocker { return engine?.name }
        guard step == .images, let amount else { return nil }
        return amount.unit == .bytes && amount.isWhole ? String(localized: "Unpacking…") : amount.text
    }

    var line: String {
        if cancelling { return String(localized: "Stopping…") }
        if isStartingDocker, let engine { return String(localized: "\(engine.name) is starting. That can take a minute.") }
        return step?.doing ?? String(localized: "Getting ready…")
    }

    // In place of what its page says otherwise, once it is so.
    var serversNotice: String? {
        serversStayApart && !cancelling ? String(localized: "Servers on this Mac stay out of reach for now.\nYou can allow them later in the Instance menu.") : nil
    }
}
