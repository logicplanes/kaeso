import AppKit

// Hosted unit tests run inside the app; without the delegate they never open windows or touch the saved instances.
let hostedTests = ProcessInfo.processInfo.environment["XCTestConfigurationFilePath"] != nil

MainActor.assumeIsolated {
    // The app comes first: building the delegate builds the updater, and NSApp is nil until NSApplication.shared runs.
    let app = NSApplication.shared
    // macOS 26 puts its own symbols beside standard commands; the app's menus keep to words.
    UserDefaults.standard.register(defaults: ["NSMenuEnableActionImages": false])
    let delegate = hostedTests ? nil : AppDelegate()
    app.delegate = delegate
    app.setActivationPolicy(hostedTests ? .prohibited : .regular)
    withExtendedLifetime(delegate) { app.run() }
}
