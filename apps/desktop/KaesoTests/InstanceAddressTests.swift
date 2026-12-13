import XCTest
@testable import Kaeso

final class InstanceAddressTests: XCTestCase {
    private func normalized(_ text: String) throws -> String {
        try InstanceAddress.normalize(text).absoluteString
    }

    private func problem(_ text: String) -> InstanceAddress.Problem? {
        do {
            _ = try InstanceAddress.normalize(text)
            return nil
        } catch {
            return error
        }
    }

    func testABareHostGetsHTTPS() throws {
        XCTAssertEqual(try normalized("kaeso.example.com"), "https://kaeso.example.com")
    }

    func testSpacesCaseSlashesPathsQueriesAndFragmentsGo() throws {
        XCTAssertEqual(try normalized("  https://Kaeso.Example.COM/  \n"), "https://kaeso.example.com")
        XCTAssertEqual(try normalized("kaeso.example.com/console/requests?tab=logs#latest"), "https://kaeso.example.com")
        XCTAssertEqual(try normalized("HTTPS://KAESO.EXAMPLE.COM///"), "https://kaeso.example.com")
    }

    func testCredentialsInTheAddressAreDropped() throws {
        XCTAssertEqual(try normalized("https://owner:secret@kaeso.example.com"), "https://kaeso.example.com")
    }

    func testThePortStaysUnlessItIsTheDefault() throws {
        XCTAssertEqual(try normalized("https://kaeso.example.com:8443"), "https://kaeso.example.com:8443")
        XCTAssertEqual(try normalized("https://kaeso.example.com:443"), "https://kaeso.example.com")
        XCTAssertEqual(try normalized("http://localhost:80"), "http://localhost")
        XCTAssertEqual(try normalized("http://localhost:443"), "http://localhost:443")
    }

    func testHostsOnThisMacOrTheLocalNetworkGetHTTP() throws {
        XCTAssertEqual(try normalized("localhost:3000"), "http://localhost:3000")
        XCTAssertEqual(try normalized("kaeso.localhost"), "http://kaeso.localhost")
        XCTAssertEqual(try normalized("nas.local:8080"), "http://nas.local:8080")
        XCTAssertEqual(try normalized("gateway.internal"), "http://gateway.internal")
        XCTAssertEqual(try normalized("kaeso"), "http://kaeso")
        XCTAssertEqual(try normalized("127.0.0.1:3000"), "http://127.0.0.1:3000")
        XCTAssertEqual(try normalized("192.168.1.20"), "http://192.168.1.20")
        XCTAssertEqual(try normalized("10.0.0.5:8080"), "http://10.0.0.5:8080")
        XCTAssertEqual(try normalized("172.16.4.2"), "http://172.16.4.2")
        XCTAssertEqual(try normalized("100.64.0.7"), "http://100.64.0.7")
    }

    func testLocalHostsKeepAnHTTPSSchemeTheyAreGiven() throws {
        XCTAssertEqual(try normalized("https://localhost:3000"), "https://localhost:3000")
        XCTAssertEqual(try normalized("https://192.168.1.20"), "https://192.168.1.20")
    }

    func testIPv6Addresses() throws {
        XCTAssertEqual(try normalized("[::1]:3000"), "http://[::1]:3000")
        XCTAssertEqual(try normalized("[fd12:3456::1]"), "http://[fd12:3456::1]")
        XCTAssertEqual(try normalized("https://[2001:db8::1]:8443"), "https://[2001:db8::1]:8443")
        XCTAssertEqual(problem("http://[2001:db8::1]"), .insecure)
    }

    func testPortsOutsideTheRangeAreRefused() throws {
        XCTAssertEqual(problem("kaeso.example.com:0"), .invalid)
        XCTAssertEqual(problem("kaeso.example.com:65536"), .invalid)
        XCTAssertEqual(problem("http://localhost:99999"), .invalid)
        XCTAssertEqual(try normalized("kaeso.example.com:65535"), "https://kaeso.example.com:65535")
        XCTAssertEqual(try normalized("localhost:1"), "http://localhost:1")
    }

    func testPublicAddressesRefusePlainHTTP() {
        XCTAssertEqual(problem("http://kaeso.example.com"), .insecure)
        XCTAssertEqual(problem("http://8.8.8.8"), .insecure)
        XCTAssertEqual(problem("http://172.32.0.1"), .insecure)
    }

    func testPublicIPAddressesGetHTTPS() throws {
        XCTAssertEqual(try normalized("8.8.8.8"), "https://8.8.8.8")
        XCTAssertEqual(try normalized("172.32.0.1"), "https://172.32.0.1")
    }

    func testRejectsWhatIsNoAddress() {
        XCTAssertEqual(problem(""), .empty)
        XCTAssertEqual(problem("   \n\t"), .empty)
        XCTAssertEqual(problem("https://"), .invalid)
        XCTAssertEqual(problem("ftp://kaeso.example.com"), .invalid)
        XCTAssertEqual(problem("kaeso example.com"), .invalid)
        XCTAssertEqual(problem("kaeso.example.com:port"), .invalid)
        XCTAssertEqual(problem("fd12:3456::1"), .invalid)
    }

    func testLocalHosts() {
        for host in ["localhost", "LOCALHOST", "app.localhost", "nas.local", "kaeso.internal", "kaeso", "::1", "[::1]", "fe80::1", "fd00::5",
                     "10.1.2.3", "127.0.0.1", "192.168.0.1", "169.254.1.1", "172.16.0.1", "172.31.255.255", "100.64.0.1", "100.127.0.1"] {
            XCTAssertTrue(InstanceAddress.isLocal(host), host)
        }
        for host in ["kaeso.example.com", "8.8.8.8", "172.15.0.1", "172.32.0.1", "100.63.0.1", "100.128.0.1", "192.169.0.1", "256.1.1.1",
                     "2001:db8::1", "local.example.com"] {
            XCTAssertFalse(InstanceAddress.isLocal(host), host)
        }
    }

    func testLabelIsTheHostWithAPortThatIsNotTheDefault() {
        XCTAssertEqual(InstanceAddress.label(for: url("https://kaeso.example.com")), "kaeso.example.com")
        XCTAssertEqual(InstanceAddress.label(for: url("https://kaeso.example.com/console")), "kaeso.example.com")
        XCTAssertEqual(InstanceAddress.label(for: url("https://kaeso.example.com:443")), "kaeso.example.com")
        XCTAssertEqual(InstanceAddress.label(for: url("https://kaeso.example.com:8443")), "kaeso.example.com:8443")
        XCTAssertEqual(InstanceAddress.label(for: url("http://localhost:3000")), "localhost:3000")
        XCTAssertEqual(InstanceAddress.label(for: url("http://kaeso.example.com:443")), "kaeso.example.com:443")
        XCTAssertEqual(InstanceAddress.label(for: url("about:blank")), "about:blank")
    }

    func testLabelKeepsTheBracketsOfAnIPv6Host() {
        XCTAssertEqual(InstanceAddress.label(for: url("http://[::1]:3000")), "[::1]:3000")
        XCTAssertEqual(InstanceAddress.label(for: url("https://[2001:db8::1]")), "[2001:db8::1]")
        XCTAssertEqual(InstanceAddress.suggestedName(for: url("http://[fd12:3456::1]:8080")), "[fd12:3456::1]:8080")
    }

    func testSuggestedNameIsTheOrganization() {
        XCTAssertEqual(InstanceAddress.suggestedName(for: url("https://kaeso.example.com")), "Example")
        XCTAssertEqual(InstanceAddress.suggestedName(for: url("https://www.acme.com")), "Acme")
        XCTAssertEqual(InstanceAddress.suggestedName(for: url("https://acme.com")), "Acme")
        XCTAssertEqual(InstanceAddress.suggestedName(for: url("https://demo.kaeso.app")), "Kaeso")
        XCTAssertEqual(InstanceAddress.suggestedName(for: url("https://ai.eu.northwind.example:8443")), "Northwind")
        XCTAssertEqual(InstanceAddress.suggestedName(for: url("https://ACME.COM")), "Acme")
    }

    func testSuggestedNameLooksPastTwoPartSuffixes() {
        XCTAssertEqual(InstanceAddress.suggestedName(for: url("https://acme.co.uk")), "Acme")
        XCTAssertEqual(InstanceAddress.suggestedName(for: url("https://ai.acme.co.uk")), "Acme")
        XCTAssertEqual(InstanceAddress.suggestedName(for: url("https://gateway.contoso.com.au")), "Contoso")
        XCTAssertEqual(InstanceAddress.suggestedName(for: url("https://www.fabrikam.co.jp")), "Fabrikam")
        XCTAssertEqual(InstanceAddress.suggestedName(for: url("https://kaeso.example.org.uk")), "Example")
    }

    func testSuggestedNameTurnsHyphensAndUnderscoresIntoWords() {
        XCTAssertEqual(InstanceAddress.suggestedName(for: url("https://kaeso.my-company.io")), "My Company")
        XCTAssertEqual(InstanceAddress.suggestedName(for: url("https://ai.north_wind.example")), "North Wind")
        XCTAssertEqual(InstanceAddress.suggestedName(for: url("https://kaeso.big-blue_labs.dev")), "Big Blue Labs")
    }

    func testSuggestedNameOfASingleLabelIsThatLabel() {
        XCTAssertEqual(InstanceAddress.suggestedName(for: url("http://kaeso")), "Kaeso")
        XCTAssertEqual(InstanceAddress.suggestedName(for: url("http://office-gateway:8080")), "Office Gateway")
    }

    func testSuggestedNameOfAddressesWithoutAnOrganizationIsTheLabel() {
        XCTAssertEqual(InstanceAddress.suggestedName(for: url("http://localhost:3000")), "localhost:3000")
        XCTAssertEqual(InstanceAddress.suggestedName(for: url("http://kaeso.localhost:3000")), "kaeso.localhost:3000")
        XCTAssertEqual(InstanceAddress.suggestedName(for: url("http://192.168.1.20:8080")), "192.168.1.20:8080")
        XCTAssertEqual(InstanceAddress.suggestedName(for: url("https://8.8.8.8")), "8.8.8.8")
    }

    func testSameOrigin() {
        XCTAssertTrue(InstanceAddress.sameOrigin(url("https://kaeso.example.com"), url("https://kaeso.example.com/console/keys?x=1")))
        XCTAssertTrue(InstanceAddress.sameOrigin(url("https://kaeso.example.com"), url("https://kaeso.example.com:443/")))
        XCTAssertTrue(InstanceAddress.sameOrigin(url("https://Kaeso.Example.com"), url("HTTPS://kaeso.example.com")))
        XCTAssertTrue(InstanceAddress.sameOrigin(url("http://localhost"), url("http://localhost:80/sign-in")))
        XCTAssertFalse(InstanceAddress.sameOrigin(url("https://kaeso.example.com"), url("http://kaeso.example.com")))
        XCTAssertFalse(InstanceAddress.sameOrigin(url("https://kaeso.example.com"), url("https://kaeso.example.com:8443")))
        XCTAssertFalse(InstanceAddress.sameOrigin(url("https://kaeso.example.com"), url("https://sso.example.com")))
        XCTAssertFalse(InstanceAddress.sameOrigin(url("https://kaeso.example.com"), url("https://example.com")))
        XCTAssertFalse(InstanceAddress.sameOrigin(url("http://localhost:3000"), url("http://localhost:3001")))
        XCTAssertFalse(InstanceAddress.sameOrigin(url("about:blank"), url("about:blank")))
    }

    func testAPageThatNeverLoadedIsNoInstance() {
        XCTAssertFalse(InstanceAddress.sameOrigin(scheme: "", host: "", port: 0, as: url("http://localhost:9")))
        XCTAssertFalse(InstanceAddress.sameOrigin(scheme: "", host: "localhost", port: 9, as: url("http://localhost:9")))
    }

    func testAPagesOriginIsComparedWithTheInstance() {
        XCTAssertTrue(InstanceAddress.sameOrigin(scheme: "https", host: "kaeso.example.com", port: 0, as: url("https://kaeso.example.com")))
        XCTAssertTrue(InstanceAddress.sameOrigin(scheme: "HTTPS", host: "Kaeso.Example.com", port: 443, as: url("https://kaeso.example.com")))
        XCTAssertTrue(InstanceAddress.sameOrigin(scheme: "http", host: "localhost", port: 3000, as: url("http://localhost:3000")))
        XCTAssertTrue(InstanceAddress.sameOrigin(scheme: "http", host: "[::1]", port: 3000, as: url("http://[::1]:3000")))
        XCTAssertTrue(InstanceAddress.sameOrigin(scheme: "http", host: "::1", port: 3000, as: url("http://[::1]:3000")))
        XCTAssertFalse(InstanceAddress.sameOrigin(scheme: "http", host: "kaeso.example.com", port: 0, as: url("https://kaeso.example.com")))
        XCTAssertFalse(InstanceAddress.sameOrigin(scheme: "https", host: "kaeso.example.com", port: 8443, as: url("https://kaeso.example.com")))
        XCTAssertFalse(InstanceAddress.sameOrigin(scheme: "https", host: "sso.example.com", port: 0, as: url("https://kaeso.example.com")))
        XCTAssertFalse(InstanceAddress.sameOrigin(scheme: "http", host: "localhost", port: 3001, as: url("http://localhost:3000")))
    }
}
