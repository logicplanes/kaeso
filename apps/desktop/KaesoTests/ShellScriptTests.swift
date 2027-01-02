import JavaScriptCore
import XCTest
@testable import Kaeso

final class ShellScriptTests: XCTestCase {
    private let appearance = ShellAppearance(sidebar: "translucent", transparency: 0.5, styles: ["translucent", "solid"])
    private let geometry = ShellGeometry(titlebar: 52, leading: 146)
    private let instance = URL(string: "https://kaeso.example.com")!

    private func object(_ json: String) throws -> [String: Any] {
        try XCTUnwrap(JSONSerialization.jsonObject(with: Data(json.utf8)) as? [String: Any])
    }

    func testAppearanceJSON() throws {
        XCTAssertEqual(appearance.json, #"{"sidebar":"translucent","transparency":0.50,"styles":["translucent","solid"]}"#)
        let parsed = try object(ShellAppearance(sidebar: "solid", transparency: 1 / 3, styles: []).json)
        XCTAssertEqual(parsed["sidebar"] as? String, "solid")
        XCTAssertEqual(parsed["transparency"] as? Double, 0.33)
        XCTAssertEqual(parsed["styles"] as? [String], [])
    }

    func testAppearanceJSONWritesAPointWhateverTheLocale() throws {
        let json = ShellAppearance(sidebar: "translucent", transparency: 0.125, styles: ["translucent"]).json
        XCTAssertTrue(json.contains(#""transparency":0.13"#) || json.contains(#""transparency":0.12"#), json)
        XCTAssertFalse(json.contains("0,1"))
    }

    func testGeometryJSONWritesAPointWhateverTheLocale() throws {
        let whole = ShellGeometry(titlebar: 52, leading: 146, rail: 52, inset: 8, corner: 18, card: .always)
        XCTAssertEqual(whole.json, #"{"titlebar":52,"leading":146,"rail":52,"inset":8,"corner":18,"card":"always","still":false}"#)
        let parsed = try object(ShellGeometry(titlebar: 42, leading: 157, rail: 78.4, inset: 6.4).json)
        XCTAssertEqual(parsed["rail"] as? Double, 78.4)
        XCTAssertEqual(parsed["inset"] as? Double, 6.4)
    }

    func testLiteralIsAJavaScriptStringOfTheText() throws {
        let context = try XCTUnwrap(JSContext())
        let samples = [
            "", "plain", #"quote " and backslash \"#, "line\nbreak\ttab\rreturn", "</script><!-- -->", "`${template}`", "'single'",
            "emoji 😀 and 中文 and Ümlaut", "\u{2028}\u{2029}", "nul\u{0}byte", "a::before { content: \"→\"; }",
        ]
        for text in samples {
            let literal = ShellScript.literal(text)
            XCTAssertFalse(literal.contains("\n"), literal)
            XCTAssertFalse(literal.contains("</"), literal)
            let value = context.evaluateScript("(\(literal))")
            XCTAssertNil(context.exception, "\(literal): \(context.exception?.toString() ?? "")")
            XCTAssertTrue(value?.isString ?? false, literal)
            XCTAssertEqual(value?.toString(), text)
        }
    }

    func testEventsReachThePageAsCustomEvents() throws {
        let page = try ShellPage()
        try page.run(ShellScript.geometryEvent(ShellGeometry(titlebar: 60, leading: 152, rail: 52, inset: 8, corner: 8)))
        try page.run(ShellScript.appearanceEvent(ShellAppearance(sidebar: "solid", transparency: 0.456, styles: ["translucent", "solid"])))
        try page.run(ShellScript.toggleSidebarEvent(byPointer: false))
        try page.run(ShellScript.updatesEvent(ShellUpdates(automatic: false, version: "1.4.2"), at: instance))
        XCTAssertEqual(page.json("dispatched.map(function (e) { return e.type; })"), #"["kaeso:shell","kaeso:shell","kaeso:shell","kaeso:shell"]"#)
        XCTAssertEqual(page.json("dispatched[0].detail"), #"{"type":"geometry","titlebar":60,"leading":152,"rail":52,"inset":8,"corner":8,"card":"never","still":false}"#)
        XCTAssertEqual(page.json("dispatched[1].detail"), #"{"type":"appearance","sidebar":"solid","transparency":0.46,"styles":["translucent","solid"]}"#)
        XCTAssertEqual(page.json("dispatched[2].detail"), #"{"type":"toggle-sidebar","pointer":false}"#)
        XCTAssertEqual(page.json("dispatched[3].detail"), #"{"type":"updates","automatic":false,"version":"1.4.2"}"#)
    }

    func testSourceIsValidJavaScriptWithAnyStylesheet() throws {
        let context = try XCTUnwrap(JSContext())
        let stylesheet = "html { --x: \"`${y}`\"; }\n/* </script> */\n:root[data-shell] body::before { content: '\\'' }"
        let source = ShellScript.source(geometry: geometry, appearance: appearance, stylesheet: stylesheet)
        context.evaluateScript("new Function(\(ShellScript.literal(source)))")
        XCTAssertNil(context.exception, context.exception?.toString() ?? "")
    }

    func testSourceDefinesTheShellAndAdoptsTheStylesheet() throws {
        let stylesheet = ":root[data-shell=\"macos\"] { --a: \"`${b}`\"; }\n/* </script> */"
        let page = try ShellPage()
        try page.run(ShellScript.source(geometry: geometry, appearance: appearance, stylesheet: stylesheet))

        XCTAssertEqual(page.string("kaesoShell.platform"), "macos")
        XCTAssertEqual(page.string("String(kaesoShell.opensLinks)"), "true")
        XCTAssertEqual(page.json("kaesoShell.appearance"), appearance.json.replacingOccurrences(of: "0.50", with: "0.5"))
        XCTAssertEqual(page.string("String(Object.isFrozen(kaesoShell) && Object.isFrozen(kaesoShell.appearance.styles))"), "true")
        XCTAssertEqual(page.string("attributes['data-shell']"), "macos")
        XCTAssertEqual(page.string("attributes['data-shell-sidebar']"), "translucent")
        XCTAssertEqual(page.string("properties['--k-shell-titlebar']"), "52px")
        XCTAssertEqual(page.string("properties['--k-shell-leading']"), "146px")
        XCTAssertEqual(page.string("String(document.adoptedStyleSheets.length)"), "1")
        XCTAssertEqual(page.string("document.adoptedStyleSheets[0].text"), stylesheet)
    }

    func testTheShellOffersTheUpdateChoiceOnlyWhenTheAppUpdatesItself() throws {
        XCTAssertEqual(ShellUpdates(automatic: true, version: "1.4.2").json, #"{"automatic":true,"version":"1.4.2"}"#)
        let updating = try ShellPage()
        try updating.run(ShellScript.source(geometry: geometry, appearance: appearance, updates: ShellUpdates(automatic: true, version: "1.4.2"), instance: instance, stylesheet: ""))
        XCTAssertEqual(updating.json("kaesoShell.updates"), #"{"automatic":true,"version":"1.4.2"}"#)
        XCTAssertEqual(updating.string("String(Object.isFrozen(kaesoShell.updates))"), "true")

        let asking = try ShellPage()
        try asking.run(ShellScript.source(geometry: geometry, appearance: appearance, updates: ShellUpdates(automatic: false, version: "1.4.3-rc.1"), instance: instance, stylesheet: ""))
        XCTAssertEqual(asking.json("kaesoShell.updates"), #"{"automatic":false,"version":"1.4.3-rc.1"}"#)

        let notUpdating = try ShellPage()
        try notUpdating.run(ShellScript.source(geometry: geometry, appearance: appearance, stylesheet: ""))
        XCTAssertEqual(notUpdating.string("typeof kaesoShell.updates"), "undefined")
    }

    func testAnInstallTheAppUpdatesSaysSoOnItsOwnPagesAlone() throws {
        let page = try ShellPage()
        try page.run(ShellScript.source(geometry: geometry, appearance: appearance, install: ShellInstall(automatic: false), instance: instance, stylesheet: ""))
        XCTAssertEqual(page.json("kaesoShell.install"), #"{"automatic":false}"#)
        try page.run(ShellScript.installEvent(ShellInstall(automatic: true), at: instance))
        XCTAssertEqual(page.json("kaesoShell.install"), #"{"automatic":true}"#)
        try page.run(ShellScript.installEvent(nil, at: instance))
        XCTAssertEqual(page.string("typeof kaesoShell.install"), "undefined", "it has an updater of its own now")
        try page.run(ShellScript.installEvent(ShellInstall(automatic: false), at: instance))
        XCTAssertEqual(page.json("kaesoShell.install"), #"{"automatic":false}"#, "the command found it after the page began")

        let elsewhere = try ShellPage()
        try elsewhere.run(ShellScript.source(geometry: geometry, appearance: appearance, install: ShellInstall(automatic: true), instance: URL(string: "http://localhost:8099")!, stylesheet: ""))
        XCTAssertEqual(elsewhere.string("typeof kaesoShell.install"), "undefined")
        try elsewhere.run(ShellScript.installEvent(ShellInstall(automatic: true), at: URL(string: "http://localhost:8099")!))
        XCTAssertEqual(elsewhere.string("typeof kaesoShell.install"), "undefined")
    }

    func testTheChoiceFollowsTheApp() throws {
        let page = try ShellPage()
        try page.run(ShellScript.source(geometry: geometry, appearance: appearance, updates: ShellUpdates(automatic: true, version: "1.4.2"), instance: instance, stylesheet: ""))
        try page.run("var held = kaesoShell.updates;")
        try page.run(ShellScript.updatesEvent(ShellUpdates(automatic: false, version: "1.4.2"), at: instance))
        XCTAssertEqual(page.json("kaesoShell.updates"), #"{"automatic":false,"version":"1.4.2"}"#)
        XCTAssertEqual(page.string("String(held !== kaesoShell.updates && held.automatic === true)"), "true", "a new object, so React sees the change")
        try page.run(#"window.dispatchEvent(new CustomEvent("kaeso:shell", { detail: { type: "updates", automatic: "yes", version: "1.4.2" } }));"#)
        XCTAssertEqual(page.json("kaesoShell.updates"), #"{"automatic":false,"version":"1.4.2"}"#, "only true turns it on")
        try page.run(ShellScript.updatesEvent(ShellUpdates(automatic: true, version: "1.4.2"), at: instance))
        XCTAssertEqual(page.json("kaesoShell.updates"), #"{"automatic":true,"version":"1.4.2"}"#)
    }

    func testTheVersionReachesThePageAsText() throws {
        let odd = #"1.4.2"</script><script>alert(1)</script>\"#
        XCTAssertEqual(ShellUpdates(automatic: true, version: odd).json, #"{"automatic":true,"version":"1.4.2\"<\/script><script>alert(1)<\/script>\\"}"#)
        let page = try ShellPage()
        try page.run(ShellScript.source(geometry: geometry, appearance: appearance, updates: ShellUpdates(automatic: true, version: odd), instance: instance, stylesheet: ""))
        XCTAssertEqual(page.string("kaesoShell.updates.version"), odd)
        try page.run(ShellScript.updatesEvent(ShellUpdates(automatic: false, version: odd), at: instance))
        XCTAssertEqual(page.string("kaesoShell.updates.version"), odd)
    }

    func testOnlyTheInstancesOwnPagesLearnTheVersionAndTheUpdateChoice() throws {
        let updates = ShellUpdates(automatic: true, version: "1.4.2")
        let identityProvider = try ShellPage(origin: "https://login.example.org")
        try identityProvider.run(ShellScript.source(geometry: geometry, appearance: appearance, updates: updates, instance: instance, stylesheet: ""))
        try identityProvider.run(ShellScript.updatesEvent(ShellUpdates(automatic: false, version: "1.4.2"), at: instance))
        XCTAssertEqual(identityProvider.string("typeof kaesoShell.updates"), "undefined")
        XCTAssertEqual(identityProvider.json("dispatched"), "[]", "another site's page never hears the app's version")
        try identityProvider.run(#"window.dispatchEvent(new CustomEvent("kaeso:shell", { detail: { type: "updates", automatic: true, version: "9" } }));"#)
        XCTAssertEqual(identityProvider.string("typeof kaesoShell.updates"), "undefined", "nor can it make the shell offer a choice")

        let sameHostOtherPort = try ShellPage(origin: "https://kaeso.example.com:8443")
        try sameHostOtherPort.run(ShellScript.source(geometry: geometry, appearance: appearance, updates: updates, instance: instance, stylesheet: ""))
        XCTAssertEqual(sameHostOtherPort.string("typeof kaesoShell.updates"), "undefined")

        let withoutInstance = try ShellPage()
        try withoutInstance.run(ShellScript.source(geometry: geometry, appearance: appearance, updates: updates, stylesheet: ""))
        XCTAssertEqual(withoutInstance.string("typeof kaesoShell.updates"), "undefined", "no instance, no page of its own")

        let own = try ShellPage(origin: "https://kaeso.example.com")
        try own.run(ShellScript.source(geometry: geometry, appearance: appearance, updates: updates, instance: URL(string: "https://KAESO.example.com/")!, stylesheet: ""))
        XCTAssertEqual(own.json("kaesoShell.updates"), #"{"automatic":true,"version":"1.4.2"}"#)
    }

    func testTheSignInCodeReachesOnlyTheInstancesOwnPage() throws {
        let handoff = BrowserSignInHandoff(code: "abc", verifier: "x\"y")
        let moved = try ShellPage(origin: "https://login.example.org")
        try moved.run(ShellScript.signInCodeEvent(handoff, at: instance))
        XCTAssertEqual(moved.json("dispatched"), "[]", "a page the window moved on to never gets the code")

        let replacing = try ShellPage(origin: "https://login.example.org")
        try replacing.run("URL = function () { this.origin = location.origin; };")
        try replacing.run(ShellScript.signInCodeEvent(handoff, at: instance))
        try replacing.run(ShellScript.updatesEvent(ShellUpdates(automatic: true, version: "1.4.2"), at: instance))
        XCTAssertEqual(replacing.json("dispatched"), "[]", "a page that replaced URL still gets nothing")

        let own = try ShellPage()
        try own.run(ShellScript.signInCodeEvent(handoff, at: instance))
        XCTAssertEqual(own.json("dispatched.map(function (e) { return e.detail; })"), #"[{"type":"sign-in-code","code":"abc","verifier":"x\"y"}]"#)
    }

    func testTheInstancesOriginIsWrittenAsAPageReadsIt() throws {
        let origins = [
            "https://kaeso.example.com": "https://kaeso.example.com",
            "https://KAESO.example.com:443/": "https://kaeso.example.com",
            "http://kaeso.local:8080": "http://kaeso.local:8080",
            "http://192.168.1.20:80/": "http://192.168.1.20",
            "http://[::1]:3000": "http://[::1]:3000",
            "https://xn--bcher-kva.example": "https://xn--bcher-kva.example",
        ]
        for (address, origin) in origins {
            XCTAssertEqual(ShellScript.origin(of: try XCTUnwrap(URL(string: address))), origin, address)
        }
    }

    // The card of a page without a sidebar is for the instance's own pages, and comes and goes with what the app knows of its console.
    func testOnlyTheInstancesPagesBecomeACard() throws {
        let marked = "String('data-shell-card' in attributes)"
        var card = geometry
        card.card = .wide
        for (origin, wanted) in [("https://kaeso.example.com", "true"), ("https://login.example.org", "false")] {
            let page = try ShellPage(origin: origin)
            try page.run(ShellScript.source(geometry: card, appearance: appearance, instance: instance, stylesheet: ""))
            XCTAssertEqual(page.string(marked), wanted, origin)
            try page.run(ShellScript.geometryEvent(geometry))
            XCTAssertEqual(page.string(marked), "false", origin)
            try page.run(ShellScript.geometryEvent(card))
            XCTAssertEqual(page.string(marked), wanted, origin)
        }
    }

    // What a page focuses by itself, or a sidebar opened with the pointer, draws no keyboard ring until a key is used.
    func testTheInstancesPagesStartWithoutAKeyboardRing() throws {
        let marked = "String('data-k-pointer' in attributes)"
        let page = try ShellPage()
        try page.run(ShellScript.source(geometry: geometry, appearance: appearance, instance: instance, stylesheet: ""))
        XCTAssertEqual(page.string(marked), "true")
        try page.run("delete attributes['data-k-pointer'];")
        try page.run(ShellScript.toggleSidebarEvent(byPointer: false))
        XCTAssertEqual(page.string(marked), "false")
        try page.run(ShellScript.toggleSidebarEvent(byPointer: true))
        XCTAssertEqual(page.string(marked), "true")

        let other = try ShellPage(origin: "https://login.example.org")
        try other.run(ShellScript.source(geometry: geometry, appearance: appearance, instance: instance, stylesheet: ""))
        XCTAssertEqual(other.string(marked), "false")
    }

    func testAppearanceValuesReachThePageAsText() throws {
        let odd = #"solid"});alert(1);({"x":""#
        let page = try ShellPage()
        try page.run(ShellScript.source(geometry: geometry, appearance: ShellAppearance(sidebar: odd, transparency: 0.5, styles: [odd]), stylesheet: ""))
        XCTAssertEqual(page.string("kaesoShell.appearance.sidebar"), odd)
        XCTAssertEqual(page.string("kaesoShell.appearance.styles[0]"), odd)
        try page.run(ShellScript.appearanceEvent(ShellAppearance(sidebar: odd, transparency: 0.5, styles: [])))
        XCTAssertEqual(page.string("kaesoShell.appearance.sidebar"), odd)
    }

    func testShellCannotBeReplacedOrInjectedTwice() throws {
        let page = try ShellPage()
        let source = ShellScript.source(geometry: geometry, appearance: appearance, stylesheet: "")
        try page.run(source)
        try page.run(source)
        try page.run("window.kaesoShell = { platform: 'evil' };")
        XCTAssertEqual(page.string("kaesoShell.platform"), "macos")
        XCTAssertEqual(page.string("String(document.adoptedStyleSheets.length)"), "1")
        XCTAssertEqual(page.string("String(listeners['kaeso:shell'].length)"), "1")
    }

    func testPostReachesTheNativeHandler() throws {
        let page = try ShellPage()
        try page.run(ShellScript.source(geometry: geometry, appearance: appearance, stylesheet: ""))
        XCTAssertEqual(page.json("posted"), #"[{"type":"theme","value":null}]"#)
        try page.run("kaesoShell.post({ type: 'switch-instance' });")
        XCTAssertEqual(page.json("posted[1]"), #"{"type":"switch-instance"}"#)
    }

    func testThemeChangesArePostedOnce() throws {
        let page = try ShellPage()
        try page.run(ShellScript.source(geometry: geometry, appearance: appearance, stylesheet: ""))
        try page.run("attributes['data-theme'] = 'dark'; observers.forEach(function (o) { o.fn(); }); observers.forEach(function (o) { o.fn(); });")
        XCTAssertEqual(page.json("posted.filter(function (m) { return m.type === 'theme'; })"), #"[{"type":"theme","value":null},{"type":"theme","value":"dark"}]"#)
    }

    func testEventsFromTheAppUpdateThePage() throws {
        let page = try ShellPage()
        try page.run(ShellScript.source(geometry: geometry, appearance: appearance, stylesheet: ""))
        try page.run(ShellScript.appearanceEvent(ShellAppearance(sidebar: "solid", transparency: 0.25, styles: ["translucent", "solid"])))
        XCTAssertEqual(page.json("kaesoShell.appearance"), #"{"sidebar":"solid","transparency":0.25,"styles":["translucent","solid"]}"#)
        XCTAssertEqual(page.string("attributes['data-shell-sidebar']"), "solid")

        XCTAssertEqual(page.string("properties['--k-shell-through']"), "0%")
        for (transparency, through) in [(0.5, "0%"), (0.75, "50%"), (1, "100%")] {
            try page.run(ShellScript.appearanceEvent(ShellAppearance(sidebar: "translucent", transparency: transparency, styles: ["translucent"])))
            XCTAssertEqual(page.string("properties['--k-shell-through']"), through)
        }

        try page.run(ShellScript.geometryEvent(ShellGeometry(titlebar: 60, leading: 160)))
        XCTAssertEqual(page.string("properties['--k-shell-titlebar']"), "60px")
        XCTAssertEqual(page.string("properties['--k-shell-leading']"), "160px")

        try page.run("selectors['[data-sidebar-root] [data-sidebar-collapse]'] = { click: function () { clicks += 1; } };")
        try page.run(ShellScript.toggleSidebarEvent(byPointer: false))
        XCTAssertEqual(page.string("String(clicks)"), "1")
    }

    // The panel's button only closes a panel over the page, and the page's opens it; a page without one leaves both to the panel's.
    func testTheWindowsSidebarButtonPressesTheConsolesThatFits() throws {
        let page = try ShellPage()
        try page.run(ShellScript.source(geometry: geometry, appearance: appearance, stylesheet: ""))
        let pressed = {
            try page.run("pressed = '';")
            try page.run(ShellScript.toggleSidebarEvent(byPointer: false))
            return page.string("pressed")
        }
        let hidden = "selectors['[data-panel-hidden]:not([data-panel-over])']"
        try page.run("""
        var pressed = "";
        function button(name) { return { click: function () { pressed += name; } }; }
        selectors['[data-sidebar-root] [data-sidebar-collapse]'] = button("panel");
        selectors['[data-sidebar-expand]'] = button("page");
        selectors['[data-phone-bar] button[aria-haspopup="dialog"]'] = button("bar");
        """)
        XCTAssertEqual(try pressed(), "panel", "a panel that shows is hidden, or put away")
        try page.run("\(hidden) = {};")
        XCTAssertEqual(try pressed(), "page", "a hidden panel comes")
        try page.run("delete selectors['[data-sidebar-expand]'];")
        XCTAssertEqual(try pressed(), "panel", "also on a page without a button of its own")
        try page.run("lg.matches = false; selectors['[data-app-frame=\"screen\"]'] = { getAttribute: function () { return null; } };")
        XCTAssertEqual(try pressed(), "bar", "an earlier console's narrow window has its bar")
    }

    func testThePageLearnsWhetherItsWindowIsInFront() throws {
        let page = try ShellPage()
        try page.run(ShellScript.source(geometry: geometry, appearance: appearance, active: false, stylesheet: ""))
        XCTAssertEqual(page.string("String('data-shell-inactive' in attributes)"), "true")
        try page.run(ShellScript.activeEvent(true))
        XCTAssertEqual(page.string("String('data-shell-inactive' in attributes)"), "false")
        try page.run(ShellScript.activeEvent(false))
        XCTAssertEqual(page.string("String('data-shell-inactive' in attributes)"), "true")
    }

    func testOnlyTheInstancesOwnPageLearnsThatTheAppIsOpenedAgain() throws {
        let page = try ShellPage()
        try page.run(ShellScript.openedEvent(at: instance))
        XCTAssertEqual(page.json("dispatched.map(function (e) { return e.type + ' ' + e.detail.type; })"), #"["kaeso:shell opened"]"#)
        let identityProvider = try ShellPage(origin: "https://login.example.org")
        try identityProvider.run(ShellScript.openedEvent(at: instance))
        XCTAssertEqual(identityProvider.json("dispatched"), "[]")
    }

    // A popup runs the script of the page that opened it, which its opening puts behind another window; nothing tells it later.
    func testAPopupNeverStartsDimmed() throws {
        let popup = try ShellPage()
        try popup.run("window.opener = {};")
        try popup.run(ShellScript.source(geometry: geometry, appearance: appearance, active: false, stylesheet: ""))
        XCTAssertEqual(popup.string("String('data-shell-inactive' in attributes)"), "false")
    }

    // The console says where its sidebar stands; an earlier one, which says nothing, has it from 64rem, and so has the card of a
    // page without a console until the app knows of the rail. A window the page opened goes by 64rem alone.
    func testTheTitleBarsLineIsThePagesWhereTheSidebarStandsBesideIt() throws {
        let beside = "String('data-shell-beside' in attributes)"
        let screen = { (nav: String) in "selectors['[data-app-frame=\"screen\"]'] = { getAttribute: function () { return \(nav); }, querySelector: function () { return null; } }; observers.forEach(function (o) { o.fn(); });" }
        for wide in [true, false] {
            let page = try ShellPage()
            try page.run("lg.matches = \(wide);")
            try page.run(ShellScript.source(geometry: geometry, appearance: appearance, instance: instance, stylesheet: ""))
            var geometry = geometry
            for (card, shown) in [(ShellGeometry.ShowsCard.never, wide), (.wide, wide), (.always, true)] {
                geometry.card = card
                try page.run(ShellScript.geometryEvent(geometry))
                XCTAssertEqual(page.string(beside), "\(shown)", "no console, the card \(card)")
            }
            try page.run(screen("null"))
            XCTAssertEqual(page.string(beside), "\(wide)", "an earlier console")
            try page.run("lg.matches = \(!wide); lg.change();")
            XCTAssertEqual(page.string(beside), "\(!wide)", "an earlier console in a window of another width")
            try page.run(screen("'phone'") + "lg.matches = false; lg.change();")
            XCTAssertEqual(page.string(beside), "false")
            try page.run(screen("'sidebar'"))
            XCTAssertEqual(page.string(beside), "true", "beside a rail at any width")
            try page.run(ShellScript.popupEvent)
            XCTAssertEqual(page.string(beside), "false", "in a window the page opened")
            try page.run(ShellScript.geometryEvent(geometry))
            XCTAssertEqual(page.string("String('data-shell-card' in attributes)"), "false", "which its pages fill")
            try page.run("delete selectors['[data-app-frame=\"screen\"]']; lg.matches = \(wide); lg.change();")
            XCTAssertEqual(page.string(beside), "\(wide)", "a page without a sidebar there")
        }
    }

    func testAskedToMeasureThePageReportsItsFrameAtOnceWithoutWaitingForAFrame() throws {
        let page = try ShellPage()
        try page.run(ShellScript.source(geometry: geometry, appearance: appearance, stylesheet: ""))
        let frames = "posted.filter(function (m) { return m.type === 'frame'; })"
        XCTAssertEqual(page.json(frames), "[]")
        try page.run(ShellScript.measureEvent)
        XCTAssertEqual(page.json(frames), #"[{"type":"frame","present":false,"collapsed":false,"over":false,"rail":false,"covered":false,"width":0,"panel":"","bare":false}]"#)
    }

    // WebKit holds animation frames back while the window moves between spaces, as on the way out of full screen.
    func testAChangeWhileAnimationFramesWaitStillReachesTheApp() throws {
        let page = try ShellPage()
        try page.run(ShellScript.source(geometry: geometry, appearance: appearance, stylesheet: ""))
        let frames = "posted.filter(function (m) { return m.type === 'frame'; }).map(function (m) { return m.present; })"
        let resize = "listeners.resize.forEach(function (fn) { fn(); });"
        try page.run(ShellScript.measureEvent)
        try page.run("selectors['[data-app-frame=\"screen\"]'] = { getAttribute: function () { return null; }, querySelector: function () { return null; } };" + resize)
        XCTAssertEqual(page.json(frames), "[false]", "no animation frame came")
        try page.run("runTimers();")
        XCTAssertEqual(page.json(frames), "[false,true]")
        try page.run("selectors['[data-app-frame=\"screen\"]'] = null;" + resize + "runTimers();")
        XCTAssertEqual(page.json(frames), "[false,true,false]", "the next change goes out too")
    }

    func testAPressInTheTitlebarBandAsksForADrag() throws {
        let page = try ShellPage()
        try page.run(ShellScript.source(geometry: geometry, appearance: appearance, instance: instance, stylesheet: ""))
        let drags = "String(posted.filter(function (m) { return m.type === 'drag'; }).length)"

        try page.run("press({ clientY: 20 });")
        XCTAssertEqual(page.string(drags), "1")
        try page.run("press({ clientY: 52 }); press({ clientY: 20, button: 2 }); press({ clientY: 20, metaKey: true }); press({ clientY: 20, interactive: true });")
        XCTAssertEqual(page.string(drags), "1")

        try page.run(ShellScript.geometryEvent(ShellGeometry(titlebar: 60, leading: 146)))
        try page.run("press({ clientY: 55 });")
        XCTAssertEqual(page.string(drags), "2")
    }

    func testAnotherSitesPageNeverAsksForADrag() throws {
        let page = try ShellPage(origin: "https://login.example.org")
        try page.run(ShellScript.source(geometry: geometry, appearance: appearance, instance: instance, stylesheet: ""))
        try page.run("press({ clientY: 20 });")
        XCTAssertEqual(page.string("String(posted.filter(function (m) { return m.type === 'drag'; }).length)"), "0")
    }

    // The library keeps its mark through a key with a modifier, but ⌥Tab moves the focus.
    func testATabWithAnyModifierShowsTheFocusAndNoOtherKeyDoes() throws {
        let page = try ShellPage()
        let marked = "String('data-k-pointer' in attributes)"
        try page.run(ShellScript.source(geometry: geometry, appearance: appearance, instance: instance, stylesheet: ""))
        try page.run("listeners.keydown.forEach(function (fn) { fn({ key: 'k', metaKey: true }); });")
        XCTAssertEqual(page.string(marked), "true")
        try page.run("listeners.keydown.forEach(function (fn) { fn({ key: 'Tab', altKey: true }); });")
        XCTAssertEqual(page.string(marked), "false")
    }
}

private final class ShellPage {
    let context: JSContext

    private static let dom = """
    var window = this;
    var location = { origin: "https://kaeso.example.com" };
    function URL(href) {
      var start = /^([a-z][a-z0-9+.-]*:[/][/][^/?#]+)/i.exec(href);
      if (!start) throw new TypeError("Invalid URL");
      this.origin = start[1].toLowerCase();
    }
    var posted = [], dispatched = [], listeners = {}, documentListeners = {}, observers = [], attributes = {}, properties = {}, selectors = {}, clicks = 0;
    window.webkit = { messageHandlers: { kaesoShell: { postMessage: function (m) { posted.push(JSON.parse(JSON.stringify(m))); } } } };
    window.addEventListener = function (type, fn) { (listeners[type] = listeners[type] || []).push(fn); };
    window.dispatchEvent = function (e) { dispatched.push(e); (listeners[e.type] || []).forEach(function (fn) { fn(e); }); return true; };
    var lg = { matches: true, addEventListener: function (type, fn) { lg.change = fn; } };
    window.matchMedia = function () { return lg; };
    window.requestAnimationFrame = function () { return 0; };
    var timers = [];
    window.setTimeout = function (fn) { timers.push(fn); return timers.length; };
    function runTimers() { var due = timers; timers = []; due.forEach(function (fn) { fn(); }); }
    function CustomEvent(type, init) { this.type = type; this.detail = init && init.detail; }
    function Element() {}
    function CSSStyleSheet() { this.text = null; }
    CSSStyleSheet.prototype.replaceSync = function (text) { this.text = text; };
    function MutationObserver(fn) { this.fn = fn; observers.push(this); }
    MutationObserver.prototype.observe = function () {};
    function ResizeObserver() {}
    ResizeObserver.prototype.observe = function () {};
    ResizeObserver.prototype.unobserve = function () {};
    function getComputedStyle() { return { backgroundColor: "" }; }
    var document = {
      documentElement: {
        setAttribute: function (k, v) { attributes[k] = String(v); },
        toggleAttribute: function (k, on) { if (on) attributes[k] = ""; else delete attributes[k]; },
        getAttribute: function (k) { return k in attributes ? attributes[k] : null; },
        hasAttribute: function (k) { return k in attributes; },
        removeAttribute: function (k) { delete attributes[k]; },
        style: { setProperty: function (k, v) { properties[k] = v; } }
      },
      adoptedStyleSheets: [],
      addEventListener: function (type, fn) { (documentListeners[type] = documentListeners[type] || []).push(fn); },
      querySelector: function (s) { return selectors[s] || null; }
    };
    function press(options) {
      var target = Object.create(Element.prototype);
      target.closest = function () { return options.interactive ? target : null; };
      target.matches = function () { return false; };
      target.getBoundingClientRect = function () { return { left: 0, top: 0 }; };
      var event = { button: options.button || 0, clientX: 0, clientY: options.clientY, metaKey: !!options.metaKey, ctrlKey: false, shiftKey: false, altKey: false, target: target };
      (documentListeners.mousedown || []).forEach(function (fn) { fn(event); });
    }
    """

    init(origin: String = "https://kaeso.example.com") throws {
        context = try XCTUnwrap(JSContext())
        try run(Self.dom)
        try run("location.origin = \(ShellScript.literal(origin));")
    }

    func run(_ script: String) throws {
        context.evaluateScript(script)
        if let exception = context.exception {
            context.exception = nil
            throw NSError(domain: "ShellPage", code: 1, userInfo: [NSLocalizedDescriptionKey: exception.toString() ?? "exception"])
        }
    }

    func string(_ expression: String) -> String? {
        context.evaluateScript(expression)?.toString()
    }

    func json(_ expression: String) -> String? {
        context.evaluateScript("JSON.stringify(\(expression))")?.toString()
    }
}
