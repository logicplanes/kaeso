import { expect, it } from "vitest";
import { formatRate, formatShare } from "./metrics";

it("writes a rate that isn't nothing or everything as such", () => {
  expect([0, 0.0004, 0.0005, 0.5, 0.9996, 1].map(formatRate)).toEqual(["0%", "<0.1%", "0.1%", "50%", ">99.9%", "100%"]);
});

it("never rounds a share to nothing or to everything", () => {
  expect([0, 0.001, 0.5, 0.997, 1].map(formatShare)).toEqual(["0%", "<1%", "50%", ">99%", "100%"]);
});
