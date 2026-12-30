import { describe, expect, it } from "vitest";
import { setFormatTimeZone } from "@logicplanes/kaeso-ui/format";
import { updateSettings } from "~/test/fixtures/instance-account";
import { dayText, outSince, updatingSince, whenChecked, whenText, windowForReader } from "./update-when";

const local = (day: number, hour: number, year = 2026) => new Date(year, 9, day, hour).toISOString();

describe("when", () => {
  const evening = new Date(2026, 9, 15, 23, 30);

  it("counts days by the calendar, says tonight for the small hours, and names the date where none of them says it", () => {
    expect(whenText(local(16, 3), evening)).toBe("tonight at 03:00");
    expect(whenText(local(15, 3), new Date(2026, 9, 15, 1))).toBe("tonight at 03:00");
    expect(whenText(local(15, 3), evening), "it is over").toBe("today at 03:00");
    expect(whenText(local(16, 14), evening)).toBe("tomorrow at 14:00");
    expect(whenText(local(17, 3), evening)).toBe("on 17 Oct 2026, 03:00");
    expect(whenChecked(local(14, 18), evening)).toBe("yesterday at 18:00");
    expect(whenChecked(local(12, 18), evening)).toBe("on 12 Oct 2026, 18:00");
  });

  it("never puts a check that is over in the future, where the server's clock is ahead", () => {
    expect(whenChecked(local(16, 14), evening)).toBe("today at 23:30");
  });

  it.each([
    [2, 0, "tomorrow at 03:00"],
    [3, 30, "tomorrow at 03:00"],
    [12, 0, "tomorrow at 03:00"],
    [20, 0, "tonight at 03:00"],
  ])("calls the next day's 03:00 tonight only once it is evening: at %i:%i", (hour, minute, says) => {
    expect(whenText(local(16, 3), new Date(2026, 9, 15, hour, minute))).toBe(says);
  });

  it("says when a check in the same night was, without calling it tonight", () => {
    expect(whenChecked(local(15, 2), new Date(2026, 9, 15, 3, 30))).toBe("today at 02:00");
  });

  it("gives the window by the reader's clock only where it isn't the install's, with its day where that is another one", () => {
    const at = new Date(2026, 9, 16, 3);
    const settings = (schedule: object, next: string | null = at.toISOString()) =>
      updateSettings({ schedule: { ...updateSettings().schedule, ...schedule }, next_auto_update_at: next });
    expect(windowForReader(settings({ hour: 3 }))).toBeNull();
    expect(windowForReader(settings({ hour: 1 }))).toBe("03:00");
    expect(windowForReader(settings({ frequency: "weekly", weekday: "friday", hour: 3 }))).toBeNull();
    expect(windowForReader(settings({ frequency: "weekly", weekday: "thursday", hour: 22 }))).toBe("Friday 03:00");
    expect(windowForReader(settings({ hour: 1 }, null))).toBeNull();
  });

  it("keeps to the install's time zone wherever the reader is, as every time in the console", () => {
    setFormatTimeZone("Asia/Tokyo");
    const now = new Date("2026-10-15T09:30:00Z"); // 18:30 there
    expect(whenText("2026-10-15T18:00:00Z", now)).toBe("tonight at 03:00");
    expect(whenText("2026-10-16T18:00:00Z", now)).toBe("on 17 Oct 2026, 03:00");
    expect(outSince("2026-10-15T00:12:00Z", now)).toBe("Out since today, 09:12");
    expect(dayText("2026-10-14T18:00:00Z", now)).toBe("Today, 03:00 GMT+9");
    expect(updatingSince("2026-10-15T09:20:00Z", now)).toBe("Updating since 18:20");
    expect(dayText("2025-12-31T18:00:00Z", now)).toBe("1 Jan");
  });

  it("says since when a release is out and an update runs, shortest where it is today", () => {
    expect(outSince(local(15, 8), evening)).toBe("Out since today, 08:00");
    expect(outSince(local(12, 8), evening)).toBe("Out since 12 Oct 2026");
    expect(updatingSince(local(15, 23), evening)).toBe("Updating since 23:00");
    expect(updatingSince(local(14, 23), evening)).toBe("Updating since 14 Oct 2026, 23:00");
  });

  it("names a past day without its year, unless it was another one", () => {
    expect(dayText(local(15, 3), evening)).toBe("Today, 03:00");
    expect(dayText(local(14, 3), evening)).toBe("14 Oct");
    expect(dayText(local(14, 3, 2025), evening)).toBe("14 Oct 2025");
  });
});
