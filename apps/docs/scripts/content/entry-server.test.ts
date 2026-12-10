import { afterEach, describe, expect, it, vi } from "vitest";
import type { RenderPage } from "./prerender.ts";

const broken = vi.hoisted(() => ({ loader: false, component: false }));

vi.mock("~/page/load", async (importOriginal) => {
  const actual = await importOriginal<{ loadPage: (...args: unknown[]) => Promise<unknown> }>();
  return { ...actual, loadPage: (...args: unknown[]) => (broken.loader ? Promise.reject(new Error("chunk missing")) : actual.loadPage(...args)) };
});

vi.mock("~/page/page-actions", async (importOriginal) => {
  const actual = await importOriginal<{ PageActions: (props: object) => unknown }>();
  return {
    ...actual,
    PageActions: (props: object) => {
      if (broken.component) throw new Error("can't draw the actions");
      return actual.PageActions(props);
    },
  };
});

const serverEntry = new URL("../../src/entry-server.tsx", import.meta.url).pathname;
const { renderPage } = (await import(/* @vite-ignore */ serverEntry)) as { renderPage: RenderPage };

afterEach(() => {
  broken.loader = false;
  broken.component = false;
});

describe("a page the build can't render", () => {
  it("fails the build with its address when its content doesn't load", async () => {
    broken.loader = true;
    await expect(renderPage("/guides/keys-and-limits")).rejects.toThrow("/guides/keys-and-limits didn't render: Error: chunk missing");
  });

  it("fails the build with its address when a part of it can't draw", async () => {
    broken.component = true;
    await expect(renderPage("/de/guides/keys-and-limits")).rejects.toThrow(/\/de\/guides\/keys-and-limits didn't render: Error: can't draw the actions/);
  });
});
