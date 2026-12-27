import AppKit

// The logs of one install, as they come. Reading and laying out ten thousand lines stays quick because only text that is
// new is added, and TextKit lays out only what shows.
@MainActor
final class LogsWindowController: NSWindowController, NSWindowDelegate, NSToolbarDelegate, NSSearchFieldDelegate {
    // Every service sends its last ten thousand lines at first. Above the most, the oldest go in one block, not with every piece.
    private static let most = 20_000
    private static let kept = 15_000
    private let install: InstallName
    private let name: String
    private let run: LocalRun
    private let text = NSTextView(usingTextLayoutManager: false)
    private let scroll = NSScrollView()
    private let services = NSPopUpButton(frame: .zero, pullsDown: false)
    private let latest = NSButton()
    private let note = NSTextField(labelWithString: "")
    private var search = NSSearchToolbarItem(itemIdentifier: .logSearch)
    private var lines: [LogLine] = []
    private var follows = true
    private var reading: Task<Void, Never>?
    var closed: () -> Void = {}
    var pasteboard = NSPasteboard.general

    init(of name: String, install: InstallName, run: LocalRun) {
        self.install = install
        self.name = name
        self.run = run
        let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 880, height: 560), styleMask: [.titled, .closable, .miniaturizable, .resizable], backing: .buffered, defer: false)
        super.init(window: window)
        window.title = String(localized: "Logs of “\(name)”")
        window.contentMinSize = NSSize(width: 560, height: 320)
        window.tabbingMode = .disallowed
        window.isReleasedWhenClosed = false
        window.delegate = self
        window.contentView = content()
        window.toolbarStyle = .unified
        let toolbar = NSToolbar(identifier: "app.kaeso.logs")
        toolbar.delegate = self
        toolbar.displayMode = .iconOnly
        toolbar.allowsUserCustomization = false
        window.toolbar = toolbar
        window.center()
        services.target = self
        services.action = #selector(filterChanged(_:))
        services.setAccessibilityLabel(String(localized: "Service"))
        fillServices()
        showCount()
        reading = Task { [weak self] in await self?.read() }
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not used") }

    private func content() -> NSView {
        let root = NSView()
        text.isEditable = false
        text.isRichText = false
        text.usesFindBar = false
        text.drawsBackground = true
        text.backgroundColor = .textBackgroundColor
        text.textContainerInset = NSSize(width: 14, height: 12)
        text.layoutManager?.allowsNonContiguousLayout = true
        text.isVerticallyResizable = true
        text.autoresizingMask = [.width]
        text.textContainer?.widthTracksTextView = true
        text.maxSize = NSSize(width: CGFloat.greatestFiniteMagnitude, height: .greatestFiniteMagnitude)
        text.setAccessibilityLabel(String(localized: "Logs"))
        scroll.documentView = text
        scroll.hasVerticalScroller = true
        scroll.contentView.postsBoundsChangedNotifications = true
        NotificationCenter.default.addObserver(self, selector: #selector(scrolled(_:)), name: NSView.boundsDidChangeNotification, object: scroll.contentView)
        latest.title = String(localized: "Show Latest")
        latest.image = NSImage(resource: .chevronDown16)
        latest.imagePosition = .imageLeading
        latest.bezelStyle = .push
        latest.target = self
        latest.action = #selector(showLatest(_:))
        latest.isHidden = true
        note.textColor = .secondaryLabelColor
        note.font = .systemFont(ofSize: 13)
        for view in [scroll, latest, note] as [NSView] {
            view.translatesAutoresizingMaskIntoConstraints = false
            root.addSubview(view)
        }
        NSLayoutConstraint.activate([
            scroll.leadingAnchor.constraint(equalTo: root.leadingAnchor),
            scroll.trailingAnchor.constraint(equalTo: root.trailingAnchor),
            scroll.topAnchor.constraint(equalTo: root.topAnchor),
            scroll.bottomAnchor.constraint(equalTo: root.bottomAnchor),
            latest.centerXAnchor.constraint(equalTo: root.centerXAnchor),
            latest.bottomAnchor.constraint(equalTo: root.bottomAnchor, constant: -16),
            note.centerXAnchor.constraint(equalTo: root.centerXAnchor),
            note.centerYAnchor.constraint(equalTo: root.centerYAnchor),
        ])
        return root
    }

    private func read() async {
        do {
            for try await piece in run.output {
                guard await take(piece) else { return }
            }
        } catch {}
        hasEnded = true
        showCount()
    }

    // False once nobody reads them anymore.
    func take(_ piece: LocalPiece) async -> Bool {
        defer { piece.used() }
        let new = await Task.detached { piece.lines.split(separator: 0x0A).compactMap { LogLine(Data($0)) } }.value
        guard !Task.isCancelled else { return false }
        add(new)
        return true
    }

    private(set) var hasEnded = false

    func add(_ new: [LogLine]) {
        guard !new.isEmpty else { return }
        let known = Set(lines.lazy.map(\.service))
        lines += new
        if new.contains(where: { !known.contains($0.service) }) { fillServices() }
        append(new.filter(isShown))
        if lines.count > Self.most { dropOldest(lines.count - Self.kept) }
        showCount()
    }

    private var service: String? { services.selectedItem?.representedObject as? String }
    private var query: String { search.searchField.stringValue.trimmingCharacters(in: .whitespacesAndNewlines) }

    private func isShown(_ line: LogLine) -> Bool {
        (service == nil || line.service == service) && (query.isEmpty || line.raw.localizedCaseInsensitiveContains(query) || line.text.localizedCaseInsensitiveContains(query))
    }

    // The chosen one stays even when none of its lines is left: what shows must not change without anybody choosing it.
    private func fillServices() {
        let chosen = service
        services.removeAllItems()
        services.addItem(withTitle: String(localized: "All Services"))
        for name in Set(lines.map(\.service) + [chosen].compactMap(\.self)).subtracting([""]).sorted() {
            services.addItem(withTitle: name)
            services.lastItem?.representedObject = name
        }
        services.selectItem(at: max(0, services.indexOfItem(withRepresentedObject: chosen ?? "")))
        services.sizeToFit()
    }

    private func dropOldest(_ count: Int) {
        let length = lines.prefix(count).lazy.filter(isShown).reduce(0) { $0 + Self.words(of: $1).utf16.count }
        if let storage = text.textStorage { storage.deleteCharacters(in: NSRange(location: 0, length: min(length, storage.length))) }
        lines.removeFirst(count)
    }

    private func render() {
        text.textStorage?.setAttributedString(NSAttributedString())
        append(lines.filter(isShown))
    }

    private func append(_ shown: [LogLine]) {
        guard !shown.isEmpty, let storage = text.textStorage else { return }
        let all = NSMutableAttributedString()
        for line in shown { all.append(Self.drawn(line, marking: query)) }
        storage.append(all)
        if follows { text.scrollToEndOfDocument(nil) }
    }

    private static let font = NSFont.monospacedSystemFont(ofSize: 11.5, weight: .regular)
    private static let strong = NSFont.monospacedSystemFont(ofSize: 11.5, weight: .bold)
    private static let columns: NSParagraphStyle = {
        let style = NSMutableParagraphStyle()
        style.tabStops = [NSTextTab(textAlignment: .left, location: 72), NSTextTab(textAlignment: .left, location: 160)]
        style.headIndent = 160
        style.lineSpacing = 3
        return style
    }()

    private static func words(of line: LogLine) -> String { "\(line.time)\t\(line.service)\t\(line.text)\n" }

    private static func drawn(_ line: LogLine, marking query: String) -> NSAttributedString {
        let quiet: [NSAttributedString.Key: Any] = [.font: font, .foregroundColor: NSColor.secondaryLabelColor, .paragraphStyle: columns]
        var loud = quiet
        loud[.foregroundColor] = NSColor.labelColor
        let drawn = NSMutableAttributedString(string: "\(line.time)\t\(line.service)\t", attributes: quiet)
        drawn.append(NSAttributedString(string: line.text + "\n", attributes: loud))
        if line.level != .plain, let word = drawn.string.firstRange(of: /\b(WARN|WARNING|ERROR|FATAL|PANIC|CRITICAL)\b/) {
            let colour: NSColor = line.level == .error ? .systemRed : .systemOrange
            drawn.addAttributes([.font: strong, .foregroundColor: colour.blended(withFraction: 0.25, of: .textColor) ?? colour], range: NSRange(word, in: drawn.string))
        }
        if !query.isEmpty {
            var from = drawn.string.startIndex
            while let found = drawn.string.range(of: query, options: .caseInsensitive, range: from..<drawn.string.endIndex) {
                drawn.addAttribute(.backgroundColor, value: NSColor.findHighlightColor.withAlphaComponent(0.45), range: NSRange(found, in: drawn.string))
                from = found.upperBound
            }
        }
        return drawn
    }

    private func showCount() {
        let count = service == nil && query.isEmpty ? lines.count : lines.count(where: isShown)
        let words = String(localized: "\(count.formatted(.number.locale(.app))) lines")
        window?.subtitle = hasEnded ? String(localized: "\(words), ended") : words
        note.isHidden = count > 0
        note.stringValue = lines.isEmpty ? (hasEnded ? String(localized: "No logs. Start Kaeso to see some.") : String(localized: "Waiting for the first line…")) : String(localized: "No matching lines")
    }

    @objc private func filterChanged(_ sender: Any?) {
        follows = true
        render()
        showCount()
    }

    func controlTextDidChange(_ notification: Notification) { filterChanged(nil) }

    @objc private func scrolled(_ notification: Notification) {
        let visible = scroll.contentView.bounds
        follows = visible.maxY >= text.frame.height - 24
        latest.isHidden = follows
    }

    @objc private func showLatest(_ sender: Any?) {
        follows = true
        text.scrollToEndOfDocument(nil)
    }

    // What is selected, or everything that shows.
    @objc private func copyLines(_ sender: Any?) {
        let selected = text.selectedRange()
        let copied = selected.length > 0 ? (text.string as NSString).substring(with: selected) : text.string
        pasteboard.clearContents()
        pasteboard.setString(copied, forType: .string)
    }

    @objc private func saveLines(_ sender: Any?) {
        guard let window else { return }
        let panel = NSSavePanel()
        panel.allowedContentTypes = [.log]
        panel.nameFieldStringValue = "kaeso-\(install.text).log"
        let all = lines.filter(isShown).map { "\($0.service)  \($0.raw)" }.joined(separator: "\n") + "\n"
        panel.beginSheetModal(for: window) { answer in
            guard answer == .OK, let url = panel.url else { return }
            do { try Data(all.utf8).write(to: url, options: .atomic) } catch { NSAlert(error: error).beginSheetModal(for: window) }
        }
    }

    func windowWillClose(_ notification: Notification) {
        reading?.cancel()
        run.cancel()
        closed()
    }

    func toolbarDefaultItemIdentifiers(_ toolbar: NSToolbar) -> [NSToolbarItem.Identifier] { [.flexibleSpace, .logService, .logCopy, .logSave, .logSearch] }
    func toolbarAllowedItemIdentifiers(_ toolbar: NSToolbar) -> [NSToolbarItem.Identifier] { toolbarDefaultItemIdentifiers(toolbar) }

    func toolbar(_ toolbar: NSToolbar, itemForItemIdentifier identifier: NSToolbarItem.Identifier, willBeInsertedIntoToolbar flag: Bool) -> NSToolbarItem? {
        switch identifier {
        case .logService:
            let item = NSToolbarItem(itemIdentifier: identifier)
            item.view = services
            item.label = String(localized: "Service")
            return item
        case .logCopy: return button(identifier, .copy16, String(localized: "Copy"), #selector(copyLines(_:)))
        case .logSave: return button(identifier, .download16, String(localized: "Save…"), #selector(saveLines(_:)))
        case .logSearch:
            search.searchField.delegate = self
            search.preferredWidthForSearchField = 200
            search.searchField.placeholderString = String(localized: "Search Logs")
            return search
        default: return nil
        }
    }

    private func button(_ identifier: NSToolbarItem.Identifier, _ icon: ImageResource, _ label: String, _ action: Selector) -> NSToolbarItem {
        let item = NSToolbarItem(itemIdentifier: identifier)
        item.image = NSImage(resource: icon)
        item.label = label
        item.toolTip = label
        item.isBordered = true
        item.target = self
        item.action = action
        return item
    }
}

// The windows with the logs of each install, one for each.
@MainActor
final class LogWindows {
    private var open: [InstallName: LogsWindowController] = [:]
    private let host: LocalHost

    init(host: LocalHost) {
        self.host = host
    }

    // Logs end when their install stops, and only a new run of the command shows what came after.
    func window(of name: InstallName, called title: String) -> LogsWindowController {
        let old = open[name]
        if let old, !old.hasEnded { return old }
        let frame = old?.window?.frame
        old?.close()
        let new = LogsWindowController(of: title, install: name, run: host.logs(of: name))
        frame.map { new.window?.setFrame($0, display: false) }
        new.closed = { [weak self] in self?.open[name] = nil }
        open[name] = new
        return new
    }

    func close(_ name: InstallName) { open[name]?.close() }
}

private extension NSToolbarItem.Identifier {
    static let logService = Self("service")
    static let logCopy = Self("copy")
    static let logSave = Self("save")
    static let logSearch = Self("search")
}
