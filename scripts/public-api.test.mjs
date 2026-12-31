import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { after, test } from "node:test";
import { compare, judge } from "./public-api.mjs";

const ts = createRequire(new URL("../packages/ui/package.json", import.meta.url))("typescript");
const temp = mkdtempSync(join(tmpdir(), "public-api-test-"));
after(() => rmSync(temp, { recursive: true, force: true }));

// A package as small as they get: a component with a part, a hook, variants, a type, a stylesheet and a guide.
const files = {
  "package.json": JSON.stringify({
    name: "lib",
    type: "module",
    exports: {
      ".": { types: "./dist/types/index.d.ts", import: "./dist/index.js" },
      "./styles.css": "./dist/styles.css",
      "./*": { types: "./dist/types/components/*.d.ts", import: "./dist/components/*.js" },
    },
    peerDependencies: { react: "^19.0.0" },
  }),
  "dist/index.js": `export const Switch = () => null; Switch.Label = () => null; export const useCopy = () => null; export const KAESO_SWITCH_VARIANTS = { size: { sm: "h-16", md: "h-20" } }; export const steps = [1, 2, 4];`,
  "dist/types/index.d.ts": `
    export interface SwitchProps { checked?: boolean; label?: string; size?: "sm" | "md"; onChange?: (on: boolean) => void }
    export declare const Switch: ((props: SwitchProps) => null) & { Label: (props: { text: string; hint?: string }) => null };
    export declare const Table: <T>(props: { rows: T[]; rowId?: (row: T) => string }) => null;
    export declare function useCopy(wait?: number): boolean;
    export declare const KAESO_SWITCH_VARIANTS: { readonly size: { readonly sm: string; readonly md: string } };
    export type Tone = "quiet" | "loud";
    export declare const steps: readonly number[];`,
  "dist/components/chart.js": "export const share = () => 1;",
  "dist/types/components/chart.d.ts": "export declare function share(value: number): number;",
  "dist/styles.css":
    ".h-16 { height: 1rem } .table { display: table } @utility px-gutter { padding: 1rem } @utility mono { font-family: monospace } :root { --lib-gap: 4px }",
  "README.md": "Rows use `px-gutter`, and a table keeps its names in mono.",
};
let made = 0;
function pack(changes = {}) {
  const dir = join(temp, String(made++));
  for (const [file, text] of Object.entries({ ...files, ...changes })) {
    if (text === null) continue;
    mkdirSync(dirname(join(dir, file)), { recursive: true });
    writeFileSync(join(dir, file), text);
  }
  return dir;
}
/** The package with one replacement in one of its files. */
const edited = (file, from, to) => {
  assert.ok(files[file].includes(from), `${file} holds ${from}`);
  return pack({ [file]: files[file].replace(from, to) });
};
const old = pack();
const levels = async (now, level, name = "lib") => (await compare({ [name]: { old, now } }, ts)).findings.filter((f) => f.level === level).map((f) => f.what);
const types = "dist/types/index.d.ts";

test("the same package has nothing to say", async () => {
  const { compared, findings } = await compare({ lib: { old, now: pack() } }, ts);
  assert.deepEqual(findings, []);
  assert.ok(compared >= 7);
});

for (const [what, now, expected] of [
  ["a prop that is gone", () => edited(types, "label?: string; ", ""), "Switch: `label` removed"],
  ["a prop of a part that is gone", () => edited(types, "; hint?: string", ""), "Switch.Label: `hint` removed"],
  ["a prop that is required now", () => edited(types, "checked?: boolean", "checked: boolean"), "Switch: `checked` is required now"],
  ["a new prop that is required", () => edited(types, "{ checked?", "{ id: string; checked?"), "Switch: `id` new and required"],
  ["a prop that takes less", () => edited(types, `size?: "sm" | "md"`, `size?: "md"`), "Switch: `size` takes less or something else"],
  ["a generic component's prop that is gone", () => edited(types, "; rowId?: (row: T) => string", ""), "Table: `rowId` removed"],
  ["a part that is gone", () => edited(types, "{ Label:", "{ Text:"), "Switch.Label removed"],
  ["a variant that is gone", () => edited(types, "{ readonly sm: string; ", "{ "), "KAESO_SWITCH_VARIANTS.size.sm removed"],
  ["a type that names less", () => edited(types, `"quiet" | "loud"`, `"quiet"`), "Tone takes less or something else"],
  ["an export that is gone", () => edited(types, "export declare function useCopy(wait?: number): boolean;", ""), "useCopy from lib"],
  ["an export of an own path that is gone", () => edited("dist/types/components/chart.d.ts", "share(", "part("), "share from lib/chart"],
  ["an import path that is gone", () => pack({ "dist/components/chart.js": null }), "lib/chart"],
  [
    "a value missing as it runs, whatever the types say",
    () => edited("dist/index.js", "export const useCopy = () => null; ", ""),
    "useCopy from lib, as it runs",
  ],
  ["a listed value that is gone", () => edited("dist/index.js", "[1, 2, 4]", "[1, 4]"), "steps[2] removed"],
  ["a peer dependency that asks for more", () => edited("package.json", "^19.0.0", "^19.3.0"), "peerDependencies"],
  ["a utility the README names", () => edited("dist/styles.css", "px-gutter", "px-edge"), "px-gutter gone from the stylesheet"],
])
  test(`${what} breaks an app`, async () => {
    assert.ok((await levels(now(), "breaking")).includes(expected), expected);
  });

test("a types pattern may name what it matched twice, as Node allows", async () => {
  const twice = (chart) => ({
    "package.json": files["package.json"].replace("types/components/*.d.ts", "types/components/*/*.d.ts"),
    "dist/types/components/chart.d.ts": null,
    "dist/types/components/chart/chart.d.ts": chart,
  });
  const chart = files["dist/types/components/chart.d.ts"];
  const [before, now] = [pack(twice(chart)), pack(twice(chart.replace("share(", "part(")))];
  const { findings } = await compare({ lib: { old: before, now } }, ts);
  assert.deepEqual(
    findings.filter((f) => f.level === "breaking").map((f) => f.what),
    ["share from lib/chart"],
  );
});

test("what is new, takes more or is optional breaks nothing", async () => {
  const now = pack({
    [types]: `${files[types].replace(`size?: "sm" | "md"`, `size?: "sm" | "md" | "lg"; saving?: boolean`)} export declare const extra: number;`,
    "dist/index.js": `${files["dist/index.js"]} export const extra = 1;`,
  });
  assert.deepEqual(await levels(now, "breaking"), []);
});

test("an icon may be drawn anew under its name, and may not go", async () => {
  const icons = (list) => pack({ "dist/index.js": `${files["dist/index.js"]} export const icons = ${JSON.stringify(list)};` });
  const box = [
    ["rect", { x: 1, width: 14 }, "body"],
    ["path", { d: "M4 8h8" }, "cut"],
  ];
  const bubble = [["path", { d: "M1 1h14v14z" }, "body"]];
  const between = async (before, now) => (await compare({ lib: { old: icons(before), now: icons(now) } }, ts)).findings.map((f) => [f.level, f.what]);
  assert.deepEqual(await between({ log: box }, { log: bubble }), [["look", "icons.log has another value"]]);
  assert.deepEqual(await between({ log: box, chat: bubble }, { chat: bubble }), [["breaking", "icons.log removed"]]);
});

test("a hook that is called differently is for a person to judge", async () => {
  assert.deepEqual(await levels(edited(types, "useCopy(wait?: number)", "useCopy(key: string, wait?: number)"), "look"), [
    "useCopy: called or answered differently",
  ]);
});

test("a class nobody was told to use may go, a tokens package's custom property may not", async () => {
  const now = edited("dist/styles.css", ".h-16 { height: 1rem }", "");
  assert.deepEqual([await levels(now, "breaking"), await levels(now, "look")], [[], ["h-16 gone from the stylesheet"]]);
  const words = pack({
    "dist/styles.css": files["dist/styles.css"].replace(".table { display: table }", "").replace("@utility mono { font-family: monospace }", ""),
  });
  assert.deepEqual(
    [await levels(words, "breaking"), (await levels(words, "look")).sort()],
    [[], ["mono gone from the stylesheet", "table gone from the stylesheet"]],
  );
  const without = edited("dist/styles.css", "--lib-gap: 4px", "");
  assert.deepEqual(await levels(without, "breaking"), []);
  assert.deepEqual(await levels(without, "breaking", "lib-tokens"), ["--lib-gap gone from the stylesheet"]);
});

test("only what is written down as accepted passes, and an entry that no longer applies is named", () => {
  const finding = (what) => ({ level: "breaking", package: "lib", what });
  const accepted = [
    { package: "lib", what: "useOld from lib", reason: "Deprecated since 0.11." },
    { package: "lib", what: "useOlder from lib", reason: "Deprecated since 0.10." },
  ];
  const { open, stale } = judge([finding("useOld from lib"), finding("Switch.Label removed"), { ...finding("x"), level: "look" }], accepted);
  assert.deepEqual(open, [finding("Switch.Label removed")]);
  assert.deepEqual(stale, [accepted[1]]);
});
