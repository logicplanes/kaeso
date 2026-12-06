import Foundation

enum NavigationDecision: Equatable, Sendable {
    case allow
    case openExternally
    case signInInBrowser
}

enum NewWindowDecision: Equatable, Sendable {
    case openInApp
    case openExternally
}

enum NavigationPolicy {
    private static let pageSchemes: Set<String> = ["about", "blob", "data", "javascript"]
    private static let signInPaths = ["/sign-in", "/sign-up", "/invite", "/auth", "/platform/v1/auth"]

    // The instance's own pages stay in the window, and so do the redirects of a single sign-on, which leave its origin and come back.
    // A link the person clicks to another site opens in their browser. On an install that hands sessions to the app, a sign-in page
    // leaving for its identity provider signs in through the browser instead, where passkeys and the provider's own checks work.
    static func navigation(to url: URL?, from page: URL? = nil, instance: URL, isMainFrame: Bool, clickedLink: Bool, appHandoff: Bool = false) -> NavigationDecision {
        guard let url, let scheme = url.scheme?.lowercased() else { return .allow }
        if pageSchemes.contains(scheme) { return .allow }
        guard scheme == "http" || scheme == "https" else { return .openExternally }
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

    // A page the console opens itself, empty at first for a provider's or an MCP server's sign-in, stays in the app so it can
    // report back; a link to another site the person clicks opens in their browser.
    static func newWindow(for url: URL?, instance: URL, clickedLink: Bool) -> NewWindowDecision {
        guard let url, let scheme = url.scheme?.lowercased(), !url.absoluteString.isEmpty else { return .openInApp }
        if pageSchemes.contains(scheme) { return .openInApp }
        guard scheme == "http" || scheme == "https" else { return .openExternally }
        if InstanceAddress.sameOrigin(url, instance) { return .openInApp }
        return clickedLink ? .openExternally : .openInApp
    }
}
