import { runInNewContext } from "node:vm";
import { describe, expect, it } from "vitest";
import { catalogModules } from "./catalogs.mjs";
import { catalogPlan, extract } from "./i18n.mjs";

describe("the catalogs a translated language loads", () => {
  const plan = catalogPlan();

  it("put the frame and the shared words first, and leave the gateway's errors to an error and each page's own texts to its route", () => {
    expect(plan.problems).toEqual([]);
    expect(plan.shell).toEqual(expect.arrayContaining(["shell.loading", "common.save", "errors.gatewayAnswered"]));
    expect(plan.errors).toEqual(expect.arrayContaining(["errors.sessionEnded", "errors.wait.seconds"]));
    expect(plan.shell).not.toContain("errors.sessionEnded");
    expect(plan.late).toEqual(expect.arrayContaining(["shell.feedback.send", "shell.whatsNew.notesOf"]));
    expect(plan.shell).not.toContain("shell.feedback.send");
    // What people also call each page is only for a search, and nobody searches before the page is there.
    expect(plan.late).toEqual(expect.arrayContaining(["shell.pageWords.limits", "shell.palette.searchDocs"]));
    expect(plan.shell.filter((k) => k.startsWith("shell.pageWords."))).toEqual([]);
    // The window that shares a page brings its texts and those of the page it draws small; a shared page has its own.
    expect(plan.late).toEqual(expect.arrayContaining(["kaeso.share.moreParts", "kaeso.share.whatCost"]));
    expect(plan.routes.get("/_app/orgs/$org/projects/$project/")?.texts).not.toContain("kaeso.share.whatCost");
    expect(plan.routes.get("/share/$token")?.texts).toContain("kaeso.share.whatCost");
    const logs = plan.routes.get("/_app/orgs/$org/projects/$project/logs");
    expect(logs?.file).toBe("src/routes/_app/orgs/$org/projects/$project/logs.tsx");
    expect(logs?.texts).toEqual(expect.arrayContaining(["logs.inspector.overview"]));
    expect(plan.shell).not.toContain("logs.inspector.overview");
    expect(plan.routes.get("/_app/settings/about")?.texts).toContain("account.about.tagline");
  });

  it("hold every text of the source, each route's at most once beside the shell's", () => {
    const shell = new Set(plan.shell);
    expect(plan.errors.filter((k) => shell.has(k))).toEqual([]);
    const everywhere = new Set([...shell, ...plan.errors, ...plan.late, ...[...plan.routes.values()].flatMap((r) => r.texts)]);
    expect([...extract().keys.keys()].filter((k) => !everywhere.has(k))).toEqual([]);
    for (const { texts } of plan.routes.values()) expect(texts.filter((k) => shell.has(k))).toEqual([]);
  });

  it("give routes with the same texts one catalog and leave out what a language lacks", () => {
    const routes = new Map([
      ["/a", { file: "src/routes/a.tsx", texts: ["keys.title"] }],
      ["/b", { file: "src/routes/b.tsx", texts: ["keys.title"] }],
      ["/c", { file: "src/routes/c.tsx", texts: ["logs.title", "logs.missing"] }],
    ]);
    const modules = catalogModules({ shell: ["common.save"], errors: ["errors.a"], late: ["shell.b"], routes, problems: [] }, (locale) => ({
      "common.save": `save in ${locale}`,
      "errors.a": `error in ${locale}`,
      "shell.b": `late in ${locale}`,
      "keys.title": `keys in ${locale}`,
      "logs.title": `logs in ${locale}`,
    }));
    expect(modules.get("de")).toBe(
      'export const shell = {"common.save":"save in de"};\nexport const errors = () => import("virtual:kaeso-catalog/de-errors");\nexport const late = () => import("virtual:kaeso-catalog/de-late");\nexport const routes = {' +
        '"/a": () => import("virtual:kaeso-catalog/de-0"), "/b": () => import("virtual:kaeso-catalog/de-0"), "/c": () => import("virtual:kaeso-catalog/de-1")};',
    );
    expect(modules.get("de-errors")).toBe('export default {"errors.a":"error in de"};');
    expect(modules.get("de-late")).toBe('export default {"shell.b":"late in de"};');
    expect(modules.get("de-1")).toBe('export default {"logs.title":"logs in de"};');
    expect(modules.get("zh-CN-0")).toBe('export default {"keys.title":"keys in zh-CN"};');
    expect([...modules.keys()].sort()).toEqual(["de", "de-0", "de-1", "de-errors", "de-late", "zh-CN", "zh-CN-0", "zh-CN-1", "zh-CN-errors", "zh-CN-late"]);
  });

  it("write every text as data, whatever characters it holds", () => {
    const text = "Close </script><!-- x --> with \u2028 and \u2029 in it";
    const routes = new Map([["/a", { file: "src/routes/a.tsx", texts: ["keys.title"] }]]);
    const modules = catalogModules({ shell: ["common.save"], errors: [], late: [], routes, problems: [] }, () => ({ "common.save": text, "keys.title": text }));
    const shell = modules.get("de") ?? "";
    const page = modules.get("de-0") ?? "";
    for (const code of [shell.replaceAll("() => import(", ""), page]) expect(code).not.toMatch(/[<>\u2028\u2029]/);
    expect(runInNewContext(`(${/^export const shell = (.*);$/m.exec(shell)?.[1]})`)).toEqual({ "common.save": text });
    expect(runInNewContext(`(${/^export default (.*);$/.exec(page)?.[1]})`)).toEqual({ "keys.title": text });
  });
});
