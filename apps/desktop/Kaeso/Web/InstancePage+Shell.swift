import WebKit

extension InstancePage {
    // WebKit runs the shell script at the start of every document with the values it was given. It's replaced whenever one of
    // them changes, or a reload would paint the console with the values of when the page was made.
    func refreshShellScript(geometry: ShellGeometry, appearance: ShellAppearance, updates: ShellUpdates?, install: ShellInstall?, active: Bool, bare: Bool) {
        let controller = webView.configuration.userContentController
        controller.removeAllUserScripts()
        controller.addUserScript(
            WKUserScript(source: ShellScript.source(geometry: geometry, appearance: appearance, updates: updates, install: install, instance: instance.url, active: active, bare: bare), injectionTime: .atDocumentStart, forMainFrameOnly: true)
        )
    }

    // Without a movement the page's card is where it belongs at once. Answers once the page has painted it there.
    func follow(_ glide: CardGlide?, leaves: Bool, then painted: (@MainActor () -> Void)? = nil) {
        isAway = leaves
        let event = ShellScript.cardEvent(glide, leaves: leaves, zoom: webView.pageZoom, at: CACurrentMediaTime())
        guard let painted else { return webView.evaluateJavaScript(event) }
        webView.callAsyncJavaScript("\(event) await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)));", in: nil, in: .page) { _ in painted() }
    }
}
