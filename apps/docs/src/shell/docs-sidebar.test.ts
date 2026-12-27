import { describe, expect, it } from "vitest";
import type { NavItem } from "~/markdown/ast";
import { foldNav } from "./docs-sidebar";

const item = (path: string, depth: 0 | 1 | 2 = 0): NavItem => ({ path, label: path, depth });
const items = [
  item("/dev"),
  item("/dev/architecture"),
  item("/dev/architecture/gateway", 1),
  item("/dev/architecture/console", 1),
  item("/dev/kpp"),
  item("/dev/kpp/openai", 1),
  item("/dev/kpp/openai/chat", 2),
  item("/dev/kpp/anthropic", 1),
  item("/dev/testing"),
];
const shown = (path: string) => foldNav(items, [path]).map(({ item, folded }) => `${item.path}${folded ? " ›" : ""}`);

describe("the sidebar's sub-pages", () => {
  it("fold under their page, which a chevron marks, away from the page you're on", () => {
    expect(shown("/dev/testing")).toEqual(["/dev", "/dev/architecture ›", "/dev/kpp ›", "/dev/testing"]);
  });

  it("show around the page you're on, down to its own level", () => {
    expect(shown("/dev/kpp/anthropic")).toEqual(["/dev", "/dev/architecture ›", "/dev/kpp", "/dev/kpp/openai ›", "/dev/kpp/anthropic", "/dev/testing"]);
    expect(shown("/dev/kpp/openai/chat")).toContain("/dev/kpp/openai/chat");
    expect(shown("/dev/architecture")).toEqual([
      "/dev",
      "/dev/architecture",
      "/dev/architecture/gateway",
      "/dev/architecture/console",
      "/dev/kpp ›",
      "/dev/testing",
    ]);
  });
});
