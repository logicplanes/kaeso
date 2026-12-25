import { test } from "node:test";
import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { exampleReader, importLines, namedInGuide } from "./example-code.mjs";

const src = mkdtempSync(join(tmpdir(), "examples-"));
mkdirSync(join(src, "demos"));
mkdirSync(join(src, "fixtures"));
const file = (path, text) => {
  writeFileSync(join(src, path), text);
  return join(src, path);
};
file("fixtures/keys.ts", `export type Key = { id: string };\nconst day = 24;\nexport const keys: Key[] = [{ id: String(day) }];\nexport const members = [];\n`);
const demo = file(
  "demos/list.tsx",
  `import { useState, type ReactNode } from "react";
import { Button, List as Rows, icons } from "@logicplanes/kaeso-ui";
import * as format from "@logicplanes/kaeso-ui/format";
import { keys } from "~/fixtures/keys";
const heading = "Keys";
const unused = members();
function Row({ title, children }: { title: string; children: ReactNode }) {
  return <Button leadingIcon={icons.key} aria-label={title}>{children}</Button>;
}
export function Basic() {
  const [open] = useState(keys[0]);
  return <Rows>{keys.map((k) => <Row key={k.id} title={format.formatCount(1)}>{open ? heading : null}</Row>)}</Rows>;
}
export function Alone() {
  return <Rows />;
}
`,
);
const reader = exampleReader(src);
const needs = (name) => reader.needs(demo, [reader.moduleAt(demo).declarations.get(name)]);

test("an example brings the data and parts it uses, those of other files first, and nothing else", () => {
  assert.deepEqual(
    needs("Basic").parts.map((p) => p.split(/[ (]/).slice(0, 2).join(" ")),
    ["type Key", "const day", "const keys:", "const heading", "function Row"],
  );
  assert.deepEqual(needs("Alone").parts, []);
});

test("its imports say where each name comes from, React first", () => {
  assert.deepEqual(importLines(needs("Basic").imports), [
    'import { useState, type ReactNode } from "react";',
    'import { Button, icons, List as Rows } from "@logicplanes/kaeso-ui";',
    'import * as format from "@logicplanes/kaeso-ui/format";',
  ]);
  assert.deepEqual(importLines(needs("Alone").imports), ['import { List as Rows } from "@logicplanes/kaeso-ui";']);
});

test("two different things of one name can't stand in one example", () => {
  const clash = file(
    "demos/clash.tsx",
    `import { keys } from "~/fixtures/keys";\nconst day = 1;\nexport function Basic() {\n  return <p>{keys.length + day}</p>;\n}\n`,
  );
  assert.throws(() => reader.needs(clash, [reader.moduleAt(clash).declarations.get("Basic")]), /two different day/);
});

test("a name an example shares with its file is refused, and so is the showcase's own code", () => {
  const shadow = file("demos/shadow.tsx", `const status = "active";\nexport function Basic() {\n  return <p>{[1].map((status) => status)}{status}</p>;\n}\n`);
  assert.throws(() => reader.needs(shadow, [reader.moduleAt(shadow).declarations.get("Basic")]), /status is also a name of the file/);
  const own = file("demos/own.tsx", `import { grid } from "~/lib/state-grid";\nexport function Basic() {\n  return <p>{grid}</p>;\n}\n`);
  assert.throws(() => reader.needs(own, [reader.moduleAt(own).declarations.get("Basic")]), /belongs in src\/fixtures/);
});

test("a guide's text names parts of the library and its entry points", () => {
  const text =
    '`ThemeMenu`, `useTheme()`, `Menu.Item`, `<html>`, `href` and `@logicplanes/kaeso-ui/charts/bar`, `/donut`.\n<CodeView code={`import { Other } from "x";`} />';
  assert.deepEqual(namedInGuide(text), {
    names: ["Menu", "ThemeMenu", "useTheme"],
    entries: ["@logicplanes/kaeso-ui/charts/bar", "@logicplanes/kaeso-ui/charts/donut"],
  });
});
