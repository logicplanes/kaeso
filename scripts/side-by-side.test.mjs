import assert from "node:assert/strict";
import { globSync, readFileSync } from "node:fs";
import { test } from "node:test";
import { findings, oldestBeside, until } from "./side-by-side.mjs";
import { BROKEN, pagesOf } from "./side-by-side/pages.mjs";

test("the oldest release beside a new one is the last that passed before one failed", () => {
  const tried = (...passed) => passed.map((ok, i) => ({ release: `1.${9 - i}.0`, problems: ok ? [] : ["an alias"] }));
  assert.equal(oldestBeside(tried(true, true, true)), "1.7.0");
  assert.equal(oldestBeside(tried(true, true, false)), "1.8.0");
  assert.equal(oldestBeside(tried(true, false, true)), "1.9.0", "one behind a failure isn't counted");
  assert.equal(oldestBeside(tried(false, true)), null);
  assert.equal(oldestBeside([]), null);
});

test("a check that fails is written down, and the next one runs", async () => {
  const { problems, check } = findings();
  let ran = false;
  await check("a key", async () => {
    throw new Error("401 instead of 200");
  });
  await check("an alias", async () => {
    ran = true;
  });
  assert.deepEqual(problems, ["a key: 401 instead of 200"]);
  assert.ok(ran);
});

test("a change is waited for, and one that never comes says what was there instead", async () => {
  const answers = [401, 401, 200];
  await until(() => answers.shift(), 200, { every: 1 });
  await assert.rejects(
    until(() => 401, 200, { within: 5, every: 1 }),
    /401 instead of 200/,
  );
});

test("the pages opened with an earlier gateway are the console's own, and so are the words for one that broke", () => {
  const app = new URL("../apps/console/src/", import.meta.url);
  const routes = globSync("routes/_app/**/*.tsx", { cwd: app }).map((file) =>
    file
      .replace(/^routes\/_app|\.tsx$/g, "")
      .replace(/\/index$/, "")
      .replaceAll("$", ""),
  );
  const pages = pagesOf({ org: "org", project: "project" }).map((page) => page.split("?")[0]);
  assert.deepEqual(
    pages.filter((page) => !routes.includes(page)),
    [],
  );
  assert.ok(readFileSync(new URL("shell/route-error.tsx", app), "utf8").includes(`"${BROKEN}"`));
});
