import { describe, expect, it, vi } from "vitest";
import { load } from "./index";

vi.mock("virtual:kaeso-catalog/de", () => {
  throw new Error("The chunk couldn't be fetched.");
});

describe("loading German", () => {
  it("stays in English when the console's texts can't be fetched", async () => {
    expect(await load("de")).toEqual({ locale: "en", messages: {}, ui: {}, provider: undefined });
  });
});
