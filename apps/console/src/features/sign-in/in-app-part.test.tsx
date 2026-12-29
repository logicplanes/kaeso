import { act, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { signedOut } from "~/test/fixtures";
import { methods } from "~/test/fixtures/public";
import { on } from "~/test/network";
import { renderApp } from "~/test/render";

type Load = typeof import("~/auth/in-app-load");
type Part = Awaited<ReturnType<Load["loadInApp"]>>;

const part = vi.hoisted(() => ({ asked: 0, loaded: undefined as Part | undefined, answer: (load: () => Promise<Part>) => load() }));

vi.mock("~/auth/in-app-load", async (original) => {
  const { loadInApp } = await original<Load>();
  return {
    loadedInApp: () => part.loaded,
    loadInApp: () => {
      part.asked++;
      return part.answer(loadInApp).then((m) => (part.loaded = m));
    },
  };
});

const inTheApp = () => Object.defineProperty(window, "kaesoShell", { configurable: true, value: { platform: "macos", post: () => undefined } });
const lead = () => screen.queryByRole("button", { name: "Continue in browser" });
const email = () => screen.queryByRole("textbox", { name: "Email" });

beforeEach(() => {
  part.asked = 0;
  part.loaded = undefined;
  part.answer = (load) => load();
  signedOut();
  on("GET", "auth/methods", methods({ app_handoff: true }));
  on("POST", "auth/methods", methods({ app_handoff: true }));
});

afterEach(() => {
  Reflect.deleteProperty(window, "kaesoShell");
});

describe("what the sign-in page needs only in the Kaeso app", () => {
  it("is never asked for in a browser", async () => {
    await renderApp("/sign-in");
    expect(await screen.findByRole("textbox", { name: "Email" })).toBeInTheDocument();
    expect(part.asked).toBe(0);
  });

  it("still leaves a way in with a password when it can't be fetched", async () => {
    inTheApp();
    part.answer = () => Promise.reject(new Error("The chunk couldn't be fetched."));
    const { user } = await renderApp("/sign-in");
    await user.type(await screen.findByRole("textbox", { name: "Email" }), "ada@example.com");
    await user.click(screen.getByRole("button", { name: "Continue" }));
    expect(await screen.findByLabelText("Password")).toBeInTheDocument();
  });

  it("is there before the page's first frame, so no other form stands there first", async () => {
    inTheApp();
    let arrive = () => {};
    part.answer = (load) => new Promise<void>((resolve) => (arrive = resolve)).then(load);
    const seen: string[] = [];
    const watch = new MutationObserver(() => void (email() && seen.push("email form")));
    watch.observe(document, { childList: true, subtree: true });
    void renderApp("/sign-in");
    await vi.waitFor(() => expect(part.asked).toBe(1));
    await act(() => new Promise((resolve) => setTimeout(resolve, 100)));
    expect(lead()).not.toBeInTheDocument();
    arrive();
    expect(await screen.findByRole("button", { name: "Continue in browser" })).toBeInTheDocument();
    watch.disconnect();
    expect(seen).toEqual([]);
  });
});
