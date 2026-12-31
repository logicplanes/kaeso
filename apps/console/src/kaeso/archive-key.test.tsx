import { render } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { applyLanguage } from "~/test/language";
import { archiveKeyHint, archiveTokenHint } from "./archive-key";

const said = (hint: React.ReactNode) => render(<p>{hint}</p>).container.textContent;

describe("what archiving takes with it", () => {
  afterEach(() => applyLanguage("en"));

  it("names a token entry's limits between what stops and what stays", () => {
    expect(said(archiveTokenHint("open-webui", 1))).toBe("Apps that sign in through open-webui stop at once. Its limit goes with it. Its history stays.");
    expect(said(archiveTokenHint("open-webui", 0))).toBe("Apps that sign in through open-webui stop at once. Its history stays.");
  });

  it("puts a space between sentences in German and none in Chinese", async () => {
    await applyLanguage("de");
    expect(said(archiveKeyHint({ name: "web" }, 2))).toMatch(/nicht mehr\. 2 eigene Limits entfallen\. Das ist endgültig; der Verlauf bleibt\.$/);
    await applyLanguage("zh-CN");
    expect(said(archiveKeyHint({ name: "web" }, 2))).toMatch(/停止工作。相关的 2 个限额会一并移除。此操作无法撤销；历史记录会保留。$/);
  });
});
