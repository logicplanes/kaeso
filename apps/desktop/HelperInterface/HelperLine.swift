import Foundation
import os

// NSXPCConnection isn't Sendable, and its handlers come on queues of its own; every use of one goes through this lock.
final class HelperLine: Sendable {
    private let connection: OSAllocatedUnfairLock<NSXPCConnection?>

    init(_ connection: NSXPCConnection) {
        self.connection = OSAllocatedUnfairLock(uncheckedState: connection)
    }

    func use(_ body: (NSXPCConnection) -> Void) {
        connection.withLockUnchecked { connection in
            if let connection { body(connection) }
        }
    }

    // Invalidating calls the invalidation handler, which may come back here, so it happens outside the lock.
    func close() {
        let open = connection.withLockUnchecked { connection in
            defer { connection = nil }
            return connection
        }
        open?.invalidate()
    }
}
