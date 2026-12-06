import { describe, expect, it } from "vitest";
import { neighbours, pagePath } from "./load";

const pages: Record<string, string> = { "/": "Introduction", "/guides": "Guides", "/guides/keys": "API keys" };

describe("a page's previous and next page", () => {
  it("are its neighbours in reading order", () => {
    expect(neighbours(pages, "/guides")).toEqual({ prev: { path: "/", title: "Introduction" }, next: { path: "/guides/keys", title: "API keys" } });
  });

  it("leave out what the first and the last page don't have", () => {
    expect(neighbours(pages, "/")).toEqual({ next: { path: "/guides", title: "Guides" } });
    expect(neighbours(pages, "/guides/keys")).toEqual({ prev: { path: "/guides", title: "Guides" } });
  });

  it("are none for an address that isn't a page", () => {
    expect(neighbours(pages, "/nowhere")).toEqual({});
  });
});

describe("a page's address", () => {
  it("joins the language prefix and the rest without stray slashes", () => {
    expect(pagePath("/de", "/guides/keys/")).toBe("/de/guides/keys");
    expect(pagePath("", undefined)).toBe("/");
  });
});
