import { describe, expect, it } from "vitest";
import { expiryDayDisabled, longestLifetime } from "./expiry-picker";

describe("the expiry picker's days", () => {
  const now = Date.parse("2026-11-15T04:00:00Z");

  it("offers no day whose start in UTC has passed, wherever the browser is", () => {
    expect(expiryDayDisabled("2026-11-14", now, null)).toBe(true);
    expect(expiryDayDisabled("2026-11-15", now, null)).toBe(true);
    expect(expiryDayDisabled("2026-11-16", now, null)).toBe(false);
  });

  it("measures the policy's maximum to the day's start in UTC", () => {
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
