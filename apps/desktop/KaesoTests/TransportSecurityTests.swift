import XCTest
@testable import Kaeso

final class TransportSecurityTests: XCTestCase {
    private var transportSecurity: [String: Any] {
        Bundle(for: AppDelegate.self).object(forInfoDictionaryKey: "NSAppTransportSecurity") as? [String: Any] ?? [:]
    }

    // The selector checks an address and the window reads its sign-in methods with URLSession, which App Transport Security
    // holds to https:// except for IP addresses, single names and .local; the other local names the app accepts need their own exception.
    func testEveryLocalNameTheAppAcceptsMayUsePlainHTTP() throws {
        XCTAssertEqual(transportSecurity["NSAllowsLocalNetworking"] as? Bool, true)
        let exceptions = try XCTUnwrap(transportSecurity["NSExceptionDomains"] as? [String: [String: Any]])
        for host in ["kaeso.internal", "console.kaeso.localhost"] {
            XCTAssertTrue(InstanceAddress.isLocal(host), host)
            let exception = try XCTUnwrap(exceptions.first { host.hasSuffix(".\($0.key)") }?.value, host)
            XCTAssertEqual(exception["NSExceptionAllowsInsecureHTTPLoads"] as? Bool, true, host)
            XCTAssertEqual(exception["NSIncludesSubdomains"] as? Bool, true, host)
        }
    }

    func testNothingOnTheInternetMayUsePlainHTTPOutsideThePage() throws {
        XCTAssertNil(transportSecurity["NSAllowsArbitraryLoads"])
        let exceptions = transportSecurity["NSExceptionDomains"] as? [String: Any] ?? [:]
        XCTAssertEqual(Set(exceptions.keys), ["internal", "localhost"])
    }
}
