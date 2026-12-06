import SwiftUI
import XCTest
@testable import Kaeso

final class SelectorLookTests: XCTestCase {
    func testIncreasedContrastStrengthensEveryLineAndFill() {
        for standard in [0.06, 0.08, 0.085, 0.12] {
            XCTAssertEqual(SelectorLayout.ink(standard, contrast: .standard), standard)
            XCTAssertGreaterThanOrEqual(SelectorLayout.ink(standard, contrast: .increased), 0.25)
            XCTAssertLessThanOrEqual(SelectorLayout.ink(standard, contrast: .increased), 1)
        }
    }

    func testReducedMotionMovesTheListWithoutAnimating() {
        XCTAssertNil(SelectorLayout.scrollAnimation(reduceMotion: true))
        XCTAssertNotNil(SelectorLayout.scrollAnimation(reduceMotion: false))
    }
}
