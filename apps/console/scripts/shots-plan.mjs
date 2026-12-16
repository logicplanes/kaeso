import { existsSync, statSync } from "node:fs";
import { isAbsolute, join, relative, sep } from "node:path";
import { parseArgs } from "node:util";

export const ORIGIN = "https://kaeso.example.com";

export const WIDTHS = {
  phone: { width: 390, height: 844, mobile: true, label: "Phone" },
  narrow: { width: 1024, height: 768, mobile: false, label: "Narrow desktop" },
  desktop: { width: 1440, height: 900, mobile: false, label: "Desktop" },
};
export const THEMES = { light: "Light", dark: "Dark" };
export const LANGUAGES = {
  en: { browser: "en-US", label: "English" },
  de: { browser: "de-DE", label: "German" },
  "zh-CN": { browser: "zh-CN", label: "Chinese" },
};
export const BROWSERS = { webkit: "WebKit", chromium: "Chromium" };

export const USAGE = `Takes before and after pictures of console pages from the seeded stack and writes a Markdown table of them.

  pnpm shots [options] <path>...

A path is a console address; {org} and {project} stand for the seeded organization and project:
  pnpm shots /orgs/{org}/projects/{project}/keys --languages en,de,zh-CN

Options:
  --before <ref|url>   the console before the change: built here from where this branch leaves the ref, or the address of a
                       running console (origin/dev)
  --after <url>        the console after the change: the address of a running console (this checkout, built here)
  --plan <file>        a module whose default export lists the pages: { name, path, prepare?(page) }
  --widths <list>      phone (390 × 844), narrow (1024 × 768), desktop (1440 × 900) (phone,desktop)
  --themes <list>      light, dark (light,dark)
  --languages <list>   en, de, zh-CN (en)
  --browsers <list>    webkit, chromium (webkit)
  --project <name>     the project {project} stands for (Checkout assistant)
  --full-page          the whole page, not only the window
  --out <dir>          where before/, after/ and pictures.md go (apps/console/.shots/out)
  --assets <url>       the address the pictures will have, for the table (their paths in --out)
  --email, --password  who signs in (the seeded owner)
  --help               this text`;

function list(value, known, option) {
  const items = value
    .split(",")
    .map((s) => s.trim())
    .filter(Boolean);
  const unknown = items.filter((i) => !(i in known));
  if (unknown.length || !items.length) throw new Error(`${option} takes ${Object.keys(known).join(", ")}; got ${value}`);
  return [...new Set(items)];
}

export function parseOptions(argv) {
  const { values, positionals } = parseArgs({
    args: argv,
    allowPositionals: true,
    options: {
      before: { type: "string", default: "origin/dev" },
      after: { type: "string" },
      plan: { type: "string" },
      widths: { type: "string", default: "phone,desktop" },
      themes: { type: "string", default: "light,dark" },
      languages: { type: "string", default: "en" },
      browsers: { type: "string", default: "webkit" },
      project: { type: "string", default: "Checkout assistant" },
      "full-page": { type: "boolean", default: false },
      out: { type: "string" },
      assets: { type: "string" },
      email: { type: "string", default: "owner@example.com" },
      password: { type: "string", default: "correct horse battery staple" },
      help: { type: "boolean", default: false },
    },
  });
  if (values.help) return { help: true };
  if (!positionals.length && !values.plan) throw new Error("Name at least one console address, or a plan with --plan.");
  for (const path of positionals) if (!path.startsWith("/")) throw new Error(`A console address starts with /; got ${path}`);
  if (values.after !== undefined && !isUrl(values.after)) throw new Error(`--after takes the address of a running console; got ${values.after}`);
  return {
    help: false,
    before: values.before,
    after: values.after,
    plan: values.plan,
    paths: positionals,
    widths: list(values.widths, WIDTHS, "--widths"),
    themes: list(values.themes, THEMES, "--themes"),
    languages: list(values.languages, LANGUAGES, "--languages"),
    browsers: list(values.browsers, BROWSERS, "--browsers"),
    project: values.project,
    fullPage: values["full-page"],
    out: values.out,
    assets: values.assets?.replace(/\/+$/, ""),
    email: values.email,
    password: values.password,
  };
}

export function isUrl(value) {
  return /^https?:\/\//.test(value);
}

export function variants({ browsers, widths, themes, languages }) {
  return browsers.flatMap((browser) =>
    widths.flatMap((width) => themes.flatMap((theme) => languages.map((language) => ({ browser, width, theme, language })))),
  );
}

export function slug(path) {
  const words = path
    .replace(/\{(org|project)\}/g, "")
    .replace(/[?#].*$/, "")
    .split(/[^a-zA-Z0-9]+/)
    .filter(Boolean)
    .filter((w) => w !== "orgs" && w !== "projects");
  return words.join("-").toLowerCase() || "home";
}

export function pages(paths, plan = []) {
  const all = [...plan.map((p) => ({ ...p, name: p.name ? slug(p.name) : slug(p.path) })), ...paths.map((path) => ({ name: slug(path), path }))];
  const seen = new Set();
  for (const page of all) {
    if (!page.path?.startsWith("/")) throw new Error(`The page ${page.name} needs a path that starts with /.`);
    if (seen.has(page.name)) throw new Error(`Two pages are called ${page.name}; give one of them its own name.`);
    seen.add(page.name);
  }
  return all;
}

export function fill(path, ids) {
  return path.replace(/\{(org|project)\}/g, (_, name) => {
    const id = ids[name];
    if (!id) throw new Error(`${path} names {${name}}, but the stack has no seeded ${name}; run pnpm seed.`);
    return encodeURIComponent(id);
  });
}

export function fileName(page, { browser, width, theme, language }) {
  return `${page.name}-${width}-${theme}-${language}-${browser}.png`;
}

export function caption({ browser, width, theme, language }, shown) {
  const parts = [];
  if (shown.widths > 1) parts.push(WIDTHS[width].label);
  if (shown.themes > 1) parts.push(THEMES[theme].toLowerCase());
  if (shown.languages > 1) parts.push(LANGUAGES[language].label);
  if (shown.browsers > 1) parts.push(BROWSERS[browser]);
  const text = parts.join(", ") || `${WIDTHS[width].label}, ${THEMES[theme].toLowerCase()}`;
  return text.charAt(0).toUpperCase() + text.slice(1);
}

export function table(list, options) {
  const all = variants(options);
  const shown = { widths: options.widths.length, themes: options.themes.length, languages: options.languages.length, browsers: options.browsers.length };
  const at = (side, file) => (options.assets ? `${options.assets}/${side}/${file}` : `${side}/${file}`);
  const sections = list.map((page) => {
    const rows = all.map((v) => {
      const file = fileName(page, v);
      const size = WIDTHS[v.width].mobile ? 200 : 420;
      return `| ${caption(v, shown)} | <img src="${at("before", file)}" width="${size}" alt="Before"> | <img src="${at("after", file)}" width="${size}" alt="After"> |`;
    });
    return [`#### ${page.name}`, "", "| | Before | After |", "| --- | --- | --- |", ...rows].join("\n");
  });
  return `${sections.join("\n\n")}\n`;
}

// The file a built console answers an address with: one inside its folder, or the app's page for every route.
export function builtFile(dist, pathname) {
  const page = join(dist, "index.html");
  let path;
  try {
    path = decodeURIComponent(pathname);
  } catch {
    return page;
  }
  const file = join(dist, path);
  const inside = relative(dist, file);
  if (!inside || inside === ".." || inside.startsWith(`..${sep}`) || isAbsolute(inside)) return page;
  return existsSync(file) && statSync(file).isFile() ? file : page;
}
