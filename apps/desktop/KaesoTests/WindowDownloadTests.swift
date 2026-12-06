import XCTest
@testable import Kaeso

final class WindowDownloadTests: XCTestCase {
    func testTheDockShowsAllDownloadsAsOneBar() {
        XCTAssertEqual(DownloadProgress.fraction(of: [(50, 100), (150, 300)]), 0.5)
        XCTAssertEqual(DownloadProgress.fraction(of: [(100, 100)]), 1)
    }

    func testDownloadsOfUnknownSizeDontMoveTheBar() {
        XCTAssertNil(DownloadProgress.fraction(of: [(4_000, -1)]))
        XCTAssertNil(DownloadProgress.fraction(of: []))
        XCTAssertEqual(DownloadProgress.fraction(of: [(4_000, -1), (25, 100)]), 0.25)
    }

    func testMoreThanTheSizeCountsAsDone() {
        XCTAssertEqual(DownloadProgress.fraction(of: [(120, 100)]), 1)
    }

    func testACancelledDownloadIsNoFailure() {
        XCTAssertTrue(DownloadFailure.isCancellation(URLError(.cancelled)))
        XCTAssertFalse(DownloadFailure.isCancellation(URLError(.networkConnectionLost)))
        XCTAssertFalse(DownloadFailure.isCancellation(CocoaError(.fileWriteOutOfSpace)))
    }
}
