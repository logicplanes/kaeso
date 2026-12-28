import { test } from "node:test";
import assert from "node:assert/strict";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { matchReason, nearness, ranked, searchKeywords } from "../src/lib/search.ts";
import { ALSO } from "../src/lib/search-words.ts";

const button = {
  parts: ["Button.Group"],
  props: ["variant", "loading", "onPressedChange", "pressed"],
  description: "Starts an action. Every button is a pill; exactly one per view is ink.",
  examples: [
    { title: "Danger", description: "The confirm of a destructive flow.", text: "archive project delete key" },
    { title: "Loading", description: "Busy at once; the spinner shows once the work has taken 300ms.", text: "save" },
  ],
};
const GERMAN = {
  "Starts an action. Every button is a pill; exactly one per view is ink.": "Startet eine Aktion. Jeder Button ist eine Pill; genau einer pro Ansicht ist Ink.",
  Danger: "Gefahr",
  "The confirm of a destructive flow.": "Die Bestätigung eines zerstörerischen Ablaufs.",
};
const english = (s) => s;
const german = (s) => GERMAN[s] ?? s;
const named = (pattern) => (label, name) => pattern.replace("{label}", label).replace("{name}", name);
const EN = { part: "Part", prop: "Prop", description: "Description", example: "Example", named: named("{label}: {name}") };
const DE = { part: "Teil", prop: "Prop", description: "Beschreibung", example: "Beispiel", named: named("{label}: {name}") };
const ZH = { part: "子组件", prop: "属性", description: "描述", example: "示例", named: named("{label}：{name}") };

test("a query the name holds needs no reason", () => {
  assert.equal(matchReason("Button", button, "butt", english, EN), null);
  assert.equal(matchReason("Button", button, "  ", english, EN), null);
});

test("a prop or a part says which", () => {
  assert.equal(matchReason("Button", button, "pressedchange", english, EN), "Prop: onPressedChange");
  assert.equal(matchReason("Button", button, "pressed", english, EN), "Prop: pressed");
  assert.equal(matchReason("Button", button, "button.group", english, EN), "Part: Button.Group");
  assert.equal(matchReason("Button", button, "variant", english, ZH), "属性：variant");
});

test("words of the description, in English or the page's language", () => {
  assert.equal(matchReason("Button", button, "exactly one per view", english, EN), "Description");
  assert.equal(matchReason("Button", button, "genau einer pro Ansicht", german, DE), "Beschreibung");
});

test("an example by its title, description or the words it shows, named in the page's language", () => {
  assert.equal(matchReason("Button", button, "destructive", english, EN), "Example: Danger");
  assert.equal(matchReason("Button", button, "zerstörerischen", german, DE), "Beispiel: Gefahr");
  assert.equal(matchReason("Button", button, "delete key", english, EN), "Example: Danger");
  assert.equal(matchReason("Button", button, "button spinner", english, EN), "Example: Loading");
});

test("the place that holds most of the query wins over an earlier kind", () => {
  assert.equal(matchReason("Button", button, "loading spinner", english, EN), "Example: Loading");
  assert.equal(matchReason("Button", button, "loading", english, EN), "Prop: loading");
});

test("words of the section's name need no reason: the rest of the query gives it", () => {
  const described = { ...button, description: "A link or a button, and what it does." };
  assert.equal(matchReason("Button", described, "links and buttons pressed", english, EN, "Links and buttons"), "Prop: pressed");
  assert.equal(matchReason("Button", described, "links", english, EN, "Links and buttons"), null);
});

test("a word still being typed names no reason", () => {
  assert.equal(matchReason("Button", button, "va", english, EN), null);
  assert.equal(matchReason("Button", button, "var", english, EN), "Prop: variant");
});

test("nothing that holds the query means no reason", () => {
  assert.equal(matchReason("Button", button, "carousel", english, EN), null);
});

test("the keywords carry every text in both languages, so the palette finds what the reason names", () => {
  const words = searchKeywords(button, german).join(" ");
  for (const w of ["Button.Group", "onPressedChange", "Pill; genau einer", "exactly one per view", "Gefahr", "zerstörerischen", "delete key", "spinner"])
    assert.ok(words.includes(w), w);
});

const at = (path) => new URL(`../src/${path}`, import.meta.url);
const pages = readdirSync(at("demos"))
  .filter((f) => !f.startsWith("_"))
  .map((f) => [f, readFileSync(at(`demos/${f}`), "utf8")])
  .filter(([, demo]) => !/^  moved: /m.test(demo))
  .map(([f, demo]) => {
    const text = (key) => new RegExp(`export const meta = \\{[\\s\\S]*?${key}:\\s*(["'])(.*?)\\1,`).exec(demo)?.[2] ?? "";
    return { slug: f.slice(0, -4), label: text("title"), entry: { parts: [], props: [], description: text("description"), examples: [] } };
  })
  .sort((a, b) => a.label.localeCompare(b.label));
const start = [
  ["Overview", ""],
  ["Installation", "installation"],
  ["Theming", "theming"],
  ["For agents", "for-agents"],
  ["Changelog", "changelog"],
].map(([label, slug]) => ({ label, slug }));
const found = (query) =>
  ranked([{ items: start }, { items: pages }], (p) => nearness(p.label, p.entry, ALSO[p.slug] ?? [], query, english)).flatMap((s) =>
    s.items.map((p) => p.label),
  );
const first = (query) => found(query)[0];

test("every page comes first for its own name, however it is written", () => {
  for (const { label } of [...pages, ...start]) {
    const spaced = label.replace(/([a-z])([A-Z])/g, "$1 $2").toLowerCase();
    for (const typed of [label, spaced, spaced.replaceAll(" ", "-"), spaced.replaceAll(" ", "")]) assert.equal(first(typed), label, typed);
  }
});

test("the beginning of a component's name leads to a component", () => {
  const names = pages.map((p) => p.label);
  for (const typed of ["com", "set", "mode", "code", "win", "tab", "but"]) assert.ok(names.includes(first(typed)), typed);
});

test("the words other libraries use lead to the page, with or without a space", () => {
  const asked = {
    modal: "Dialog",
    wizard: "Dialog",
    drawer: "Sheet",
    dropdown: "Menu",
    accordion: "Collapsible",
    notification: "Toast",
    snackbar: "Toast",
    spinner: "Loader",
    loading: "Loader",
    "progress bar": "Meter",
    progressbar: "Meter",
    datagrid: "DataTable",
    calendar: "DatePicker",
    divider: "Separator",
    "line chart": "TimeseriesChart",
    "pie chart": "Donut",
    flow: "FlowCanvas",
    "flow diagram": "FlowCanvas",
    flow: "FlowCanvas",
    pagination: "DataTable",
    "text field": "Input",
    form: "Field",
    label: "Field",
    toggle: "Switch",
    chip: "Tag",
    table: "Table",
    but: "Button",
    "dark mode": "Theming",
    tailwind: "Installation",
    按钮: "Button",
    通知: "Toast",
    kalender: "DatePicker",
  };
  for (const [query, label] of Object.entries(asked)) assert.equal(first(query), label, query);
});

test("a name counts for more than what others call a page, and that for more than a mention", () => {
  const near = (query) => nearness("Button", button, ["cta"], query, german);
  assert.deepEqual(["button", "cta", "butt", "utto", "ct", "group", "onpressed", "genau pill", "archive"].map(near), [0, 1, 2, 4, 5, 6, 7, 8, 9]);
  assert.equal(nearness("DataTable", undefined, [], "table", english), 3);
});

test("what a page doesn't hold isn't found, nor a word others use from its middle", () => {
  assert.equal(nearness("Button", button, ["cta"], "carousel", german), null);
  assert.equal(nearness("Installation", undefined, ["tailwind"], "win", english), null);
  assert.equal(nearness("Button", button, [], "components pressed", english, "Components"), 9);
  assert.deepEqual(found("carousel"), []);
  assert.equal(found("").length, start.length + pages.length);
});

test("every word list belongs to a page", () => {
  for (const slug of Object.keys(ALSO)) assert.ok(existsSync(at(`demos/${slug}.tsx`)) || existsSync(at(`guides/${slug}`)), slug);
});
