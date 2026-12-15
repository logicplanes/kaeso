import XCTest
@testable import Kaeso

final class WindowTabsTests: XCTestCase {
    private func tabs() -> WindowTabs {
        WindowTabs(
            current: "b",
            tabs: [
                .init(id: "a", url: "/keys", title: "API-Schlüssel", busy: false, scroll: 0, entries: [.init(url: "/keys", title: "API-Schlüssel")], index: 0, locale: "de"),
                .init(
                    id: "b", url: "/limits", title: "Limits", busy: true, scroll: 640,
                    entries: [.init(url: "/usage", title: "Usage"), .init(url: "/models", title: "Models"), .init(url: "/limits", title: "Limits"), .init(url: "/logs", title: "Logs")],
                    index: 2
                ),
            ],
            closed: 1,
            visited: [.init(url: "/limits", title: "Limits")]
        )
    }

    func testTheTabInFrontsHistoryIsListedFromTheNearestPage() {
        let tabs = tabs()
        XCTAssertEqual(tabs.front?.id, "b")
        XCTAssertEqual(tabs.place, 1)
        XCTAssertEqual(tabs.back.map(\.title), ["Models", "Usage"])
        XCTAssertEqual(tabs.forward.map(\.title), ["Logs"])
    }

    func testWhatTheConsoleTakesBackKeepsEveryTabButNotWhetherItWasWorking() throws {
        let saved = try XCTUnwrap(JSONSerialization.jsonObject(with: Data(tabs().saved.utf8)) as? [String: Any])
        XCTAssertEqual(saved["current"] as? String, "b")
        let list = try XCTUnwrap(saved["tabs"] as? [[String: Any]])
        XCTAssertEqual(list.map { $0["id"] as? String }, ["a", "b"])
        XCTAssertEqual(list.map { $0["busy"] as? Bool }, [false, false])
        XCTAssertEqual(list[1]["scroll"] as? Double, 640)
        XCTAssertEqual(list[1]["index"] as? Int, 2)
        XCTAssertNil(saved["visited"], "the pages visited stay in the window")
        XCTAssertEqual(list.map { $0["locale"] as? String }, ["de", nil])
        XCTAssertEqual(WindowTabs(saved)?.tabs.map(\.entries.count), [1, 4])
        XCTAssertEqual(WindowTabs(saved)?.tabs.map(\.locale), ["de", nil])
    }

    func testATitlesLanguageIsKeptOnlyWhenItLooksLikeOne() {
        let body: (Any) -> [String: Any] = { locale in
            ["current": "a", "tabs": [["id": "a", "url": "/keys", "title": "Keys", "entries": [["url": "/keys", "title": "Keys"]], "index": 0, "locale": locale]]]
        }
        XCTAssertEqual(WindowTabs(body("zh-CN"))?.front?.locale, "zh-CN")
        XCTAssertNil(WindowTabs(body(String(repeating: "x", count: 36)))?.front?.locale)
        XCTAssertNil(WindowTabs(body(7))?.front?.locale)
    }

    func testTheTabsOfEachInstanceAreKeptUntilTheInstanceGoes() {
        let suite = DefaultsSuite()
        defer { suite.remove() }
        let northwind = UUID(), contoso = UUID()
        let memory = TabMemory(defaults: suite.defaults)
        XCTAssertNil(memory[northwind])
        memory.remember(tabs(), for: northwind)
        XCTAssertEqual(TabMemory(defaults: suite.defaults)[northwind]?.tabs.map(\.url), ["/keys", "/limits"])
        XCTAssertEqual(TabMemory(defaults: suite.defaults)[northwind]?.current, "b")
        XCTAssertNil(memory[contoso])
        memory.forget(northwind)
        XCTAssertNil(memory[northwind])
    }

    func testKeptTabsThatAreNoLongerReadableAreLeftOut() {
        let suite = DefaultsSuite()
        defer { suite.remove() }
        let id = UUID()
        suite.defaults.set(Data("{\"current\":\"a\",\"tabs\":[]}".utf8), forKey: "tabs.\(id.uuidString)")
        XCTAssertNil(TabMemory(defaults: suite.defaults)[id])
        suite.defaults.set(Data("tabs".utf8), forKey: "tabs.\(id.uuidString)")
        XCTAssertNil(TabMemory(defaults: suite.defaults)[id])
    }

    func testAnInstancesOriginIsWrittenAsItsPagesWriteIt() throws {
        let origin = { (text: String) in InstanceAddress.origin(of: URL(string: text)!) }
        XCTAssertEqual(origin("https://Kaeso.Example.com/orgs"), "https://kaeso.example.com")
        XCTAssertEqual(origin("https://kaeso.example.com:443/"), "https://kaeso.example.com")
        XCTAssertEqual(origin("http://localhost:8080/"), "http://localhost:8080")
        XCTAssertEqual(origin("http://[::1]:3000"), "http://[::1]:3000")
    }

    func testThePathOfAPageKeepsItsQueryAndFragmentAsTheyAreEncoded() {
        let path = { (text: String) in InstanceAddress.path(of: URL(string: text)!) }
        XCTAssertEqual(path("https://kaeso.example.com"), "/")
        XCTAssertEqual(path("https://kaeso.example.com/orgs/a%20b/keys?q=%C3%BC&x=1#top"), "/orgs/a%20b/keys?q=%C3%BC&x=1#top")
    }
}
