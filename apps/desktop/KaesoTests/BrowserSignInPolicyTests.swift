import XCTest
@testable import Kaeso

final class BrowserSignInPolicyTests: XCTestCase {
    private let instance = URL(string: "https://kaeso.example.com")!
    private let identityProvider = URL(string: "https://idp.example.com/authorize?state=abc")!
    private let signIn = URL(string: "https://kaeso.example.com/sign-in?next=%2Forgs")!

    private func decide(
        to url: URL?,
        from page: URL?,
        mainFrame: Bool = true,
        clicked: Bool = false,
        handoff: Bool
    ) -> NavigationDecision {
        NavigationPolicy.navigation(to: url, from: page, instance: instance, isMainFrame: mainFrame, clickedLink: clicked, appHandoff: handoff)
    }

    func testASignInPageLeavingForItsIdentityProviderSignsInThroughTheBrowserWhenTheInstallHandsOff() {
        XCTAssertEqual(decide(to: identityProvider, from: signIn, handoff: true), .signInInBrowser)
    }

    func testAnInstallWithoutTheHandoffKeepsTheIdentityProviderInTheApp() {
        XCTAssertEqual(decide(to: identityProvider, from: signIn, handoff: false), .allow)
    }

    func testEverySignInRouteCounts() {
        let pages = [
            "https://kaeso.example.com/sign-in",
            "https://kaeso.example.com/sign-in/app-callback",
            "https://kaeso.example.com/sign-up",
            "https://kaeso.example.com/invite?token=abc",
            "https://kaeso.example.com/auth/magic-link",
            "https://kaeso.example.com/platform/v1/auth/oidc/callback",
        ]
        for page in pages {
            XCTAssertEqual(decide(to: identityProvider, from: URL(string: page), handoff: true), .signInInBrowser, page)
        }
    }

    func testOtherPagesOfTheConsoleKeepTodaysBehavior() {
        let pages = [
            "https://kaeso.example.com/",
            "https://kaeso.example.com/orgs/northwind",
            "https://kaeso.example.com/sign-inside",
            "https://kaeso.example.com/settings/sign-in",
            "https://kaeso.example.com/authorize",
        ]
        for page in pages {
            XCTAssertEqual(decide(to: identityProvider, from: URL(string: page), handoff: true), .allow, page)
        }
        XCTAssertEqual(decide(to: identityProvider, from: nil, handoff: true), .allow)
    }

    func testASignInPathOnAnotherSiteIsNotTheInstancesSignIn() {
        XCTAssertEqual(decide(to: identityProvider, from: URL(string: "https://idp.example.com/sign-in"), handoff: true), .allow)
        XCTAssertEqual(decide(to: identityProvider, from: URL(string: "http://kaeso.example.com/sign-in"), handoff: true), .allow)
    }

    func testALinkThePersonClicksOnTheSignInPageStillOpensInTheirBrowser() {
        let privacy = URL(string: "https://example.com/privacy")
        XCTAssertEqual(decide(to: privacy, from: signIn, clicked: true, handoff: true), .openExternally)
        XCTAssertEqual(decide(to: privacy, from: signIn, clicked: true, handoff: false), .openExternally)
    }

    func testFramesAndTheInstancesOwnPagesStay() {
        XCTAssertEqual(decide(to: identityProvider, from: signIn, mainFrame: false, handoff: true), .allow)
        XCTAssertEqual(decide(to: URL(string: "https://kaeso.example.com/orgs"), from: signIn, handoff: true), .allow)
        XCTAssertEqual(decide(to: URL(string: "about:blank"), from: signIn, handoff: true), .allow)
    }

    func testOtherSchemesOpenOutsideTheApp() {
        XCTAssertEqual(decide(to: URL(string: "mailto:owner@example.com"), from: signIn, handoff: true), .openExternally)
    }

    func testTheInstallIsAskedOnlyWhenASignInPageLeavesForAnotherSite() {
        XCTAssertTrue(NavigationPolicy.leavesSignIn(to: identityProvider, from: signIn, instance: instance, isMainFrame: true, clickedLink: false))
        XCTAssertFalse(NavigationPolicy.leavesSignIn(to: identityProvider, from: signIn, instance: instance, isMainFrame: true, clickedLink: true))
        XCTAssertFalse(NavigationPolicy.leavesSignIn(to: identityProvider, from: signIn, instance: instance, isMainFrame: false, clickedLink: false))
        XCTAssertFalse(NavigationPolicy.leavesSignIn(to: signIn, from: signIn, instance: instance, isMainFrame: true, clickedLink: false))
        XCTAssertFalse(NavigationPolicy.leavesSignIn(to: identityProvider, from: URL(string: "https://kaeso.example.com/orgs"), instance: instance, isMainFrame: true, clickedLink: false))
    }
}
