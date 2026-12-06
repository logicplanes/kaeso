import Foundation

enum NavigationDecision: Equatable, Sendable {
    case allow
    case openExternally
}

enum NewWindowDecision: Equatable, Sendable {
    case openInApp
    case openExternally
}

enum NavigationPolicy {
    private static let pageSchemes: Set<String> = ["about", "blob", "data", "javascript"]

    // The instance's own pages stay in the window, and so do the redirects of a single sign-on, which leave its origin and come back.
    // A link the person clicks to another site opens in their browser.
    static func navigation(to url: URL?, instance: URL, isMainFrame: Bool, clickedLink: Bool) -> NavigationDecision {
        guard let url, let scheme = url.scheme?.lowercased() else { return .allow }
        if pageSchemes.contains(scheme) { return .allow }
        guard scheme == "http" || scheme == "https" else { return .openExternally }
        if InstanceAddress.sameOrigin(url, instance) || !isMainFrame { return .allow }
        return clickedLink ? .openExternally : .allow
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
