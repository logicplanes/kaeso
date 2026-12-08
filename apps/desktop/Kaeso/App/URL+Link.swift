import Foundation

extension URL {
    // An address written in the code. LinkTests checks that every one reads back as written, so the fallback, there only
    // so a typo can't crash the app at launch, never opens.
    init(link: StaticString) {
        self = URL(string: "\(link)") ?? URL(filePath: "/")
    }
}
