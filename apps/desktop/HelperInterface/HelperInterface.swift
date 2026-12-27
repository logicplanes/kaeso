import Foundation

// One connection carries one run: the app hears the command's lines as they come, the reply says how it ended, and closing the
// connection cancels it.
@objc protocol HelperService {
    func run(_ call: Data, reply: @escaping @Sendable (Int32) -> Void)
    func cancel()
}

@objc protocol HelperListening {
    // The reply is the app's word that it took the lines; the helper reads on only then, so a flood of log lines waits in the
    // command's pipe instead of in memory.
    func received(_ lines: Data, taken: @escaping @Sendable () -> Void)
}

enum HelperEnd {
    static let refused: Int32 = -1
    static let notStarted: Int32 = -2
}
