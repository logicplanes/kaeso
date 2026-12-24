import { expect, it, vi } from "vitest";
import { errorFromResponse } from "~/api/errors";
import { apply, load } from "./index";

const german = vi.hoisted(() => ({ reachable: false, asked: 0 }));

vi.mock("virtual:kaeso-catalog/de", async (importOriginal) => {
  const real = await importOriginal<typeof import("virtual:kaeso-catalog/de")>();
  const errors = () => {
    german.asked++;
    return german.reachable ? real.errors() : Promise.reject(new Error("The chunk couldn't be fetched."));
  };
  return { ...real, errors };
});

const refused = async (message: string) =>
  (await errorFromResponse(new Response(JSON.stringify({ error: { type: "unauthenticated", message } }), { status: 401 }))).message;
const ENDED = "Your session has ended; sign in again.";

it("the gateway's errors load their texts with the first error past being signed out, again after a failure, and with each language after it", async () => {
  apply(await load("de"));
  expect(german.asked).toBe(0);
  expect(await refused("Sign in first.")).toBe("Bitte zuerst anmelden.");
  expect(german.asked).toBe(0);
  expect(await refused(ENDED)).toBe(ENDED);
  expect(german.asked).toBeGreaterThan(0);

  german.reachable = true;
  expect(await refused(ENDED)).toBe("Die Sitzung ist abgelaufen; bitte erneut anmelden.");
  const asked = german.asked;
  await refused(ENDED);
  expect(german.asked).toBe(asked);

  const chinese = await load("zh-CN");
  apply(chinese);
  const { translateMessage } = await import("~/api/gateway-errors");
  expect(translateMessage(ENDED)).toBe("会话已结束，请重新登录。");
});
