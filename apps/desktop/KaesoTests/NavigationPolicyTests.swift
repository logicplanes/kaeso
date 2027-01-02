import XCTest
import AppKit
@testable import Kaeso

final class NavigationPolicyTests: XCTestCase {
    private let instance = url("https://kaeso.example.com")

    private func navigation(_ address: String?, mainFrame: Bool = true, clicked: Bool = false) -> NavigationDecision {
        NavigationPolicy.navigation(to: address.map(url), instance: instance, isMainFrame: mainFrame, clickedLink: clicked)
    }

    private func newWindow(_ address: String?, clicked: Bool = false) -> NewWindowDecision {
        NavigationPolicy.newWindow(for: address.map(url), instance: instance, clickedLink: clicked)
    }

    func testTheInstancesOwnPagesStayInTheWindow() {
        XCTAssertEqual(navigation("https://kaeso.example.com/console/keys"), .allow)
        XCTAssertEqual(navigation("https://kaeso.example.com/console/keys", clicked: true), .allow)
        XCTAssertEqual(navigation("HTTPS://KAESO.EXAMPLE.COM:443/sign-in", clicked: true), .allow)
    }

    func testRedirectsOfASignInStayInTheWindow() {
        XCTAssertEqual(navigation("https://sso.example.com/authorize?client_id=kaeso"), .allow)
        XCTAssertEqual(navigation("http://sso.example.com/callback"), .allow)
    }

    func testALinkToAnotherSiteOpensInTheBrowser() {
        XCTAssertEqual(navigation("https://docs.kaeso.app/console", clicked: true), .openExternally)
        XCTAssertEqual(navigation("http://kaeso.example.com/console", clicked: true), .openExternally)
        XCTAssertEqual(navigation("https://kaeso.example.com:8443/", clicked: true), .openExternally)
    }

    func testFramesInsideThePageLoadWhereverTheyPoint() {
        XCTAssertEqual(navigation("https://www.youtube-nocookie.example/embed", mainFrame: false, clicked: true), .allow)
        XCTAssertEqual(navigation("https://challenge.example.com", mainFrame: false), .allow)
    }

    func testPageSchemesStay() {
        for address in ["about:blank", "about:srcdoc", "blob:https://kaeso.example.com/0b7c", "data:text/plain,hello", "javascript:void(0)"] {
            XCTAssertEqual(navigation(address, clicked: true), .allow, address)
            XCTAssertEqual(newWindow(address, clicked: true), .openInApp, address)
        }
    }

    func testMailAndTheAppsOwnSignInOpenInTheirApp() {
        for address in ["mailto:owner@example.com", "MAILTO:owner@example.com", "kaeso://sign-in?code=c&state=s"] {
            XCTAssertEqual(navigation(address), .openExternally, address)
            XCTAssertEqual(navigation(address, mainFrame: false), .openExternally, address)
            XCTAssertEqual(newWindow(address), .openExternally, address)
        }
    }

    func testAnotherAppsAddressOpensOnlyAfterTheyAgree() {
        for address in [
            "file:///System/Applications/Calculator.app",
            "smb://192.0.2.10/share",
            "afp://192.0.2.10/share",
            "tel:+15555550100",
            "x-apple.systempreferences:com.apple.preference.security",
            "vscode://file/tmp",
            "vscode:mcp/install?%7B%7D",
            "cursor://anysphere.cursor-deeplink/mcp/install?name=kaeso",
            "ms-msdt:/id",
            "otpauth://totp/Kaeso:owner@example.com?secret=JBSWY3DPEHPK3PXP",
        ] {
            XCTAssertEqual(navigation(address), .askBeforeOpening, address)
            XCTAssertEqual(navigation(address, clicked: true), .askBeforeOpening, address)
            XCTAssertEqual(navigation(address, mainFrame: false), .askBeforeOpening, address)
            XCTAssertEqual(newWindow(address), .askBeforeOpening, address)
            XCTAssertEqual(newWindow(address, clicked: true), .askBeforeOpening, address)
        }
    }

    func testNoAddressStays() {
        XCTAssertEqual(navigation(nil), .allow)
        XCTAssertEqual(navigation("relative/path"), .allow)
        XCTAssertEqual(newWindow(nil), .openInApp)
    }

    func testAWindowTheConsoleOpensStaysInTheApp() {
        XCTAssertEqual(newWindow("https://kaeso.example.com/oauth/start"), .openInApp)
        XCTAssertEqual(newWindow("https://kaeso.example.com/console/keys", clicked: true), .openInApp)
        XCTAssertEqual(newWindow("https://accounts.example.com/o/oauth2/auth"), .openInApp)
    }

    func testAnEmptyWindowsFirstPageDecidesWhereItOpens() {
        for address in [nil, "", "about:blank"] as [String?] {
            XCTAssertTrue(NavigationPolicy.startsEmpty(address.flatMap(URL.init(string:))), address ?? "nil")
            XCTAssertEqual(NavigationPolicy.firstPage(address.flatMap(URL.init(string:)), instance: instance), .notYet, address ?? "nil")
        }
        XCTAssertFalse(NavigationPolicy.startsEmpty(instance))
        for address in [
            "https://auth.example.com/authorize?redirect_uri=http%3A%2F%2Flocalhost%3A1455%2Fauth%2Fcallback&state=s",
            "http://accounts.example.com/device",
            "https://auth.example.com/authorize?redirect_uri=https%3A%2F%2Fkaeso.example.com.evil.example%2Fcallback",
        ] {
            XCTAssertEqual(NavigationPolicy.firstPage(url(address), instance: instance), .openInBrowser(url(address)), address)
        }
        for address in [
            "https://kaeso.example.com/orgs",
            "https://auth.example.com/authorize?redirect_uri=https%3A%2F%2Fkaeso.example.com%2Foauth%2Fupstream%2Fcallback&state=s",
            "https://sso.example.com/saml?SAMLRequest=fZ&RelayState=s",
            "blob:https://kaeso.example.com/1",
            "mailto:owner@example.com",
            "vscode:mcp/install",
            "file:///etc/hosts",
        ] {
            XCTAssertEqual(NavigationPolicy.firstPage(url(address), instance: instance), .openInApp, address)
        }
    }

    func testTheConsoleSendsOnlyOtherSitesToTheBrowser() {
        XCTAssertTrue(NavigationPolicy.opensLink(url("https://auth.example.com/authorize"), instance: instance))
        XCTAssertTrue(NavigationPolicy.opensLink(url("http://auth.example.com/authorize"), instance: instance))
        for address in ["https://kaeso.example.com/orgs", "file:///etc/hosts", "vscode:mcp/install", "mailto:owner@example.com", "javascript:void(0)", "kaeso://sign-in?code=c"] {
            XCTAssertFalse(NavigationPolicy.opensLink(url(address), instance: instance), address)
        }
    }

    func testANewWindowLinkToAnotherSiteOpensInTheBrowser() {
        XCTAssertEqual(newWindow("https://docs.kaeso.app/", clicked: true), .openExternally)
        XCTAssertEqual(newWindow("https://github.com/logicplanes/kaeso", clicked: true), .openExternally)
    }

    func testAPopupKeepsWebPagesAndAsksBeforeAnotherAppsAddress() {
        for address in ["https://accounts.example.com/o/oauth2/auth", "http://sso.example.com/callback", "about:blank", "blob:https://kaeso.example.com/1", "javascript:void(0)"] {
            XCTAssertEqual(NavigationPolicy.popupNavigation(to: url(address)), .allow, address)
        }
        for address in ["mailto:owner@example.com", "kaeso://sign-in?code=c&state=s"] {
            XCTAssertEqual(NavigationPolicy.popupNavigation(to: url(address)), .openExternally, address)
        }
        for address in ["file:///System/Applications/Calculator.app", "smb://192.0.2.10/share", "otpauth://totp/Kaeso:owner@example.com?secret=JBSWY3DPEHPK3PXP"] {
            XCTAssertEqual(NavigationPolicy.popupNavigation(to: url(address)), .askBeforeOpening, address)
        }
        XCTAssertEqual(NavigationPolicy.popupNavigation(to: nil), .allow)
    }

    @MainActor
    func testAWindowShowsOneAskAtATimeAndDropsTheRest() {
        let asking = Asking()
        let main = NSWindow()
        let popup = NSWindow()
        XCTAssertTrue(asking.begin(main))
        XCTAssertFalse(asking.begin(main))
        XCTAssertFalse(asking.begin(main))
        XCTAssertTrue(asking.begin(popup))
        XCTAssertTrue(asking.begin(nil))
        XCTAssertFalse(asking.begin(nil))
        asking.end(main)
        XCTAssertTrue(asking.begin(main))
        XCTAssertFalse(asking.begin(popup))
    }
}
