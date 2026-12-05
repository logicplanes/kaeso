import { describe, expect, it } from "vitest";
import type { PageMeta } from "~/markdown/ast";
import { neighbours, pagePath } from "./load";

const meta = (path: string, title: string): PageMeta => ({ path, title, description: `${title}.`, label: title, file: `content${path}.md` });
const pages = Object.fromEntries([meta("/", "Introduction"), meta("/guides", "Guides"), meta("/guides/keys", "API keys")].map((m) => [m.path, m]));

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
