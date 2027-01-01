import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import * as t from "../src/tokens.ts";
import { tokensCss } from "./tokens-css.ts";

const dist = join(dirname(fileURLToPath(import.meta.url)), "..", "dist");
mkdirSync(dist, { recursive: true });
const taso = (file: string) => readFileSync(fileURLToPath(import.meta.resolve(`@logicplanes/taso-tokens/${file}`)), "utf8");

type Mode = { light: string; dark: string };
const light: string[] = [];
const dark: string[] = [];
const both = (name: string, m: Mode) => {
  light.push(`  --k-${name}: ${m.light};`);
  dark.push(`  --k-${name}: ${m.dark};`);
};
for (const [id, m] of Object.entries(t.providerMark)) both(`mark-${id}`, m);
for (const name of ["composer", "composer-hover"] as const) both(`shadow-${name}`, t.shadow[name]);
for (const [role, m] of Object.entries(t.releaseAccent)) {
  const [ll, lc, la] = m.light;
  const [dl, dc, da] = m.dark;
  both(`accent-${role}-l`, { light: String(ll), dark: String(dl) });
  both(`accent-${role}-c`, { light: String(lc), dark: String(dc) });
  both(`accent-${role}-a`, { light: String(la), dark: String(da) });
}
const fixed = [
  "  --k-accent-hue: 250;",
  `  --k-row-settings: ${t.row.settings}px;`,
  `  --k-row-palette: ${t.row.palette}px;`,
  `  --k-radius-palette: ${t.radius.palette};`,
  `  --k-width-settings: ${t.width.settings}px;`,
  `  --k-width-auth: ${t.width.auth}px;`,
  `  --k-width-field-label: ${t.width.fieldLabel}px;`,
  `  --k-width-aside: ${t.width.aside}px;`,
  `  --k-width-menu-min: ${t.width.menuMin}px;`,
  `  --k-width-menu-max: ${t.width.menuMax}px;`,
];
const variables = tokensCss({ fixed, light, dark });

const theme = `
@theme inline {
  --shadow-composer: var(--k-shadow-composer);
  --shadow-composer-hover: var(--k-shadow-composer-hover);
${Object.keys(t.providerMark)
  .map((id) => `  --color-mark-${id}: var(--k-mark-${id});`)
  .join("\n")}
}

@theme {
${[
  `  --radius-palette: ${t.radius.palette};`,
  `  --container-summary: ${t.width.summary};`,
  `  --container-settings: ${t.width.settings}px;`,
  `  --container-tooltip: ${t.width.tooltipMax}px;`,
  `  --container-palette: ${t.width.palette}px;`,
  `  --container-picker: ${t.width.picker}px;`,
  `  --container-tile-pair: ${t.width.tilePair}px;`,
  `  --container-settings-row: ${t.width.settingsRow}px;`,
  `  --container-cell-sm: ${t.width.cellSm}px;`,
  `  --container-cell-md: ${t.width.cellMd}px;`,
  `  --container-cell-lg: ${t.width.cellLg}px;`,
  ...Object.entries(t.dashboard.columns).map(([n, px]) => `  --container-dashboard-${n}: ${px}px;`),
  `  --container-figures: ${t.dashboard.figures}px;`,
  `  --container-ranking: ${t.dashboard.ranking}px;`,
  ...Object.entries(t.dashboard.tabs).map(([n, px]) => `  --container-tabs-${n}: ${px}px;`),
].join("\n")}
}
`;

const general = JSON.parse(taso("tokens.json")) as { shadow: Record<string, unknown> } & Record<string, unknown>;

// Whole files for whoever takes the tokens alone, and what is only Kaeso's for a stylesheet that has Taso's already.
writeFileSync(join(dist, "tokens.css"), taso("tokens.css") + variables);
writeFileSync(join(dist, "theme.css"), taso("theme.css") + theme);
writeFileSync(join(dist, "kaeso.css"), variables + theme);
writeFileSync(
  join(dist, "tokens.json"),
  `${JSON.stringify(
    {
      ...general,
      releaseAccent: t.releaseAccent,
      providerMark: t.providerMark,
      tokenKindSeries: t.tokenKindSeries,
      tokenKindTint: t.tokenKindTint,
      row: t.row,
      radius: t.radius,
      shadow: { ...general.shadow, composer: general.shadow.field, "composer-hover": general.shadow["field-hover"] },
      width: t.width,
    },
    null,
    2,
  )}\n`,
);
console.log("@logicplanes/kaeso-tokens: wrote tokens.css, theme.css, kaeso.css, tokens.json");
