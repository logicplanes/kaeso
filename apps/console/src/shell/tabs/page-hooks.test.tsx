import { render } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { TabContext, type TabHandle } from "./context";
import { usePageBusy, useUnmount } from "./page-hooks";

function tab(front: { shown: boolean }) {
  const kept = new Map<object, () => void>();
  const working = vi.fn();
  const handle: TabHandle = {
    id: "t",
    shown: () => front.shown,
    pathname: () => "/",
    report: vi.fn(),
    working,
    keep: (key, cleanup) => kept.set(key, cleanup),
    release: (key) => kept.delete(key),
  };
  return { handle, kept, working };
}

function Stream({ stop, busy = false }: { stop: () => void; busy?: boolean }) {
  useUnmount(stop);
  usePageBusy(busy);
  return null;
}

describe("a page in a window's tab", () => {
  it("keeps going while its tab is behind another and stops once the page is gone", () => {
    const front = { shown: true };
    const { handle, kept } = tab(front);
    const stop = vi.fn();
    const view = render(
      <TabContext value={handle}>
        <Stream stop={stop} />
      </TabContext>,
    );
    front.shown = false;
    view.unmount();
    expect(stop).not.toHaveBeenCalled();
    expect(kept.size).toBe(2);
    for (const cleanup of kept.values()) cleanup();
    expect(stop).toHaveBeenCalledOnce();
  });

  it("stops at once when the page goes from the tab in front, and outside tabs", () => {
    const { handle } = tab({ shown: true });
    const stop = vi.fn();
    render(
      <TabContext value={handle}>
        <Stream stop={stop} />
      </TabContext>,
    ).unmount();
    expect(stop).toHaveBeenCalledOnce();
    const alone = vi.fn();
    render(<Stream stop={alone} />).unmount();
    expect(alone).toHaveBeenCalledOnce();
  });

  it("tells its tab while it works, and that it stopped once it is gone", () => {
    const { handle, working } = tab({ shown: true });
    const view = render(
      <TabContext value={handle}>
        <Stream stop={() => undefined} busy />
      </TabContext>,
    );
    expect(working).toHaveBeenLastCalledWith(expect.any(Object), true);
    view.unmount();
    expect(working).toHaveBeenLastCalledWith(expect.any(Object), false);
  });
});
