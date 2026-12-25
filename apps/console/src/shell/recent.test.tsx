import { describe, expect, it } from "vitest";
import { renderUi } from "~/test/render";
import { pinRecent, readRecent, recentHint, rememberRecent, useRememberRecent, type RecentEntity } from "./recent";

const entity = (id: string, kind: RecentEntity["kind"] = "key"): RecentEntity => ({ kind, id, label: `Item ${id}`, href: `/items/${id}` });

describe("recently opened items", () => {
  it("puts the latest first, keeps each item once and remembers eight", () => {
    for (let i = 1; i <= 9; i++) rememberRecent(entity(String(i)));
    rememberRecent(entity("5"));
    rememberRecent(entity("5", "model"));
    expect(readRecent().map((e) => `${e.kind}:${e.id}`)).toEqual(["model:5", "key:5", "key:9", "key:8", "key:7", "key:6", "key:4", "key:3"]);
  });

  it("keeps a pinned item where it stands when it is opened again, with what it is called now", () => {
    for (const id of ["1", "2"]) pinRecent(entity(id), true);
    rememberRecent(entity("3"));
    rememberRecent({ ...entity("1"), label: "Renamed" });
    expect(readRecent().map((e) => [e.id, e.label, !!e.pinned])).toEqual([
      ["1", "Renamed", true],
      ["2", "Item 2", true],
      ["3", "Item 3", false],
    ]);
  });

  it("ignores what isn't a list of items", () => {
    window.localStorage.setItem("kaeso:recent", JSON.stringify({ kind: "key" }));
    expect(readRecent()).toEqual([]);
    window.localStorage.setItem("kaeso:recent", "not json");
    expect(readRecent()).toEqual([]);
    window.localStorage.setItem("kaeso:recent", JSON.stringify([entity("1"), { kind: "key", id: "2", label: 2, href: "/x" }, 0]));
    expect(readRecent()).toEqual([entity("1")]);
  });

  it("remembers what a page shows once it has loaded", async () => {
    function Opened({ entity: shown }: { entity: RecentEntity | null }) {
      useRememberRecent(shown);
      return null;
    }
    await renderUi(
      <>
        <Opened entity={null} />
        <Opened entity={entity("7", "member")} />
      </>,
    );
    expect(readRecent()).toEqual([entity("7", "member")]);
  });

  it("names each kind", () => {
    expect((["key", "model", "member", "service-account", "request"] as const).map(recentHint)).toEqual([
      "Key",
      "Model",
      "Member",
      "Service account",
      "Request",
    ]);
  });
});
