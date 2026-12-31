import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { openedAlone } from "./opening";

type Listener = (event: { data: unknown }) => void;

/** Every tab's channel, as a browser joins them: a message reaches all but its sender, a moment later. */
const tabs = new Set<FakeChannel>();
class FakeChannel {
  onmessage: Listener | null = null;
  constructor(readonly name: string) {
    tabs.add(this);
  }
  postMessage(data: unknown) {
    for (const tab of tabs) if (tab !== this && tab.name === this.name) setTimeout(() => tab.onmessage?.({ data }), 5);
  }
  close() {
    tabs.delete(this);
  }
}

const tab = () => {
  const opened = vi.fn();
  void openedAlone().then((alone) => alone && opened());
  return opened;
};

beforeEach(() => {
  vi.useFakeTimers();
  vi.stubGlobal("BroadcastChannel", FakeChannel);
});
afterEach(() => {
  tabs.clear();
  delete window.kaesoShell;
  vi.unstubAllGlobals();
  vi.useRealTimers();
});

describe("opening Kaeso", () => {
  it("is the first tab, and none that is opened beside it in the middle of work", async () => {
    const first = tab();
    await vi.advanceTimersByTimeAsync(1000);
    expect(first).toHaveBeenCalledTimes(1);
    const second = tab();
    await vi.advanceTimersByTimeAsync(1000);
    expect(second).not.toHaveBeenCalled();
    tabs.clear();
    const later = tab();
    await vi.advanceTimersByTimeAsync(1000);
    expect(later, "once all were closed").toHaveBeenCalledTimes(1);
  });

  it("is one of several tabs a browser brings back at once", async () => {
    const all = [tab()];
    await vi.advanceTimersByTimeAsync(2);
    all.push(tab());
    await vi.advanceTimersByTimeAsync(2);
    all.push(tab());
    await vi.advanceTimersByTimeAsync(1000);
    expect(all.map((opened) => opened.mock.calls.length)).toEqual([1, 0, 0]);
  });

  it("is left to the older of two that ask at the same time", async () => {
    const opened = tab();
    const other = new FakeChannel("kaeso-tabs");
    const heard: unknown[] = [];
    other.onmessage = ({ data }) => heard.push(data);
    other.postMessage({ type: "who", since: 1 });
    await vi.advanceTimersByTimeAsync(100);
    expect(heard, "the younger one says nothing to the older").toEqual([]);
    await vi.advanceTimersByTimeAsync(1000);
    expect(opened).toHaveBeenCalledTimes(1);
    other.postMessage({ type: "who", since: 1 });
    await vi.advanceTimersByTimeAsync(100);
    expect(heard, "but once it is open, it is there for any").toEqual([{ type: "here", to: 1 }]);
  });

  it("is each start of an app", async () => {
    window.kaesoShell = { platform: "macos", post: () => undefined };
    tab();
    const another = tab();
    await vi.advanceTimersByTimeAsync(10);
    expect(another).toHaveBeenCalledTimes(1);
  });

  it("is every load where a browser has no channel between tabs", async () => {
    vi.stubGlobal("BroadcastChannel", undefined);
    const opened = tab();
    await vi.advanceTimersByTimeAsync(10);
    expect(opened).toHaveBeenCalledTimes(1);
  });
});
