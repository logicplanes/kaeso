import WebKit

extension InstancePage {
    // WebKit runs the shell script at the start of every document with the values it was given. It's replaced whenever the
    // window's geometry or look changes, or a reload would paint the console with the values of when the page was made.
    func refreshShellScript(geometry: ShellGeometry, appearance: ShellAppearance) {
        let controller = webView.configuration.userContentController
        controller.removeAllUserScripts()
        controller.addUserScript(
            WKUserScript(source: ShellScript.source(geometry: geometry, appearance: appearance), injectionTime: .atDocumentStart, forMainFrameOnly: true)
        )
    }
}
