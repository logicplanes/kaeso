import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { uiEntries, uiImports, unusedUiParts } from "./ui-parts.ts";

let root = "";
afterEach(() => rmSync(root, { recursive: true, force: true }));

function library() {
  root = realpathSync(mkdtempSync(join(tmpdir(), "kaeso-docs-ui-")));
  const dist = join(root, "dist");
  const files = {
    "index.js": 'export*from"./components/frame.js";export*from"./components/table.js";export*from"./components/dialog.js";',
    "theme.js": "export { a as useTheme };",
    "utils.js": "export { a as cn };",
    "components/frame.js": 'import { a } from "../chunks/frame-1.js";\nexport { a as Frame, b as FRAME_VARIANTS };',
    "components/table.js": 'import { a } from "../chunks/table-1.js";\nexport { a as Table };',
    "components/kaeso/rights.js": 'import"../../chunks/table-1.js";export { a as Rights };',
    "chunks/frame-1.js": 'import"./base-1.js";const sheet=()=>import("./sheet-1.js");',
    "chunks/base-1.js": "",
    "chunks/sheet-1.js": 'import{a}from"./frame-1.js";import"react";',
    "chunks/table-1.js": 'import"./base-1.js";',
    "components/dialog.js": 'export { Dialog } from "@logicplanes/taso/dialog";',
    "components/side.js": 'import{Dialog as d}from"@logicplanes/taso/parts";',
    "../node_modules/@logicplanes/taso/dist/parts.js":
      'import { a } from "./chunks/dialog-1.js";\nimport { a as b } from "./chunks/menu-1.js";\nexport { a as Dialog, b as Menu };',
    "../node_modules/@logicplanes/taso/dist/components/dialog.js": 'import { a } from "../chunks/dialog-1.js";\nexport { a as Dialog };',
    "../node_modules/@logicplanes/taso/dist/components/menu.js": 'import { a } from "../chunks/menu-1.js";\nexport { a as Menu };',
    "../node_modules/@logicplanes/taso/dist/chunks/dialog-1.js": "",
    "../node_modules/@logicplanes/taso/dist/chunks/menu-1.js": "",
  };
  for (const [file, code] of Object.entries(files)) {
    mkdirSync(dirname(join(dist, file)), { recursive: true });
    writeFileSync(join(dist, file), code);
  }
  return dist;
}

describe("the library's parts a page can load", () => {
  it("knows which entry exports a name", () => {
    const entries = uiEntries(library());
    expect(entries.get("Frame")).toBe("@logicplanes/kaeso-ui/frame");
    expect(entries.get("useTheme")).toBe("@logicplanes/kaeso-ui/theme");
    expect(entries.get("Rights")).toBe("@logicplanes/kaeso-ui/kaeso/rights");
  });

  it("reads the entries a file imports values from, and leaves out types and the icons, which are drawings", () => {
    const code = `
      import { useState } from "react";
      import type { TableProps } from "@logicplanes/kaeso-ui";
      import {
        Frame as Page,
        icons,
        type FrameProps,
        Unheard,
      } from "@logicplanes/kaeso-ui";
      import { formatNumber } from "@logicplanes/kaeso-ui/format";
      import type { Lang } from "@logicplanes/kaeso-ui/table";
      const toast = () => import("@logicplanes/kaeso-ui/toast");`;
    // A name no entry has counts as the whole library.
    expect(uiImports(code, uiEntries(library()))).toEqual([
      "@logicplanes/kaeso-ui/frame",
      "@logicplanes/kaeso-ui",
      "@logicplanes/kaeso-ui/format",
      "@logicplanes/kaeso-ui/toast",
    ]);
  });

  it("names the parts nothing leads to, and keeps what loads later", () => {
    const unused = unusedUiParts(library(), ["@logicplanes/kaeso-ui/frame", "@logicplanes/kaeso-ui/theme"]);
    expect(unused.filter((part) => !part.startsWith("..")).sort()).toEqual([
      "chunks/table-1.js",
      "components/dialog.js",
      "components/kaeso/rights.js",
      "components/side.js",
      "components/table.js",
    ]);
  });

  it("follows what the library passes on from Taso into Taso's own files", () => {
    const taso = "../node_modules/@logicplanes/taso/dist";
    const ofTaso = (used: string[]) =>
      unusedUiParts(library(), used)
        .filter((part) => part.startsWith(".."))
        .sort();
    const menu = [`${taso}/chunks/menu-1.js`, `${taso}/components/dialog.js`, `${taso}/components/menu.js`];
    expect(ofTaso(["@logicplanes/kaeso-ui/dialog"])).toEqual(menu);
    // An entry that passes on both leads only to what is taken from it.
    expect(ofTaso(["@logicplanes/kaeso-ui/side"])).toEqual(menu);
    expect(ofTaso(["@logicplanes/kaeso-ui/frame"])).toHaveLength(4);
  });

  it("keeps everything the library's own index leads to", () => {
    expect(unusedUiParts(library(), ["@logicplanes/kaeso-ui"]).filter((part) => !part.startsWith(".."))).toEqual([
      "components/side.js",
      "components/kaeso/rights.js",
    ]);
  });

  it("fails on an entry the library doesn't have", () => {
    expect(() => unusedUiParts(library(), ["@logicplanes/kaeso-ui/gone"])).toThrow("@logicplanes/kaeso-ui/gone is no entry of");
  });
});
