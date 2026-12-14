import XCTest

// Sparkle's MIT and BSD terms, and Kaeso's own, ask every copy of the app to carry their notices.
final class LicenceFilesTests: XCTestCase {
    private func text(_ name: String, _ ext: String?) throws -> String {
        let bundle = Bundle(identifier: "app.kaeso.desktop") ?? Bundle.main
        let url = try XCTUnwrap(bundle.url(forResource: name, withExtension: ext), "\(name) \(ext ?? "") is missing from the app")
        return try String(contentsOf: url, encoding: .utf8)
    }

    func testTheAppCarriesKaesosLicenceAndNotices() throws {
        XCTAssertTrue(try text("LICENSE", nil).hasPrefix("MIT License"))
        XCTAssertTrue(try text("NOTICE", "md").contains("## Dependencies"))
    }

    func testTheAppCarriesSparklesLicenceWithItsBundledParts() throws {
        let sparkle = try text("Sparkle-LICENSE", "txt")
        XCTAssertTrue(sparkle.hasPrefix("Copyright (c) 2006-2013 Andy Matuschak."))
        XCTAssertTrue(sparkle.contains("Copyright 2003-2005 Colin Percival"))
    }
}
