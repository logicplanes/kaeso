import AppKit
import XCTest
@testable import Kaeso

final class WindowFrameTests: XCTestCase {
    func testEachArrangementOfDisplaysHasItsOwnName() {
        let laptop = NSRect(x: 0, y: 0, width: 1512, height: 982)
        let display = NSRect(x: 1512, y: 0, width: 2560, height: 1440)
        XCTAssertEqual(WindowFrame.autosaveName(for: [laptop]), "Main 0,0,1512x982")
        XCTAssertEqual(WindowFrame.autosaveName(for: [laptop, display]), WindowFrame.autosaveName(for: [display, laptop]))
        XCTAssertNotEqual(WindowFrame.autosaveName(for: [laptop]), WindowFrame.autosaveName(for: [laptop, display]))
        XCTAssertEqual(WindowFrame.autosaveName(for: []), "Main")
    }

    func testAFirstWindowTakesThePreferredSizeAboveTheMiddle() {
        let visible = NSRect(x: 0, y: 0, width: 2560, height: 1415)
        let frame = WindowFrame.initialFrame(in: visible)
        XCTAssertEqual(frame.size, WindowFrame.preferredSize)
        XCTAssertEqual(frame.midX, visible.midX, accuracy: 1)
        XCTAssertGreaterThan(frame.midY, visible.midY)
    }

    func testAFirstWindowOnASmallDisplayLeavesItsEdgesFree() {
        let visible = NSRect(x: 0, y: 25, width: 1280, height: 775)
        let frame = WindowFrame.initialFrame(in: visible)
        XCTAssertEqual(frame.width, 1184)
        XCTAssertEqual(frame.height, 711)
        XCTAssertTrue(visible.contains(frame))
    }

    func testAWindowLargerThanItsDisplayComesBackInsideIt() {
        let visible = NSRect(x: 0, y: 0, width: 1512, height: 949)
        let fitted = WindowFrame.fit(NSRect(x: 96, y: -193, width: 1364, height: 1142), in: visible)
        XCTAssertEqual(fitted, NSRect(x: 96, y: 0, width: 1364, height: 949))
        let wide = WindowFrame.fit(NSRect(x: 400, y: 100, width: 1800, height: 600), in: visible)
        XCTAssertEqual(wide, NSRect(x: 0, y: 100, width: 1512, height: 600))
    }

    func testAWindowThatFitsStaysWhereItWas() {
        let visible = NSRect(x: 0, y: 0, width: 1512, height: 949)
        let frame = NSRect(x: 96, y: 87, width: 1364, height: 861)
        XCTAssertEqual(WindowFrame.fit(frame, in: visible), frame)
    }

    func testAFrameOnADisplayThatsGoneIsOutOfReach() {
        let laptop = NSRect(x: 0, y: 0, width: 1512, height: 949)
        XCTAssertTrue(WindowFrame.isVisible(NSRect(x: 96, y: 87, width: 1364, height: 861), on: [laptop]))
        XCTAssertFalse(WindowFrame.isVisible(NSRect(x: 2000, y: 87, width: 1364, height: 861), on: [laptop]))
        XCTAssertFalse(WindowFrame.isVisible(NSRect(x: 1480, y: 87, width: 1364, height: 861), on: [laptop]))
        XCTAssertFalse(WindowFrame.isVisible(NSRect(x: 96, y: 960, width: 1364, height: 861), on: [laptop]))
    }
}
