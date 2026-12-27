import Foundation

signal(SIGPIPE, SIG_IGN)

let listener = NSXPCListener.service()
let door = Door(rule: PeerRule.requirement())
listener.delegate = door
withExtendedLifetime(door) { listener.resume() }
