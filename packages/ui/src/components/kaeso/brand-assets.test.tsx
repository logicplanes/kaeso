import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { act, render, screen } from "@testing-library/react";
import { providerMark } from "@logicplanes/kaeso-tokens";
import { MarkGithub } from "../../icons/drawings/mark-github.js";
import { lazyModulesSettled } from "../../utils/lazy-module.js";
import { CLIENT_MARK_COLORS, CLIENT_MARKS, type ClientMark } from "./client-marks.js";
import { ClientButton } from "./client-button.js";
import { ProviderBadge } from "./identity.js";
import { MODEL_MAKERS } from "./model-makers.js";
import { PROVIDER_MARKS, type ProviderMark, type ProviderMarkPart } from "./provider-marks.js";
import { SourceBadge } from "./source-badge.js";
import { SOURCE_MARK_LOOKS, SOURCE_MARKS } from "./source-marks.js";
import { VENDOR_MARK_KEYS } from "./vendor-mark-keys.js";
import { VENDOR_MARKS } from "./vendor-marks.js";

interface Use {
  module?: string;
  key?: string;
  file?: string;
  context: string;
  sha256: string;
}
interface Asset {
  id: string;
  kind: string;
  owner: string;
  uses: Use[];
  contexts: string[];
  distribution: { status: "included" | "excluded" };
  source: { sha256?: string };
  permission: { state: string; evidence?: string };
  trademark: { status: string };
  copyright: { status: string; license?: string };
  fingerprints?: string[];
  restore?: { file: string; keys: string[] };
}

const registry = JSON.parse(readFileSync(join(__dirname, "../../../brand-assets.json"), "utf8")) as { assets: Asset[] };
const sha256 = (text: string) => createHash("sha256").update(text).digest("hex");
const tokens = providerMark as Readonly<Record<string, { light: string; dark: string }>>;

const colour = (cls: string) => {
  if (cls === "text-fg") return { light: "fg", dark: "fg" };
  const token = tokens[cls.replace(/^text-mark-/, "")];
  if (!token) throw new Error(`no colour token for ${cls}`);
  return { light: token.light, dark: token.dark };
};

// The drawing as the registry hashes it: every path with its colours as the tokens resolve them, and the canvas, the picture
// and the room an owner's own file brings, so a changed path, part, colour, canvas, picture or tile changes the hash.
const drawing = (mark: ProviderMark) =>
  mark.image
    ? [{ image: mark.image }]
    : (mark.parts ?? ([{ d: mark.d, color: mark.color }] as readonly ProviderMarkPart[])).map((part) =>
        part.gradient
          ? {
              d: part.d,
              gradient: {
                ...(part.gradient.canvas ? { canvas: true, transform: part.gradient.transform } : {}),
                x1: part.gradient.x1,
                y1: part.gradient.y1,
                x2: part.gradient.x2,
                y2: part.gradient.y2,
                stops: part.gradient.stops.map((stop) => ({ offset: stop.offset, ...colour(stop.color) })),
              },
            }
          : { d: part.d, fill: colour(part.color ?? mark.color ?? "text-fg") },
      );
const canonical = (mark: ProviderMark) =>
  JSON.stringify(
    mark.viewBox
      ? {
          viewBox: mark.viewBox,
          drawing: drawing(mark),
          ...(mark.room ? { room: { tile: mark.room.tile, ground: colour(mark.room.ground.replace(/^bg-/, "text-")) } } : {}),
        }
      : drawing(mark),
  );

const drawn = new Map<string, { hash: string; paths: string[] }>();
const draw = (where: string, mark: ProviderMark) =>
  drawn.set(where, { hash: sha256(canonical(mark)), paths: mark.image ? [] : (mark.parts ?? [{ d: mark.d! }]).map((part) => part.d) });
for (const [key, mark] of Object.entries(PROVIDER_MARKS)) draw(`provider:${key}`, mark);
for (const [key, mark] of Object.entries(VENDOR_MARKS)) draw(`vendor:${key}`, mark);
for (const [key, d] of Object.entries(CLIENT_MARKS)) draw(`client:${key}`, { d: d!, color: CLIENT_MARK_COLORS[key as ClientMark]! });
for (const [key, d] of Object.entries(SOURCE_MARKS)) draw(`source:${key}`, SOURCE_MARK_LOOKS[key] ?? { d, color: "text-fg" });
drawn.set("drawing:mark-github", { hash: sha256(JSON.stringify(MarkGithub)), paths: [MarkGithub[0]![1].d as string] });

const codeUses = registry.assets.flatMap((asset) => asset.uses.filter((use) => use.module).map((use) => ({ asset, use, where: `${use.module}:${use.key}` })));
const held = registry.assets.filter((asset) => asset.distribution.status === "excluded");
const heldKeys = (file: string) => held.filter((asset) => asset.restore?.file.endsWith(file)).flatMap((asset) => asset.restore!.keys);

describe("brand assets", () => {
  it("lists every mark the library draws, and draws nothing it doesn't list", () => {
    expect(codeUses.map((u) => u.where).sort()).toEqual([...drawn.keys()].sort());
  });

  it("draws each mark exactly as its rights were assessed", () => {
    for (const { asset, use, where } of codeUses) expect(drawn.get(where)?.hash, `${asset.id} (${where})`).toBe(use.sha256);
  });

  it("draws only marks cleared to ship, in the interface, where their rights allow", () => {
    for (const { asset, use, where } of codeUses) {
      expect(asset.distribution.status, where).toBe("included");
      expect(use.context, where).toBe("interface");
      expect(asset.contexts, where).toContain("interface");
    }
  });

  it("draws none of the marks it holds back, anywhere in the library", () => {
    const paths = new Set([...drawn.values()].flatMap((mark) => mark.paths.map(sha256)));
    for (const asset of held) for (const fingerprint of asset.fingerprints ?? []) expect(paths.has(fingerprint), asset.id).toBe(false);
  });

  it("knows which makers have a vendor mark without loading the marks", () => {
    expect([...VENDOR_MARK_KEYS].sort()).toEqual(Object.keys(VENDOR_MARKS).sort());
  });

  it("keeps a model maker for every held-back maker mark, so its rows still name the maker", () => {
    const makerMarks = new Set(Object.values(MODEL_MAKERS).map((maker) => maker.mark));
    for (const key of heldKeys("vendor-marks.ts")) expect(makerMarks.has(key), key).toBe(true);
  });

  it("shows the provider icon and the provider's name where it holds a provider's mark back", () => {
    const keys = heldKeys("provider-marks.ts");
    expect(keys.length).toBeGreaterThan(0);
    render(
      <>
        {keys.map((key) => (
          <ProviderBadge key={key} provider={key} name={`Provider ${key}`} />
        ))}
      </>,
    );
    for (const key of keys) {
      const tile = screen.getByRole("img", { name: `Provider ${key}` });
      expect(tile).toHaveClass("text-fg-secondary");
      expect(tile.querySelectorAll("svg")).toHaveLength(1);
    }
  });

  it("names a held-back maker beside the host's mark in a model's row", async () => {
    render(<ProviderBadge provider="amazon-bedrock" name="Amazon Bedrock" model="us.meta.llama4-maverick-17b-instruct-v1:0" />);
    render(<ProviderBadge provider="deepinfra" name="DeepInfra" model="NousResearch/Hermes-4-405B" />);
    await act(() => lazyModulesSettled());
    expect(screen.getByRole("img", { name: "Meta model on Amazon Bedrock" }).querySelector("path")).toHaveAttribute("d", PROVIDER_MARKS["amazon-bedrock"]!.d);
    const hermes = screen.getByRole("img", { name: "Nous Research model on DeepInfra" });
    expect(hermes).toHaveClass("text-fg-secondary");
    expect(hermes.querySelectorAll("svg")).toHaveLength(1);
  });

  it("shows the six marks whose owners allowed them, with their owners' files on record", () => {
    const allowed = registry.assets.filter((asset) => asset.kind === "provider-mark" && asset.distribution.status === "included");
    expect(allowed.map((asset) => asset.owner)).toEqual(["Cartesia", "Docker", "KoboldCpp", "SiliconFlow", "Standard Compute", "Xinference"]);
    for (const asset of allowed) {
      expect(asset.permission.evidence, asset.id).toMatch(/^private:[a-z]+-\d{4}-\d{2}-\d{2}$/);
      expect(asset.source.sha256, asset.id).toMatch(/^[0-9a-f]{64}$/);
    }
  });

  it("draws a provider's, model maker's or client's mark only with its owner's permission on record", () => {
    for (const asset of registry.assets)
      if (["provider-mark", "model-maker-mark", "client-mark"].includes(asset.kind) && asset.distribution.status === "included")
        expect(asset.permission.state, asset.id).toBe("granted");
  });

  it("shows held-back clients and sources by name", () => {
    render(
      <>
        <ClientButton client="chatgpt" aria-label="Add to ChatGPT" name="ChatGPT" />
        <ClientButton client="claude" aria-label="Add to Claude" name="Claude" />
        <SourceBadge kind="claude_code" withName />
        <SourceBadge kind="gemini_cli" withName />
        <SourceBadge kind="antigravity" withName />
      </>,
    );
    for (const name of ["ChatGPT", "Claude"]) {
      const button = screen.getByRole("button", { name: `Add to ${name}` });
      expect(button).toHaveTextContent(new RegExp(`^${name}$`));
      expect(button.querySelector("svg")).toBeNull();
    }
    for (const name of ["Claude Code", "Gemini CLI", "Antigravity"]) {
      const source = screen.getByText(name).parentElement!;
      expect(source.querySelectorAll("svg")).toHaveLength(1);
      expect(Object.values(SOURCE_MARKS)).not.toContain(source.querySelector("path")?.getAttribute("d"));
    }
  });
});
