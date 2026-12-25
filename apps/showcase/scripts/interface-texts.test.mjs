import { test } from "node:test";
import assert from "node:assert/strict";
import { interfaceTexts } from "./interface-texts.mjs";

test("finds the texts a component translates, once each, and nothing computed", () => {
  const code = `
    const a = t("Create key");
    const b = <Button aria-label={docsText(lang, "Search")}>{t("Create key")}</Button>;
    const c = docsText(lang, open ? "Hide code" : \`Show
      code\`);
    const d = docsText(lang, page.title) + t(label) + other("Not this");
  `;
  assert.deepEqual(interfaceTexts(code), ["Create key", "Search", "Hide code", "Show code"]);
});
