import AppKit
import UserNotifications

struct LocalNotice: Equatable, Sendable {
    var install: InstallName
    var title: String
    var text: String
}

@MainActor
protocol NoticeBoard: AnyObject {
    // Whether the person lets the app show notifications; the Mac asks them the first time.
    func isAllowed() async -> Bool
    func post(_ notice: LocalNotice) async
}

// Tells somebody who waited elsewhere that a set-up or an update has ended. The Mac asks for the right to notify at that moment
// and not before, when it is clear what for.
@MainActor
final class LocalNotices {
    // Whether the window in front shows how this install is, so there is nothing to tell.
    var isSeen: (InstallName) -> Bool = { _ in false }
    private let board: any NoticeBoard

    init(board: any NoticeBoard) {
        self.board = board
    }

    func finished(_ work: LocalWork, called title: String, hasAccount: Bool) {
        guard work.isWaitedFor, !work.isAutomatic else { return }
        switch work.kind {
        case .setUp, .start, .open, .restart:
            let text = hasAccount ? String(localized: "“\(title)” is running on this Mac.") : String(localized: "Create your account to get started.")
            tell(LocalNotice(install: work.name, title: String(localized: "Kaeso is ready"), text: text))
        case .update:
            tell(LocalNotice(install: work.name, title: String(localized: "Kaeso is up to date"), text: String(localized: "“\(title)” is running on this Mac.")))
        case .stop, .servers, .remove: break
        }
    }

    func failed(_ work: LocalWork, _ words: FailureWords) {
        guard work.isWaitedFor, !work.isAutomatic else { return }
        tell(LocalNotice(install: work.name, title: words.title, text: words.text.replacing("\n", with: " ")))
    }

    private func tell(_ notice: LocalNotice) {
        guard !isSeen(notice.install) else { return }
        NSApp.requestUserAttention(.informationalRequest)
        Task {
            guard await board.isAllowed(), !isSeen(notice.install) else { return }
            await board.post(notice)
        }
    }
}

@MainActor
final class NotificationCentre: NSObject, NoticeBoard, UNUserNotificationCenterDelegate {
    var open: @MainActor @Sendable (InstallName) -> Void = { _ in }
    private nonisolated static let install = "install"

    // From the launch on, since a click on a notification can be what launches the app.
    func attend() { UNUserNotificationCenter.current().delegate = self }

    func isAllowed() async -> Bool {
        (try? await UNUserNotificationCenter.current().requestAuthorization(options: [.alert, .sound])) ?? false
    }

    func post(_ notice: LocalNotice) async {
        let content = UNMutableNotificationContent()
        content.title = notice.title
        content.body = notice.text
        content.sound = .default
        content.userInfo = [Self.install: notice.install.text]
        // The install's name as the identifier: what happened last takes the place of what happened before.
        try? await UNUserNotificationCenter.current().add(UNNotificationRequest(identifier: notice.install.text, content: content, trigger: nil))
    }

    nonisolated func userNotificationCenter(_ center: UNUserNotificationCenter, willPresent notification: UNNotification) async -> UNNotificationPresentationOptions {
        [.banner, .list, .sound]
    }

    nonisolated func userNotificationCenter(_ center: UNUserNotificationCenter, didReceive response: UNNotificationResponse) async {
        guard let name = (response.notification.request.content.userInfo[Self.install] as? String).flatMap(InstallName.init) else { return }
        await open(name)
    }
}
