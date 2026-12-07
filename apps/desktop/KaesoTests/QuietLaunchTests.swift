import AppKit
import XCTest
@testable import Kaeso

// The app delegate builds the updater, and with it the quiet installer, as the app launches. 0.7.8 built it before
// NSApplication.shared, while NSApp was still nil, and crashed on every launch at any hour. These tests take NSApp away
// to stand in for that moment: nothing else runs on the main thread meanwhile, and it comes back before the test goes on.
@MainActor
final class QuietLaunchTests: XCTestCase {
    private struct Day {
        let zone: String
        let year: Int, month: Int, day: Int
        let minutes: Int
    }

    // Each day in its own time zone, with the minutes it has: a change to or from daylight saving time takes an hour, or
    // on Lord Howe Island half an hour, from the day or adds it to it.
    private let days = [
        Day(zone: "Europe/Berlin", year: 2026, month: 12, day: 7, minutes: 1440),
        Day(zone: "Europe/Berlin", year: 2026, month: 3, day: 29, minutes: 1380),
        Day(zone: "Europe/Berlin", year: 2026, month: 10, day: 25, minutes: 1500),
        // Brazil had daylight saving time until 2019. Its clocks went from 23:59 to 01:00, so this day had no midnight.
        Day(zone: "America/Sao_Paulo", year: 2018, month: 11, day: 4, minutes: 1380),
        Day(zone: "America/Sao_Paulo", year: 2019, month: 2, day: 16, minutes: 1500),
        Day(zone: "America/Sao_Paulo", year: 2026, month: 12, day: 7, minutes: 1440),
        Day(zone: "Asia/Kolkata", year: 2026, month: 12, day: 7, minutes: 1440),
        Day(zone: "Asia/Kathmandu", year: 2026, month: 12, day: 7, minutes: 1440),
        Day(zone: "America/St_Johns", year: 2026, month: 3, day: 8, minutes: 1380),
        Day(zone: "America/St_Johns", year: 2026, month: 11, day: 1, minutes: 1500),
        Day(zone: "Australia/Lord_Howe", year: 2026, month: 4, day: 5, minutes: 1470),
        Day(zone: "Australia/Lord_Howe", year: 2026, month: 10, day: 4, minutes: 1410),
        Day(zone: "Pacific/Chatham", year: 2026, month: 4, day: 5, minutes: 1500),
        Day(zone: "Pacific/Kiritimati", year: 2026, month: 12, day: 7, minutes: 1440),
        Day(zone: "Pacific/Pago_Pago", year: 2026, month: 12, day: 7, minutes: 1440),
        Day(zone: "UTC", year: 2026, month: 12, day: 7, minutes: 1440),
    ]

    private let calendars: [(Calendar.Identifier, String)] = [
        (.gregorian, "en_US"),
        (.gregorian, "de_DE"),
        (.buddhist, "th_TH"),
        (.japanese, "ja_JP"),
        (.islamic, "ar_SA"),
        (.islamicUmmAlQura, "ar_SA"),
        (.persian, "fa_IR"),
        (.hebrew, "he_IL"),
    ]

    // The app is in the background with a window on screen, and nobody touches the Mac from the start on.
    @MainActor private final class Mac {
        var moment = QuietInstaller.Moment(active: false, idle: 0, onScreen: true)
        var installs = 0
    }

    private func beforeTheAppExists(_ build: () -> Void) {
        let app = NSApp
        NSApp = nil
        defer { NSApp = app }
        build()
    }

    // Every minute of the day as the calendar counts it, in the day's own time zone.
    private func minutes(of day: Day, in identifier: Calendar.Identifier, locale: String) throws -> (Calendar, [Date]) {
        var gregorian = Calendar(identifier: .gregorian)
        gregorian.timeZone = try XCTUnwrap(TimeZone(identifier: day.zone))
        let noon = try XCTUnwrap(gregorian.date(from: DateComponents(year: day.year, month: day.month, day: day.day, hour: 12)))
        var calendar = Calendar(identifier: identifier)
        calendar.timeZone = gregorian.timeZone
        calendar.locale = Locale(identifier: locale)
        let interval = try XCTUnwrap(calendar.dateInterval(of: .day, for: noon))
        return (calendar, Array(stride(from: interval.start, to: interval.end, by: 60)))
    }

    private func label(_ date: Date, _ calendar: Calendar) -> String {
        let style = Date.FormatStyle(date: .complete, time: .complete, locale: calendar.locale ?? .current, calendar: calendar, timeZone: calendar.timeZone)
        return "\(date.formatted(style)) (\(calendar.identifier), \(calendar.timeZone.identifier))"
    }

    private func everyMinute(_ check: (Day, Calendar, Date) async throws -> Void) async throws {
        let zone = NSTimeZone.default
        defer { NSTimeZone.default = zone }
        for day in days {
            NSTimeZone.default = try XCTUnwrap(TimeZone(identifier: day.zone))
            for (identifier, locale) in calendars {
                let (calendar, minutes) = try minutes(of: day, in: identifier, locale: locale)
                XCTAssertEqual(minutes.count, day.minutes, "\(day.zone) \(day.year)-\(day.month)-\(day.day), \(identifier) calendar")
                for minute in minutes { try await check(day, calendar, minute) }
            }
        }
    }

    func testTheUpdaterCanBeBuiltBeforeTheAppExists() {
        beforeTheAppExists {
            _ = Updates()
            _ = QuietInstaller(center: NotificationCenter(), every: nil)
        }
        XCTAssertNotNil(NSApp)
    }

    func testTheAppStartsAtEveryMinuteOfTheDayInEveryTimeZoneAndCalendar() async throws {
        var built = 0
        try await everyMinute { _, _, minute in
            beforeTheAppExists { _ = QuietInstaller(now: { minute }, center: NotificationCenter(), every: nil) }
            built += 1
        }
        XCTAssertEqual(built, days.map(\.minutes).reduce(0, +) * calendars.count)
    }

    // The rule counts how long the app has been away and nobody at the Mac, never the time of day, so a clock that
    // jumps for daylight saving time neither brings an update forward nor holds it back.
    func testAnUpdateWaitsTheSameAtEveryMinuteOfTheDayInEveryTimeZoneAndCalendar() async throws {
        try await everyMinute { _, calendar, start in
            let clock = SteppingClock(start)
            let mac = Mac()
            let installer = QuietInstaller(now: clock.reading, moment: { mac.moment }, center: NotificationCenter(), every: nil)
            installer.ready { mac.installs += 1 }
            for (seconds, expected) in [(599.0, 0), (1, 0), (300, 1)] {
                clock.advance(by: seconds)
                mac.moment.idle += seconds
                await installer.tick()
                XCTAssertEqual(mac.installs, expected, "\(Int(mac.moment.idle)) s after \(label(start, calendar))")
            }
        }
    }

    func testTheLocalesShowBothTwelveAndTwentyFourHourClocks() {
        let hours = Set(calendars.map { DateFormatter.dateFormat(fromTemplate: "j", options: 0, locale: Locale(identifier: $0.1))?.contains("a") == true })
        XCTAssertEqual(hours, [true, false])
    }
}
