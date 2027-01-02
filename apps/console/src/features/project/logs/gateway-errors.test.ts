import { renderHook, waitFor } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { apply, load } from "~/i18n";
import { useGatewayErrors } from "./messages";

const german = vi.hoisted(() => ({ reachable: false, asked: 0 }));
const rules = vi.hoisted(() => ({ gone: false, loading: undefined as Promise<unknown> | undefined }));

vi.mock("virtual:kaeso-catalog/de", async (importOriginal) => {
  const real = await importOriginal<typeof import("virtual:kaeso-catalog/de")>();
  const errors = () => {
    german.asked++;
    return german.reachable ? real.errors() : Promise.reject(new Error("The chunk couldn't be fetched."));
  };
  return { ...real, errors };
});
vi.mock("~/api/gateway-rules", async (importOriginal) => {
  const real = await importOriginal<typeof import("~/api/gateway-rules")>();
  const loadGatewayErrors = () => {
    const loading = rules.gone ? Promise.reject(new Error("The chunk is gone.")) : real.loadGatewayErrors();
    rules.loading = loading;
    return loading;
  };
  return { ...real, loadGatewayErrors };
});

const ENDED = "Your session has ended; sign in again.";
const page = () => renderHook(() => useGatewayErrors()).result;

it("a page asks again for the gateway's errors until their texts are in, and keeps them for its language only", async () => {
  const first = page();
  await waitFor(() => expect(first.current?.translateMessage(ENDED)).toBe(ENDED));
  expect(page().current).toBeDefined();

  apply({ ...(await load("de")) });
  rules.gone = true;
  const gone = page();
  expect(gone.current).toBeUndefined();
  await new Promise((done) => setTimeout(done));
  expect(gone.current).toBeUndefined();

  rules.gone = false;
  const failed = page();
  await waitFor(() => expect(failed.current).toBeDefined());
  expect(failed.current?.translateMessage(ENDED)).toBe(ENDED);
  const asked = german.asked;

  german.reachable = true;
  const again = page();
  expect(again.current).toBeUndefined();
  await waitFor(() => expect(again.current).toBeDefined());
  expect(german.asked).toBeGreaterThan(asked);
  expect(again.current?.translateMessage(ENDED)).toBe("Die Sitzung ist abgelaufen; bitte erneut anmelden.");
  expect(page().current).toBeDefined();
});

it("a page left before the gateway's errors are in still keeps them for the next one", async () => {
  apply({ ...(await load("en")) });
  const left = renderHook(() => useGatewayErrors());
  expect(left.result.current).toBeUndefined();
  left.unmount();
  await rules.loading;
  // The next page can't fetch them itself.
  rules.gone = true;
  expect(page().current?.translateMessage(ENDED)).toBe(ENDED);
  expect(left.result.current).toBeUndefined();
});
