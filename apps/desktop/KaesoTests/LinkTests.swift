import XCTest
@testable import Kaeso

@MainActor
final class LinkTests: XCTestCase {
    func testEveryAddressInTheCodeReadsAsWritten() {
        XCTAssertEqual(AppDelegate.documentation.absoluteString, "https://docs.kaeso.app/console/desktop-app")
        XCTAssertEqual(AppDelegate.repository.absoluteString, "https://github.com/logicplanes/kaeso")
        XCTAssertEqual(SelectorModel.demo.absoluteString, "https://demo.kaeso.app")
        XCTAssertEqual(SelectorModel.installGuide.absoluteString, "https://docs.kaeso.app/self-hosting/installation")
    }

    func testAnAddressThatDoesntReadFallsBackInsteadOfCrashing() {
        XCTAssertEqual(URL(link: "").absoluteString, "file:///")
    }
}
