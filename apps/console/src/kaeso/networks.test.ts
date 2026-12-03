import { describe, expect, it } from "vitest";
import { excludes, networkLines, parseAddress, parseNetwork } from "./networks";

describe("allowed networks", () => {
  it("reads IPv4 and IPv6 networks and single addresses", () => {
    expect(parseNetwork("203.0.113.0/24")).toEqual({ bits: 32, value: 0xcb007100n, prefix: 24 });
    expect(parseNetwork("203.0.113.7")).toMatchObject({ bits: 32, prefix: 32 });
    expect(parseNetwork("2001:db8::/32")).toMatchObject({ bits: 128, prefix: 32 });
    expect(parseNetwork("::ffff:203.0.113.0/120")).toEqual({ bits: 32, value: 0xcb007100n, prefix: 24 });
    for (const bad of ["office", "203.0.113.0/33", "203.0.113/24", "2001:db8::/129", "1::2::3", "10.0.0.0/8/8", "256.0.0.1", "::ffff:10.0.0.0/8"]) {
      expect(parseNetwork(bad), bad).toBeNull();
    }
  });

  it("reads an IPv4-mapped address as its IPv4 address", () => {
    expect(parseAddress("::ffff:203.0.113.7")).toEqual(parseAddress("203.0.113.7"));
    expect(parseAddress("::ffff:cb00:7107")).toEqual(parseAddress("203.0.113.7"));
  });

  it("says whether a list leaves an address out", () => {
    expect(excludes([], "203.0.113.7")).toBe(false);
    expect(excludes(["203.0.113.0/24"], "203.0.113.7")).toBe(false);
    expect(excludes(["203.0.113.0/24"], "::ffff:203.0.113.7")).toBe(false);
    expect(excludes(["203.0.113.0/24"], "198.51.100.1")).toBe(true);
    expect(excludes(["203.0.113.0/24"], "2001:db8::1")).toBe(true);
    expect(excludes(["203.0.113.0/24", "2001:db8::/32"], "2001:db8:1::1")).toBe(false);
    expect(excludes(["2001:db8::/32"], "2001:db9::1")).toBe(true);
    expect(excludes(["0.0.0.0/0"], "198.51.100.1")).toBe(false);
    expect(excludes(["203.0.113.0/24"], "unknown")).toBe(false);
  });

  it("splits a field into entries", () => {
    expect(networkLines(" 203.0.113.0/24\n\n2001:db8::/32, 10.0.0.1 ")).toEqual(["203.0.113.0/24", "2001:db8::/32", "10.0.0.1"]);
  });
});
