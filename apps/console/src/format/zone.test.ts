import { afterEach, describe, expect, it } from "vitest";
import { setFormatTimeZone } from "@logicplanes/kaeso-ui/format";
import { dayEnd, dayIn, dayKey, dayStart, hourStart, inZone, timeIn, yearOf } from "./zone";

afterEach(() => setFormatTimeZone(undefined));

describe("the instance time zone", () => {
  it("decides the day and the year of a moment", () => {
    const at = new Date("2026-12-31T23:30:00Z");
    setFormatTimeZone("Asia/Tokyo");
    expect(inZone()).toEqual({ timeZone: "Asia/Tokyo" });
    expect(dayKey(at)).toBe("2027-01-01");
    expect(yearOf(at)).toBe("2027");
    setFormatTimeZone("America/New_York");
    expect(dayKey(at)).toBe("2026-12-31");
  });

  it("goes by this computer's clocks for a zone the browser doesn't know yet", () => {
    const at = new Date(2026, 9, 14, 9, 30);
    expect([dayIn("America/Not_Yet")(at), timeIn("America/Not_Yet")(at)]).toEqual(["2026-10-14", "09:30"]);
  });

  it("adds nothing without a zone", () => {
    expect(inZone()).toEqual({});
  });

  it("starts and ends a day at midnight in the zone, across a change of offset", () => {
    setFormatTimeZone("Asia/Tokyo");
    expect([dayStart("2026-10-14"), dayEnd("2026-10-14")]).toEqual(["2026-10-13T15:00:00.000Z", "2026-10-14T15:00:00.000Z"]);
    setFormatTimeZone("America/New_York");
    expect([dayStart("2026-11-01"), dayEnd("2026-11-01")]).toEqual(["2026-11-01T04:00:00.000Z", "2026-11-02T05:00:00.000Z"]);
    setFormatTimeZone("Europe/Berlin");
    expect([dayStart("2026-03-29"), dayEnd("2026-03-29")]).toEqual(["2026-03-28T23:00:00.000Z", "2026-03-29T22:00:00.000Z"]);
    setFormatTimeZone("UTC");
    expect([dayStart("2026-12-31"), dayEnd("2026-12-31")]).toEqual(["2026-12-31T00:00:00.000Z", "2027-01-01T00:00:00.000Z"]);
  });

  it.each([
    ["America/Santiago", "2026-09-05", "2026-09-05T04:00:00.000Z", "2026-09-06T04:00:00.000Z"],
    ["America/Santiago", "2026-09-06", "2026-09-06T04:00:00.000Z", "2026-09-07T03:00:00.000Z"],
    ["America/Havana", "2026-03-08", "2026-03-08T05:00:00.000Z", "2026-03-09T04:00:00.000Z"],
    ["Atlantic/Azores", "2026-03-29", "2026-03-29T01:00:00.000Z", "2026-03-30T00:00:00.000Z"],
    ["Africa/Cairo", "2026-04-24", "2026-04-23T22:00:00.000Z", "2026-04-24T21:00:00.000Z"],
  ])("starts a day at 1:00 where the clocks skip midnight, in %s on %s", (zone, day, start, end) => {
    setFormatTimeZone(zone);
    expect([dayStart(day), dayEnd(day)]).toEqual([start, end]);
  });

  it.each([
    ["Europe/Berlin", "2026-03-29", "2026-03-28T23:00:00.000Z", "2026-03-29T22:00:00.000Z"],
    ["Europe/Berlin", "2026-10-25", "2026-10-24T22:00:00.000Z", "2026-10-25T23:00:00.000Z"],
    ["Europe/Berlin", "2026-12-31", "2026-12-30T23:00:00.000Z", "2026-12-31T23:00:00.000Z"],
    ["Asia/Kolkata", "2026-10-07", "2026-10-06T18:30:00.000Z", "2026-10-07T18:30:00.000Z"],
    ["Asia/Kathmandu", "2026-10-07", "2026-10-06T18:15:00.000Z", "2026-10-07T18:15:00.000Z"],
  ])("starts a day at midnight in %s on %s", (zone, day, start, end) => {
    setFormatTimeZone(zone);
    expect([dayStart(day), dayEnd(day)]).toEqual([start, end]);
  });

  it.each([
    ["Asia/Kolkata", "2026-10-07T12:29:00.000Z", "2026-10-07T11:30:00.000Z"],
    ["Asia/Kathmandu", "2026-10-07T12:15:00.000Z", "2026-10-07T12:15:00.000Z"],
    ["America/St_Johns", "2026-01-07T12:29:00.000Z", "2026-01-07T11:30:00.000Z"],
    ["Europe/Berlin", "2026-10-07T12:59:00.000Z", "2026-10-07T12:00:00.000Z"],
  ])("begins an hour when the clocks show a full one, in %s at %s", (zone, at, start) => {
    setFormatTimeZone(zone);
    expect(new Date(hourStart(Date.parse(at))).toISOString()).toBe(start);
  });

  it("starts a day at the viewer's midnight without a zone", () => {
    expect(dayStart("2026-10-14")).toBe(new Date(2026, 9, 14).toISOString());
    expect(dayEnd("2026-10-14")).toBe(new Date(2026, 9, 15).toISOString());
  });
});
