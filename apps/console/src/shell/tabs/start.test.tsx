import { describe, expect, it, vi } from "vitest";
import { startWindowTabs } from "./start";

describe("a window that draws its pages in tabs, at start", () => {
  it("opens its tab at the window's page and tells the app at once", () => {
    window.history.replaceState(null, "", "/sign-in?next=%2Fkeys#top");
    const post = vi.fn();
    const { router, routers, view } = startWindowTabs({ saved: null }, post);
    expect(router.state.location.href).toBe("/sign-in?next=%2Fkeys#top");
    expect(post).toHaveBeenCalledWith(expect.objectContaining({ type: "tabs", tabs: [expect.objectContaining({ url: "/sign-in?next=%2Fkeys#top" })] }));
    expect(routers()).toEqual([router]);
    expect(view).not.toBeNull();
  });
});
