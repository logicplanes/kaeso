import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { act, render, screen } from "@testing-library/react";
import { MarkGithub } from "../../icons/drawings/mark-github.js";
import { lazyModulesSettled } from "../../utils/lazy-module.js";
import { BRAND_KEYS } from "./brand-keys.js";
import type { BrandKind } from "./brand-mark.js";
import { brandMarks } from "./brands.js";
import { ProviderBadge } from "./identity.js";
import { MODEL_MAKERS } from "./model-makers.js";
import { OWN_ICONS } from "./own-drawings.js";
import { PROVIDER_MARKS } from "./provider-marks.js";
import { SOURCE_MARKS } from "./source-marks.js";
import { SOURCE_NAMES } from "./source-badge.js";
import { VENDOR_MARK_KEYS } from "./vendor-mark-keys.js";

type ShownFor = Partial<Record<BrandKind, string[]>>;
interface Registry {
  marks: { id: string; owner: string; shownFor: ShownFor; files: { light: { sha256: string }; dark?: { sha256: string } } }[];
  named: { id: string; owner: string; shownFor: ShownFor }[];
  assets: { id: string; drawing?: string; sha256?: string }[];
}
const registry = JSON.parse(readFileSync(join(__dirname, "../../../brand-assets.json"), "utf8")) as Registry;
const sha256 = (text: string) => createHash("sha256").update(text).digest("hex");
/** The hash of the file an address draws, which may hold the file itself. */
const fileOf = (address: string) => {
  const inline = /^data:[^,]*?(;base64)?,(.*)$/s.exec(address);
  const data = inline
    ? Buffer.from(inline[1] ? inline[2]! : decodeURIComponent(inline[2]!), inline[1] ? "base64" : "utf8")
    : readFileSync(join(__dirname, "../../..", /brands\/.*$/.exec(address)![0]));
  return createHash("sha256").update(data).digest("hex");
};
const KINDS = Object.keys(BRAND_KEYS) as BrandKind[];
const keysOf = (entries: { shownFor: ShownFor }[], kind: BrandKind) => entries.flatMap((entry) => entry.shownFor[kind] ?? []).sort();
const known = (kind: BrandKind): string[] => (BRAND_KEYS[kind].match(/\S+/g) ?? []).sort();

// What scripts/brand-assets.mjs puts in the place of a drawing that is taken out.
const PLAIN = "M5 5h14v14H5z";

describe("brand assets", () => {
  it.each(KINDS)("draws every %s mark the registry lists, and no other", (kind) => {
    expect(known(kind)).toEqual(keysOf(registry.marks, kind));
    expect(Object.keys(brandMarks()[kind]).sort()).toEqual(keysOf(registry.marks, kind));
  });

  it("draws each mark from its owner's file on record", () => {
    for (const { id, shownFor, files } of registry.marks)
      for (const [kind, keys] of Object.entries(shownFor))
        for (const key of keys) {
          const mark = brandMarks()[kind as BrandKind][key]!;
          expect(fileOf(mark.image), id).toBe(files.light.sha256);
          expect(mark.dark && fileOf(mark.dark), id).toBe(files.dark?.sha256);
        }
  });

  it("has no mark for an owner it names in words", () => {
    const owners = new Set(registry.named.map((entry) => entry.owner));
    expect(registry.marks.filter((mark) => owners.has(mark.owner)).map((mark) => mark.id)).toEqual([]);
    for (const kind of KINDS) for (const key of keysOf(registry.named, kind)) expect(known(kind), key).not.toContain(key);
  });

  it("draws Kaeso's own icons and GitHub's as they are on record", () => {
    const drawn: Record<string, string> = { "drawing:mark-github": JSON.stringify(MarkGithub) };
    for (const [id, mark] of Object.entries(OWN_ICONS)) drawn[`provider:${id}`] = mark.d;
    const listed = registry.assets.filter((asset) => asset.drawing);
    expect(listed.map((asset) => asset.drawing).sort()).toEqual(Object.keys(drawn).sort());
    for (const asset of listed) expect(sha256(drawn[asset.drawing!]!), asset.id).toBe(asset.sha256);
  });

  it("holds an older drawing only of a provider or source it shows, or a plain square in its place", () => {
    const paths = (mark: (typeof PROVIDER_MARKS)[string]): (string | undefined)[] => mark.parts?.map((part) => part.d) ?? [mark.d];
    const shown = (kind: BrandKind, key: string) => known(kind).includes(key);
    const other = [
      ...Object.entries(PROVIDER_MARKS)
        .filter(([key]) => !OWN_ICONS[key] && !shown("provider", key))
        .flatMap(([, mark]) => paths(mark)),
      ...Object.entries(SOURCE_MARKS)
        .filter(([key]) => !shown("source", key))
        .map(([, d]) => d),
    ];
    expect(other.filter((d) => d !== PLAIN)).toEqual([]);
    for (const [key, icon] of Object.entries(OWN_ICONS)) expect(paths(PROVIDER_MARKS[key]!)).toEqual([icon.d]);
  });

  it("keeps the name of every maker and source with a mark, or named in words", () => {
    const all = [...registry.marks, ...registry.named];
    const makers = new Set(Object.values(MODEL_MAKERS).map((maker) => maker.mark));
    expect(keysOf(all, "maker").filter((key) => !makers.has(key))).toEqual([]);
    expect(keysOf(all, "source").filter((key) => !SOURCE_NAMES[key])).toEqual([]);
  });

  it("lists the keys of the marks that load by need", () => {
    expect([...VENDOR_MARK_KEYS].sort()).toEqual([...new Set([...known("provider"), ...known("maker")])].sort());
  });

  it("shows an icon and the name of a provider it names in words", async () => {
    const keys = keysOf(registry.named, "provider").filter((key) => !OWN_ICONS[key]);
    render(
      <>
        {keys.map((key) => (
          <ProviderBadge key={key} provider={key} name={`Provider ${key}`} />
        ))}
      </>,
    );
    await act(() => lazyModulesSettled());
    for (const key of keys) {
      const tile = screen.getByRole("img", { name: `Provider ${key}` });
      expect(tile.querySelectorAll("svg"), key).toHaveLength(1);
      expect(tile.querySelector("img"), key).toBeNull();
    }
  });
});
