import Foundation

enum NavigationDecision: Equatable, Sendable {
    case allow
    case openExternally
    case askBeforeOpening
    case signInInBrowser
}

enum NewWindowDecision: Equatable, Sendable {
    case openInApp
    case openExternally
    case askBeforeOpening
}

enum NavigationPolicy {
    private static let pageSchemes: Set<String> = ["about", "blob", "data", "javascript"]
    // A page can navigate without a click, so another app's address would otherwise open by itself: a file, a share or any
    // installed app. Mail and the app's own sign-in callback open as before; every other app waits for the person's yes.
    private static let schemesOpenedWithoutAsking: Set<String> = ["mailto", "kaeso"]

    static func opensWithoutAsking(_ scheme: String) -> Bool { schemesOpenedWithoutAsking.contains(scheme.lowercased()) }
    private static let signInPaths = ["/sign-in", "/sign-up", "/invite", "/auth", "/platform/v1/auth"]

    // The instance's own pages stay in the window, and so do the redirects of a single sign-on, which leave its origin and come back.
    // A link the person clicks to another site opens in their browser. On an install that hands sessions to the app, a sign-in page
    // leaving for its identity provider signs in through the browser instead, where passkeys and the provider's own checks work.
    static func navigation(to url: URL?, from page: URL? = nil, instance: URL, isMainFrame: Bool, clickedLink: Bool, appHandoff: Bool = false) -> NavigationDecision {
        guard let url, let scheme = url.scheme?.lowercased() else { return .allow }
        if pageSchemes.contains(scheme) { return .allow }
        guard scheme == "http" || scheme == "https" else { return opensWithoutAsking(scheme) ? .openExternally : .askBeforeOpening }
        if InstanceAddress.sameOrigin(url, instance) || !isMainFrame { return .allow }
        if clickedLink { return .openExternally }
        return appHandoff && isSignInPage(page, instance: instance) ? .signInInBrowser : .allow
    }

    static func leavesSignIn(to url: URL?, from page: URL?, instance: URL, isMainFrame: Bool, clickedLink: Bool) -> Bool {
        navigation(to: url, from: page, instance: instance, isMainFrame: isMainFrame, clickedLink: clickedLink, appHandoff: true) == .signInInBrowser
    }

    static func isSignInPage(_ page: URL?, instance: URL) -> Bool {
        guard let page, InstanceAddress.sameOrigin(page, instance) else { return false }
        let path = page.path(percentEncoded: false)
        return signInPaths.contains { path == $0 || path.hasPrefix($0 + "/") }
    }

    // A popup shows another site's sign-in, so it keeps every web address and page scheme; other apps' addresses follow the
    // same rule as the console's page.
    static func popupNavigation(to url: URL?) -> NavigationDecision {
        guard let url, let scheme = url.scheme?.lowercased() else { return .allow }
        if pageSchemes.contains(scheme) || scheme == "http" || scheme == "https" { return .allow }
        return opensWithoutAsking(scheme) ? .openExternally : .askBeforeOpening
    }

    // A page the console opens itself, empty at first for a provider's or an MCP server's sign-in, stays in the app so it can
    // report back; a link to another site the person clicks opens in their browser.
    static func newWindow(for url: URL?, instance: URL, clickedLink: Bool) -> NewWindowDecision {
        guard let url, let scheme = url.scheme?.lowercased(), !url.absoluteString.isEmpty else { return .openInApp }
        if pageSchemes.contains(scheme) { return .openInApp }
        guard scheme == "http" || scheme == "https" else { return opensWithoutAsking(scheme) ? .openExternally : .askBeforeOpening }
        if InstanceAddress.sameOrigin(url, instance) { return .openInApp }
        return clickedLink ? .openExternally : .openInApp
    }
}
