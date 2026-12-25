import WebKit

extension InstancePage {
    // WebKit runs the shell script at the start of every document with the values it was given. It's replaced whenever one of
    // them changes, or a reload would paint the console with the values of when the page was made.
    func refreshShellScript(geometry: ShellGeometry, appearance: ShellAppearance, updates: ShellUpdates?, active: Bool) {
        let controller = webView.configuration.userContentController
        controller.removeAllUserScripts()
        controller.addUserScript(
            WKUserScript(source: ShellScript.source(geometry: geometry, appearance: appearance, updates: updates, instance: instance.url, active: active), injectionTime: .atDocumentStart, forMainFrameOnly: true)
        )
    }
}
