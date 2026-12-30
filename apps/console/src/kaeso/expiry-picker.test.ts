import { setFormatTimeZone } from "@logicplanes/kaeso-ui/format";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { expiryDayDisabled, expiryRequest, longestLifetime } from "./expiry-picker";

describe("the expiry picker's days", () => {
  beforeEach(() => setFormatTimeZone("UTC"));
  afterEach(() => setFormatTimeZone(undefined));
  const now = Date.parse("2026-11-15T04:00:00Z");

  it("offers no day whose start has passed, wherever the browser is", () => {
    expect(expiryDayDisabled("2026-11-14", now, null)).toBe(true);
    expect(expiryDayDisabled("2026-11-15", now, null)).toBe(true);
    expect(expiryDayDisabled("2026-11-16", now, null)).toBe(false);
  });

  it("goes by the install's midnight, in winter and in summer", () => {
    setFormatTimeZone("Europe/Berlin");
    for (const [at, today, tomorrow] of [
      ["2026-01-14T23:30:00Z", "2026-01-15", "2026-01-16"],
      ["2026-07-14T22:30:00Z", "2026-07-15", "2026-07-16"],
    ] as const) {
      expect(expiryDayDisabled(today, Date.parse(at), null)).toBe(true);
      expect(expiryDayDisabled(tomorrow, Date.parse(at), null)).toBe(false);
    }
    // Before it, that day can still be chosen.
    expect(expiryDayDisabled("2026-07-15", Date.parse("2026-07-14T21:30:00Z"), null)).toBe(false);
    expect(expiryRequest("date", new Date(2026, 6, 15))).toEqual({ expires_on: "2026-07-15", time_zone: "instance" });
  });

  it("measures the policy's maximum to the day's start", () => {
    const latest = now + 10 * 86_400_000;
    expect(expiryDayDisabled("2026-11-25", now, latest)).toBe(false);
    expect(expiryDayDisabled("2026-11-26", now, latest)).toBe(true);
  });
});

describe("the longest a project's key may live", () => {
  it("is the shorter of the organization's limit and the project's own, as the gateway has it", () => {
    expect(longestLifetime({ max_key_lifetime_days: 90 }, { max_key_lifetime_days: 7 })).toBe(7);
    expect(longestLifetime({ max_key_lifetime_days: 7 }, { max_key_lifetime_days: 90 })).toBe(7);
    expect(longestLifetime({ max_key_lifetime_days: null }, { max_key_lifetime_days: 30 })).toBe(30);
    expect(longestLifetime({ max_key_lifetime_days: null }, {})).toBeNull();
  });

  it("isn't known before both are", () => {
    expect(longestLifetime(undefined, { max_key_lifetime_days: 7 })).toBeUndefined();
  });
});
