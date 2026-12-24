#!/usr/bin/env node
// Writes the icons the app for Mac draws into its asset catalog, from the drawings of the UI library. Run it after
// `pnpm build:packages` whenever a drawing or the list below changes; desktop-icons.test.mjs fails until then.
import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { iconSvg } from "../packages/ui/scripts/icons-svg.mjs";

export const catalog = fileURLToPath(new URL("../apps/desktop/Kaeso/Resources/Icons.xcassets", import.meta.url));

const PX = { xs: 14, sm: 16, md: 18, lg: 20, xl: 24 };

// The vocabulary's names (packages/ui/ai/icons.md) at the library's sizes, since each size has a line weight of its own.
const used = {
  xs: ["externalLink", "search", "close"],
  sm: ["close", "chevronUp", "chevronDown", "warning", "help"],
  md: ["sidebar", "time", "chevronLeft", "chevronRight", "add"],
  lg: ["search", "language"],
  xl: ["offline", "help", "unreachable", "instance", "insecure", "blocked", "warning", "error"],
};
const filled = { xs: ["security"] };

const json = (value) => `${JSON.stringify(value, null, 2)}\n`;
const info = { author: "xcode", version: 1 };

/** Every file of the catalog, by its path in it. */
export async function catalogFiles() {
  const { Icon, icons } = await import("../packages/ui/dist/components/icon.js");
  const files = { "Contents.json": json({ info }) };
  const write = (sizes, isFilled) => {
    for (const [size, names] of Object.entries(sizes))
      for (const name of names) {
        if (!Object.hasOwn(icons, name)) throw new Error(`the icon vocabulary has no "${name}"`);
        const image = `${name}-${PX[size]}${isFilled ? "-filled" : ""}`;
        files[join(`${image}.imageset`, `${image}.svg`)] = `${iconSvg(Icon, icons[name], { size, filled: isFilled })}\n`;
        files[join(`${image}.imageset`, "Contents.json")] = json({
          images: [{ filename: `${image}.svg`, idiom: "universal" }],
          info,
          properties: { "preserves-vector-representation": true, "template-rendering-intent": "template" },
        });
      }
  };
  write(used, false);
  write(filled, true);
  return files;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const files = await catalogFiles();
  rmSync(catalog, { recursive: true, force: true });
  for (const [path, text] of Object.entries(files)) {
    mkdirSync(dirname(join(catalog, path)), { recursive: true });
    writeFileSync(join(catalog, path), text);
  }
  console.log(`desktop icons: wrote ${Object.keys(files).filter((path) => path.endsWith(".svg")).length} to ${catalog}`);
}
