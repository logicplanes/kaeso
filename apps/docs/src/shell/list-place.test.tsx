import { afterEach, describe, expect, it } from "vitest";
import { act, renderHook } from "@testing-library/react";
import type { NavGroup } from "~/markdown/ast";
import { SIDEBAR_STORAGE_KEY, openedByHand, useListPlace } from "./list-place";

const group = (id: string, ...paths: string[]): NavGroup => ({ id, label: id, items: paths.map((path) => ({ path, label: path, depth: 0 })) });
const nav = [group("start", "/"), group("guides", "/guides", "/guides/keys"), group("api", "/api", "/api/errors")];

afterEach(() => localStorage.clear());

const at = (path: string) => renderHook(({ pathname }) => useListPlace(nav, pathname), { initialProps: { pathname: path } });

describe("what the list keeps open", () => {
  it("is every page chosen from it, until one comes from elsewhere", () => {
    const { result, rerender } = at("/guides/keys");
    act(() => result.current.press("/api/errors"));
    rerender({ pathname: "/api/errors" });
    expect(result.current).toMatchObject({ page: "/api/errors", held: ["/guides/keys", "/api/errors"], arrivals: 0, turns: {} });
    rerender({ pathname: "/guides" });
    expect(result.current).toMatchObject({ page: "/guides", held: ["/guides"], arrivals: 1, turns: { api: 1 } });
  });

  it("is settled anew by pressing a group's heading", () => {
    const { result, rerender } = at("/guides/keys");
    act(() => result.current.press("/api"));
    rerender({ pathname: "/api" });
    const guides = nav[1];
    if (guides) act(() => result.current.toggle(guides));
    expect(result.current.held).toEqual(["/api"]);
  });

  it("leaves a group somebody opened as it is", () => {
    localStorage.setItem(`kaeso:${SIDEBAR_STORAGE_KEY}:group:guides`, "true");
    expect(openedByHand("guides")).toBe(true);
    expect(openedByHand("api")).toBe(false);
    const { result, rerender } = at("/");
    rerender({ pathname: "/guides" });
    expect(result.current.turns).toEqual({ start: 1 });
  });

  it("goes on in another language", () => {
    const first = at("/guides/keys");
    act(() => first.result.current.press("/api/errors"));
    first.rerender({ pathname: "/api/errors" });
    first.unmount();
    const { result } = at("/de/api/errors");
    expect(result.current).toMatchObject({ page: "/api/errors", held: ["/guides/keys", "/api/errors"], resumed: true });
  });
});
