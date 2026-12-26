import { expect, it, vi } from "vitest";
import { apply, load, t } from "~/i18n";
import { withLateTexts } from "./late-windows";

const german = vi.hoisted(() => ({ failures: 0, asked: 0 }));

vi.mock("virtual:kaeso-catalog/de", async (importOriginal) => {
  const real = await importOriginal<typeof import("virtual:kaeso-catalog/de")>();
  const late = () => {
    german.asked++;
    return german.failures-- > 0 ? Promise.reject(new Error("The chunk couldn't be fetched.")) : real.late();
  };
  return { ...real, late };
});

const words = () => t("shell.feedback.send", "Send feedback");

it("a late window opened in English turns German with the console", async () => {
  apply(await load("de"));
  expect(german.asked, "no page asks for the texts of these windows").toBe(0);
  expect(words()).toBe("Send feedback");

  apply(await load("en"));
  expect(await withLateTexts(Promise.resolve("window"))).toBe("window");
  expect(german.asked).toBe(0);
  apply(await load("de"));
  expect(words()).toBe("Feedback senden");
});

it("a late window waits for its texts, asks for them once more when they don't arrive, and again when it is opened again", async () => {
  vi.resetModules();
  const { apply, load, t } = await import("~/i18n");
  const { withLateTexts } = await import("./late-windows");
  const words = () => t("shell.feedback.send", "Send feedback");
  apply(await load("de"));
  expect(words()).toBe("Send feedback");

  german.failures = 2;
  await expect(withLateTexts(Promise.resolve("window"))).rejects.toThrow("The texts couldn't be fetched.");
  german.failures = 1;
  expect(await withLateTexts(Promise.resolve("window"))).toBe("window");
  expect(words()).toBe("Feedback senden");

  apply(await load("zh-CN"));
  expect(words()).not.toBe("Send feedback");
});
