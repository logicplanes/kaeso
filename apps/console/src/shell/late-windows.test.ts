import { expect, it, vi } from "vitest";
import { apply, load, t } from "~/i18n";
import { withLateTexts } from "./late-windows";

const german = vi.hoisted(() => ({ reachable: true, asked: 0 }));

vi.mock("virtual:kaeso-catalog/de", async (importOriginal) => {
  const real = await importOriginal<typeof import("virtual:kaeso-catalog/de")>();
  const late = () => {
    german.asked++;
    return german.reachable ? real.late() : Promise.reject(new Error("The chunk couldn't be fetched."));
  };
  return { ...real, late };
});

const words = () => t("shell.feedback.send", "Send feedback");

it("a late window of the frame waits for its texts, which no page loads before, and a change of language brings them along", async () => {
  expect(await withLateTexts(Promise.resolve("window"))).toBe("window");
  expect(german.asked).toBe(0);

  apply(await load("de"));
  expect(german.asked).toBe(0);
  expect(words()).toBe("Send feedback");
  german.reachable = false;
  await expect(withLateTexts(Promise.resolve("window"))).rejects.toThrow("The texts couldn't be fetched.");
  german.reachable = true;
  expect(await withLateTexts(Promise.resolve("window"))).toBe("window");
  expect(words()).toBe("Feedback senden");

  apply(await load("zh-CN"));
  expect(words()).not.toBe("Send feedback");
});
