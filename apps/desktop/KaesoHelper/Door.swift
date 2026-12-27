import Foundation

// Lets in the app this helper lies in and nobody else. The system checks the rule against the signature of whoever sends a
// message and drops the connection before the helper sees one that doesn't fit; without a rule nobody gets in.
final class Door: NSObject, NSXPCListenerDelegate, Sendable {
    let rule: String?

    init(rule: String?) {
        self.rule = rule
    }

    func listener(_ listener: NSXPCListener, shouldAcceptNewConnection connection: NSXPCConnection) -> Bool {
        guard let rule else { return false }
        // Set on each connection: the listener's own method for all of them crashes on a listener from NSXPCListener.service().
        connection.setCodeSigningRequirement(rule)
        let desk = Desk(connection: connection)
        connection.exportedInterface = NSXPCInterface(with: HelperService.self)
        connection.remoteObjectInterface = NSXPCInterface(with: HelperListening.self)
        connection.exportedObject = desk
        connection.invalidationHandler = { desk.close() }
        connection.resume()
        return true
    }
}
