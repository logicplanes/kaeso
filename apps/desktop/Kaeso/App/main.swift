import AppKit

// Hosted unit tests run inside the app; without the delegate they never open windows or touch the saved instances.
let hostedTests = ProcessInfo.processInfo.environment["XCTestConfigurationFilePath"] != nil

MainActor.assumeIsolated {
    let delegate = hostedTests ? nil : AppDelegate()
    let app = NSApplication.shared
    app.delegate = delegate
    app.setActivationPolicy(hostedTests ? .prohibited : .regular)
    withExtendedLifetime(delegate) { app.run() }
}
