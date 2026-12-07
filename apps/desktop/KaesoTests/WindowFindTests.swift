import AppKit
import WebKit
import XCTest
@testable import Kaeso

// The find bar's count, as Safari's find bar shows it, on pages of the stand-in console.
@MainActor
final class WindowFindTests: XCTestCase {
    private var harness: WindowHarness!

    override func setUp() async throws {
        harness = WindowHarness(style: .solid)
        harness.installMenuBar()
    }

    override func tearDown() async throws {
        await harness?.tearDown()
        harness = nil
    }

    private var bar: FindBar { harness.window.contentView!.firstDescendant { $0 is FindBar } as! FindBar }
    private var page: InstancePage { harness.controller.currentPage! }

    private func open(_ content: String) {
        harness.html = { FakeConsole.html(title: $0.name, content: content) }
        harness.show()
    }

    private func search(_ text: String) {
        if !bar.isShown { harness.press("f") }
        harness.evaluate("getSelection().removeAllRanges()")
        bar.field.stringValue = text
        bar.search(nil)
    }

    private func expect(_ summary: String, file: StaticString = #filePath, line: UInt = #line) {
        harness.settle { self.bar.summary == summary }
        XCTAssertEqual(bar.summary, summary, file: file, line: line)
    }

    private func findNext(expecting summary: String, file: StaticString = #filePath, line: UInt = #line) {
        harness.press("g")
        expect(summary, file: file, line: line)
    }

    func testTheCountReadsLikeSafarisFindBar() {
        XCTAssertEqual(FindMatches(total: 12, current: 3).summary, "3 of 12 matches")
        XCTAssertEqual(FindMatches(total: 1, current: 1).summary, "1 of 1 match")
        XCTAssertEqual(FindMatches(total: 12).summary, "12 matches")
        XCTAssertEqual(FindMatches(total: 1).summary, "1 match")
        XCTAssertEqual(FindMatches(total: 0).summary, "Not found")
    }

    func testFindNextAndPreviousStepThroughTheMatchesAndWrapAround() {
        open("""
        <p>Kaeso routes requests. <b>Kae</b>so keeps <span>logs</span>.</p>
        <p hidden>kaeso</p><p style="visibility: hidden">kaeso</p>
        <h2>KAESO</h2><ul><li>kaeso</li></ul>
        """)
        search("kaeso")
        expect("1 of 4 matches")
        findNext(expecting: "2 of 4 matches")
        findNext(expecting: "3 of 4 matches")
        harness.press("f")
        expect("3 of 4 matches")
        findNext(expecting: "4 of 4 matches")
        findNext(expecting: "1 of 4 matches")

        harness.press("g", [.command, .shift])
        expect("4 of 4 matches")
        bar.findPrevious(nil)
        expect("3 of 4 matches")

        search("kaeso keeps")
        expect("1 of 1 match")
        search("nowhere")
        expect("Not found")
        search("")
        expect("")
    }

    // Each count is the number of places WebKit's own find stops at before it comes back to the first, so the bar's
    // count and position stay true to what Find Next highlights.
    func testTheCountIsWhatWebKitsFindFinds() {
        open(Self.edgeCases)
        let expected: KeyValuePairs<String, Int> = [
            "cafe": 3, "café": 2, "hidden": 1, "field": 3, "two words": 2, "it's": 2, "it’s": 2, "soft": 2, "strasse": 2,
            "straße": 1, "shadow": 2, "end start": 0, "ghost": 2, "folded": 2, "clip": 2, "option": 0, "alt": 0, "chart": 2,
            "inlineblock": 1, "cell next": 0, "xz": 1, "file": 2, "istanbul": 2, "plain": 2, "LOWER": 1,
        ]
        for (query, count) in expected {
            XCTAssertEqual(webKitsCount(of: query), count, query)
            search(query)
            guard count > 0 else {
                expect("Not found")
                continue
            }
            let noun = count == 1 ? "match" : "matches"
            expect("1 of \(count) \(noun)")
            for index in Array(stride(from: 2, through: count, by: 1)) + [1] {
                findNext(expecting: "\(index) of \(count) \(noun)")
            }
        }
    }

    func testTheCountFollowsThePageAsItChanges() {
        open(#"<p id="first">kaeso</p><input id="field">"#)
        search("kaeso")
        expect("1 of 1 match")

        harness.evaluate(#"document.getElementById('first').insertAdjacentHTML('afterend', '<p>kaeso again</p>')"#)
        expect("1 of 2 matches")
        harness.evaluate(#"const field = document.getElementById('field'); field.value = 'kaeso'; field.dispatchEvent(new Event('input', { bubbles: true }))"#)
        expect("1 of 3 matches")
        harness.evaluate(#"document.getElementById('first').remove()"#)
        expect("2 matches")
        harness.evaluate(#"document.querySelector('main p').textContent = 'gone'; document.getElementById('field').value = ''; document.getElementById('field').dispatchEvent(new Event('input'))"#)
        expect("Not found")

        let content = "<p>kaeso</p><p>kaeso</p><p>kaeso</p>"
        page.webView.loadHTMLString(FakeConsole.html(title: page.instance.name, content: content), baseURL: page.instance.url)
        expect("3 matches")
        findNext(expecting: "1 of 3 matches")
    }

    func testClosingTheBarStopsWatchingAndThePageNeverSeesTheCount() {
        open("<p>kaeso</p>")
        search("kaeso")
        expect("1 of 1 match")
        XCTAssertEqual(harness.string("typeof window.kaesoFind"), "undefined")

        bar.close(nil)
        harness.settle { self.findWorld("return window.kaesoFind?.stop == null") as? Bool == true }
        XCTAssertEqual(findWorld("return window.kaesoFind?.stop == null") as? Bool, true)
        harness.evaluate(#"document.querySelector('main').insertAdjacentHTML('beforeend', '<p>kaeso</p>')"#)
        XCTAssertEqual(bar.summary, "")

        // A click elsewhere in the page, or the page taking the keyboard back, leaves no match chosen.
        harness.evaluate("getSelection().removeAllRanges()")
        harness.press("f")
        expect("2 matches")
        findNext(expecting: "1 of 2 matches")
    }

    // WebKit draws the match's text in black over its find highlight, so the match must not keep the console's dark
    // selection: it takes the find highlight's colors while it is the match, after the bar closes too.
    func testTheMatchTakesTheFindHighlightsColorsUntilTheSelectionLeavesIt() {
        open(#"<p>kaeso</p><p id="other">other</p>"#)
        XCTAssertEqual(selectionColors, "")

        search("kaeso")
        expect("1 of 1 match")
        harness.settle { self.selectionColors != "" }
        XCTAssertEqual(selectionColors, "mark marktext")

        bar.close(nil)
        harness.settle { self.findWorld("return typeof window.kaesoFind?.follow === 'function'") as? Bool == true }
        XCTAssertEqual(harness.string("String(getSelection())"), "kaeso")
        XCTAssertEqual(selectionColors, "mark marktext")

        harness.evaluate("getSelection().selectAllChildren(document.getElementById('other'))")
        harness.settle { self.selectionColors == "" }
        XCTAssertEqual(selectionColors, "")

        harness.press("g")
        expect("1 of 1 match")
        harness.settle { self.selectionColors != "" }
        XCTAssertEqual(selectionColors, "mark marktext")
    }

    func testClosingTheBarWithNothingSelectedGivesTheSelectionBackItsColors() {
        open("<p>kaeso</p>")
        search("kaeso")
        expect("1 of 1 match")
        harness.settle { self.selectionColors != "" }
        harness.evaluate("getSelection().removeAllRanges()")

        bar.close(nil)
        harness.settle { self.selectionColors == "" }
        XCTAssertEqual(selectionColors, "")
    }

    private var selectionColors: String {
        harness.string("""
        [...document.adoptedStyleSheets].flatMap((sheet) => [...sheet.cssRules])
          .filter((rule) => rule.selectorText === '::selection')
          .map((rule) => (rule.style.backgroundColor + ' ' + rule.style.color).toLowerCase()).join(',')
        """)
    }

    private func findWorld(_ script: String) -> Any? {
        var value: Any?
        var finished = false
        page.webView.callAsyncJavaScript(script, arguments: [:], in: nil, in: PageFind.world) { result in
            value = try? result.get()
            finished = true
        }
        harness.settle { finished }
        return value
    }

    // Steps WebKit's find on its own, without the bar, and counts the places it stops at until it is back at the first.
    private func webKitsCount(of query: String) -> Int {
        harness.evaluate("getSelection().removeAllRanges()")
        let place = """
        (() => {
          const selection = getSelection();
          if (!selection.rangeCount) return '';
          const range = selection.getRangeAt(0);
          const path = (node) => node.parentNode ? path(node.parentNode) + '/' + [...node.parentNode.childNodes].indexOf(node) : '';
          const field = range.startContainer.childNodes?.[range.startOffset];
          return path(range.startContainer) + '@' + range.startOffset + (field && 'selectionStart' in field ? ':' + field.selectionStart : '');
        })()
        """
        var places: [String] = []
        for _ in 0..<12 {
            let configuration = WKFindConfiguration()
            configuration.caseSensitive = false
            configuration.wraps = true
            var found: Bool?
            page.webView.find(query, configuration: configuration) { found = $0.matchFound }
            harness.settle { found != nil }
            guard found == true else { break }
            let here = harness.string(place)
            if places.first == here { break }
            places.append(here)
        }
        return places.count
    }

    private static let edgeCases = """
    <p>Café cafe CAFÉ</p>
    <p style="display: none">hidden</p><p style="visibility: hidden">hidden</p><p>hidden</p>
    <input value="field"><textarea>field</textarea><p>field</p>
    <p>two&nbsp;words two   words two<br>words</p>
    <p>it’s it's</p>
    <p>so&shy;ft soft</p>
    <p>Straße strasse</p>
    <div id="host"></div><p>shadow</p>
    <p>end</p><p>start</p>
    <p style="opacity: 0">ghost</p><p aria-hidden="true">ghost</p>
    <details><summary>Summary</summary>folded</details><p>folded</p>
    <div style="height: 16px; overflow: hidden">clip<br><br><br>clip</div>
    <img alt="alt"><select><option>option</option></select>
    <svg width="200" height="30"><title>chart</title><text x="0" y="20">chart</text></svg><p>chart</p>
    <p>inline<span style="display: inline-block">block</span></p>
    <table><tr><td>cell</td><td>next</td></tr></table>
    <p>x<span style="display: none">y</span>z</p>
    <p>ﬁle file</p>
    <p>İstanbul istanbul</p>
    <p style="user-select: none">plain</p><p>plain</p>
    <p style="text-transform: uppercase">lower</p>
    <script>document.getElementById('host').attachShadow({ mode: 'open' }).innerHTML = '<p>shadow</p>'</script>
    """
}
