import XCTest
@testable import Kaeso

final class LocalizationTests: XCTestCase {
    private let bundle = Bundle(for: AppDelegate.self)
    private let translations = ["de", "zh-Hans"]
    private let sameInEveryLanguage: Set<String> = ["OK", "Name", "Port", "Domain"]

    private func table(_ name: String, _ language: String) throws -> [String: String] {
        let url = try XCTUnwrap(bundle.url(forResource: name, withExtension: "strings", subdirectory: nil, localization: language), "\(language).lproj/\(name).strings")
        return try XCTUnwrap(NSDictionary(contentsOf: url) as? [String: String], url.path)
    }

    private func placeholders(_ text: String) -> [String] {
        let pattern = try! NSRegularExpression(pattern: #"%(\d+\$)?(@|lld|ld|d|f|\.\d+f)"#)
        return pattern.matches(in: text, range: NSRange(text.startIndex..., in: text)).map { (text as NSString).substring(with: $0.range) }.sorted()
    }

    private func matches(_ pattern: String, _ text: String) -> Bool {
        text.range(of: pattern, options: .regularExpression) != nil
    }

    func testTheAppSpeaksEnglishGermanAndChinese() {
        XCTAssertEqual(bundle.developmentLocalization, "en")
        XCTAssertTrue(Set(bundle.localizations).isSuperset(of: translations), "\(bundle.localizations)")
        XCTAssertEqual(bundle.object(forInfoDictionaryKey: "CFBundleLocalizations") as? [String], ["en", "de", "zh-Hans"])
        XCTAssertEqual(Bundle.preferredLocalizations(from: bundle.localizations, forPreferences: ["de-AT"]).first, "de")
        XCTAssertEqual(Bundle.preferredLocalizations(from: bundle.localizations, forPreferences: ["zh-Hans-CN"]).first, "zh-Hans")
    }

    // English is the source: its keys are its text, so it needs no table of its own.
    func testEveryStringHasGermanAndChinese() throws {
        let german = try table("Localizable", "de")
        let chinese = try table("Localizable", "zh-Hans")
        XCTAssertGreaterThan(german.count, 60)
        XCTAssertEqual(Set(german.keys), Set(chinese.keys))
        for (language, translated) in [("de", german), ("zh-Hans", chinese)] {
            for (key, value) in translated where !key.isEmpty {
                XCTAssertFalse(value.trimmingCharacters(in: .whitespaces).isEmpty, "“\(key)” has no \(language) translation")
                if !sameInEveryLanguage.contains(key) {
                    XCTAssertNotEqual(value, key, "“\(key)” is still English in \(language)")
                }
                XCTAssertEqual(placeholders(value), placeholders(key), "“\(key)” in \(language): \(value)")
            }
        }
    }

    func testTheMenusUseTheMacsOwnWords() throws {
        let german = try table("Localizable", "de")
        let chinese = try table("Localizable", "zh-Hans")
        let expected: [String: (String, String)] = [
            "File": ("Ablage", "文件"),
            "Edit": ("Bearbeiten", "编辑"),
            "View": ("Darstellung", "显示"),
            "Window": ("Fenster", "窗口"),
            "Help": ("Hilfe", "帮助"),
            "History": ("Verlauf", "历史记录"),
            "Back": ("Zurück", "后退"),
            "Forward": ("Vorwärts", "前进"),
            "Settings…": ("Einstellungen …", "设置…"),
            "Undo": ("Widerrufen", "撤销"),
            "Copy": ("Kopieren", "拷贝"),
            "Paste": ("Einsetzen", "粘贴"),
            "Select All": ("Alles auswählen", "全选"),
            "Find…": ("Suchen …", "查找…"),
            "Find Next": ("Weitersuchen", "查找下一个"),
            "Spelling and Grammar": ("Rechtschreibung und Grammatik", "拼写和语法"),
            "Start Speaking": ("Sprachausgabe starten", "开始朗读"),
            "Minimize": ("Im Dock ablegen", "最小化"),
            "Bring All to Front": ("Alle nach vorne bringen", "前置全部窗口"),
            "Enter Full Screen": ("Vollbildmodus aktivieren", "进入全屏幕"),
            "Open in Browser": ("Im Browser öffnen", "在浏览器中打开"),
            "Switch Instance…": ("Instanz wechseln …", "切换实例…"),
            "Quit Kaeso": ("Kaeso beenden", "退出 Kaeso"),
            "OK": ("OK", "好"),
            "Not found": ("Nicht gefunden", "未找到"),
        ]
        for (key, (de, zh)) in expected {
            XCTAssertEqual(german[key], de, key)
            XCTAssertEqual(chinese[key], zh, key)
        }
    }

    func testTheEllipsisFollowsEachLanguage() throws {
        let german = try table("Localizable", "de")
        let chinese = try table("Localizable", "zh-Hans")
        for key in german.keys where key.hasSuffix("…") {
            XCTAssertTrue(german[key]?.hasSuffix(" …") ?? false, "German puts a space before the ellipsis: \(german[key] ?? key)")
            XCTAssertTrue(chinese[key]?.hasSuffix("…") ?? false, chinese[key] ?? key)
            XCTAssertFalse(chinese[key]?.hasSuffix(" …") ?? true, chinese[key] ?? key)
        }
    }

    func testEnglishUsesTypographicQuotesAndOneCasingPerPhrase() throws {
        let keys = try table("Localizable", "de").keys
        for key in keys {
            XCTAssertFalse(key.contains("'") || key.contains("\""), "“\(key)” needs ’ or “ ”")
        }
        let twins = Dictionary(grouping: keys) { $0.lowercased() }.values.filter { $0.count > 1 }.map { $0.sorted() }
        XCTAssertEqual(twins, [], "one phrase, two casings")
    }

    func testGermanIsFormalAndQuotesTheGermanWay() throws {
        for (key, value) in try table("Localizable", "de") {
            XCTAssertFalse(matches(#"(?i)\b(du|dich|dir|dein|deine|deinen|deiner)\b"#, value), "\(key): \(value)")
            XCTAssertFalse(value.contains("\""), "\(key): \(value)")
            XCTAssertFalse(value.contains("“") && !value.contains("„"), "\(key): \(value)")
        }
    }

    func testChineseIsPoliteAndUsesFullWidthPunctuation() throws {
        for (key, value) in try table("Localizable", "zh-Hans") {
            XCTAssertFalse(value.contains("你"), "\(key): \(value)")
            XCTAssertFalse(value.contains("\""), "\(key): \(value)")
            XCTAssertFalse(matches(#"\p{Han}[,.:;?!()]|[,.:;?!()]\p{Han}"#, value), "\(key): \(value)")
            XCTAssertFalse(matches(#"\p{Han}[A-Za-z0-9%]|[A-Za-z0-9@]\p{Han}"#, value), "Chinese and Latin need a space between them: \(value)")
        }
    }

    func testFormatsTakeTheirValueInEachLanguage() throws {
        let german = try table("Localizable", "de")
        let chinese = try table("Localizable", "zh-Hans")
        XCTAssertEqual(String(format: try XCTUnwrap(german["Add %@"]), "kaeso.example.com"), "kaeso.example.com hinzufügen")
        XCTAssertEqual(String(format: try XCTUnwrap(chinese["Add %@"]), "kaeso.example.com"), "添加 kaeso.example.com")
        XCTAssertEqual(String(format: try XCTUnwrap(german["Remove “%@”?"]), "Production"), "„Production“ entfernen?")
        XCTAssertEqual(String(format: try XCTUnwrap(chinese["Remove “%@”?"]), "Production"), "要移除“Production”吗？")
        XCTAssertEqual(String(format: try XCTUnwrap(german["%lld of %lld matches"]), 3, 12), "3 von 12 Treffer")
        XCTAssertEqual(String(format: try XCTUnwrap(chinese["%lld of %lld matches"]), 3, 12), "3/12 个匹配项")
        XCTAssertEqual(String(format: try XCTUnwrap(german["%lld matches"]), 12), "12 Treffer")
        XCTAssertEqual(String(format: try XCTUnwrap(chinese["%lld matches"]), 12), "12 个匹配项")
    }

    func testTheInfoPlistIsTranslated() throws {
        let english = bundle.object(forInfoDictionaryKey: "NSMicrophoneUsageDescription") as? String
        XCTAssertNotNil(english)
        for language in translations {
            let info = try table("InfoPlist", language)
            let microphone = try XCTUnwrap(info["NSMicrophoneUsageDescription"], language)
            XCTAssertNotEqual(microphone, english)
            XCTAssertTrue(microphone.contains("Kaeso"), microphone)
            XCTAssertNotEqual(info["NSHumanReadableCopyright"], bundle.object(forInfoDictionaryKey: "NSHumanReadableCopyright") as? String)
        }
        XCTAssertEqual(try table("InfoPlist", "de")["NSMicrophoneUsageDescription"], "Kaeso verwendet das Mikrofon, wenn Sie im Playground einen Prompt aufnehmen.")
    }
}
