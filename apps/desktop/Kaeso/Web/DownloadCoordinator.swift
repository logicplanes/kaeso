import AppKit
import WebKit

@MainActor
final class DownloadCoordinator: NSObject, WKDownloadDelegate {
    private var destinations: [ObjectIdentifier: URL] = [:]

    func download(_ download: WKDownload, decideDestinationUsing response: URLResponse, suggestedFilename: String) async -> URL? {
        let folder = FileManager.default.urls(for: .downloadsDirectory, in: .userDomainMask).first ?? FileManager.default.temporaryDirectory
        let url = Self.freeName(for: suggestedFilename.isEmpty ? "download" : suggestedFilename, in: folder)
        destinations[ObjectIdentifier(download)] = url
        DownloadProgress.shared.start(download, at: url)
        return url
    }

    func downloadDidFinish(_ download: WKDownload) {
        DownloadProgress.shared.finish(download)
        guard let url = destinations.removeValue(forKey: ObjectIdentifier(download)) else { return }
        // Finder bounces the Downloads stack in the Dock on this notification, as it does for Safari's downloads.
        DistributedNotificationCenter.default().post(name: Notification.Name("com.apple.DownloadFileFinished"), object: url.path)
        if !NSApp.isActive { NSApp.requestUserAttention(.informationalRequest) }
    }

    func download(_ download: WKDownload, didFailWithError error: Error, resumeData: Data?) {
        DownloadProgress.shared.finish(download)
        destinations.removeValue(forKey: ObjectIdentifier(download))
        guard !DownloadFailure.isCancellation(error) else { return }
        let alert = NSAlert()
        alert.messageText = String(localized: "The download didn’t finish")
        alert.informativeText = error.localizedDescription
        if let window = download.webView?.window ?? NSApp.keyWindow, window.isVisible {
            alert.beginSheetModal(for: window)
        } else {
            alert.runModal()
        }
    }

    static func freeName(for name: String, in folder: URL, exists: (URL) -> Bool = { FileManager.default.fileExists(atPath: $0.path) }) -> URL {
        let safe = name.replacingOccurrences(of: "/", with: "-").replacingOccurrences(of: ":", with: "-")
        let first = folder.appending(path: safe)
        guard exists(first) else { return first }
        let base = (safe as NSString).deletingPathExtension
        let ext = (safe as NSString).pathExtension
        for n in 2...999 {
            let candidate = folder.appending(path: ext.isEmpty ? "\(base) \(n)" : "\(base) \(n).\(ext)")
            if !exists(candidate) { return candidate }
        }
        return folder.appending(path: "\(UUID().uuidString)-\(safe)")
    }
}

enum DownloadFailure {
    // Cancelling from Finder's progress or the page itself isn't a failure to report.
    static func isCancellation(_ error: Error) -> Bool {
        let error = error as NSError
        return error.domain == NSURLErrorDomain && error.code == NSURLErrorCancelled
    }
}

@MainActor
final class DownloadProgress {
    static let shared = DownloadProgress()

    private struct Transfer {
        weak var download: WKDownload?
        let file: Progress
    }

    private var transfers: [ObjectIdentifier: Transfer] = [:]
    private var ticker: Task<Void, Never>?
    private let tile = DockProgressView()

    var isDownloading: Bool { !transfers.isEmpty }

    func start(_ download: WKDownload, at url: URL) {
        let file = Progress(parent: nil, userInfo: [.fileURLKey: url])
        file.kind = .file
        file.fileOperationKind = .downloading
        file.isCancellable = true
        file.cancellationHandler = { [weak download] in
            Task { @MainActor in _ = await download?.cancel() }
        }
        file.totalUnitCount = max(1, download.progress.totalUnitCount)
        file.publish()
        transfers[ObjectIdentifier(download)] = Transfer(download: download, file: file)
        if ticker == nil {
            ticker = Task { [weak self] in
                while !Task.isCancelled {
                    self?.update()
                    try? await Task.sleep(for: .milliseconds(400))
                }
            }
        }
        update()
    }

    func finish(_ download: WKDownload) {
        guard let transfer = transfers.removeValue(forKey: ObjectIdentifier(download)) else { return }
        transfer.file.completedUnitCount = transfer.file.totalUnitCount
        transfer.file.unpublish()
        if transfers.isEmpty {
            ticker?.cancel()
            ticker = nil
        }
        update()
    }

    nonisolated static func fraction(of parts: [(completed: Int64, total: Int64)]) -> Double? {
        let known = parts.filter { $0.total > 0 }
        guard !known.isEmpty else { return nil }
        let completed = known.reduce(Int64(0)) { $0 + min($1.completed, $1.total) }
        let total = known.reduce(Int64(0)) { $0 + $1.total }
        return Double(completed) / Double(total)
    }

    private func update() {
        var parts: [(completed: Int64, total: Int64)] = []
        for transfer in transfers.values {
            guard let progress = transfer.download?.progress else { continue }
            if progress.totalUnitCount > 0 { transfer.file.totalUnitCount = progress.totalUnitCount }
            transfer.file.completedUnitCount = progress.completedUnitCount
            parts.append((progress.completedUnitCount, progress.totalUnitCount))
        }
        let dock = NSApp.dockTile
        if transfers.isEmpty {
            if dock.contentView != nil {
                dock.contentView = nil
                dock.badgeLabel = nil
                dock.display()
            }
            return
        }
        tile.fraction = Self.fraction(of: parts)
        if dock.contentView !== tile { dock.contentView = tile }
        dock.badgeLabel = transfers.count > 1 ? NumberFormatter.localizedString(from: NSNumber(value: transfers.count), number: .none) : nil
        dock.display()
    }
}

@MainActor
private final class DockProgressView: NSView {
    var fraction: Double? { didSet { needsDisplay = true } }

    override func draw(_ dirtyRect: NSRect) {
        NSApp.applicationIconImage?.draw(in: bounds)
        let track = NSRect(x: bounds.width * 0.14, y: bounds.height * 0.1, width: bounds.width * 0.72, height: max(6, bounds.height * 0.085))
        let radius = track.height / 2
        NSColor.black.withAlphaComponent(0.55).setFill()
        NSBezierPath(roundedRect: track, xRadius: radius, yRadius: radius).fill()
        let inner = track.insetBy(dx: 1.5, dy: 1.5)
        let share = fraction ?? 0.1
        let fill = NSRect(x: inner.minX, y: inner.minY, width: max(inner.height, inner.width * share), height: inner.height)
        NSColor.white.setFill()
        NSBezierPath(roundedRect: fill, xRadius: inner.height / 2, yRadius: inner.height / 2).fill()
    }
}
