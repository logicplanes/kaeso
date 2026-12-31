import { lazy, Suspense, useState } from "react";
import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, onTestFinished, vi } from "vitest";
import { Late, onPartMissing } from "./late";
import { lazyReady } from "./lazy-ready";

function Banner({ title }: { title: string }) {
  return <p>{title}</p>;
}

const page = (part: React.ReactNode) => <Suspense fallback={<p>Loading</p>}>{part}</Suspense>;

describe("a part split from its page", () => {
  it("draws with the page once the route preloaded its code, where a plain lazy part shows its fallback first", async () => {
    const Ready = lazyReady(() => Promise.resolve(Banner));
    const Plain = lazy(() => Promise.resolve({ default: Banner }));
    await Ready.preload();

    const ready = render(page(<Ready title="2 projects use retiring models" />));
    expect(screen.getByText("2 projects use retiring models")).toBeInTheDocument();
    expect(screen.queryByText("Loading")).not.toBeInTheDocument();
    ready.unmount();

    render(page(<Plain title="2 projects use retiring models" />));
    expect(screen.getByText("Loading")).toBeInTheDocument();
    expect(await screen.findByText("2 projects use retiring models")).toBeInTheDocument();
  });

  it("loads on its own when nothing preloaded it, and loads once", async () => {
    let loads = 0;
    const Ready = lazyReady(() => {
      loads += 1;
      return Promise.resolve(Banner);
    });
    render(page(<Ready title="Kaeso 40.4.2" />));
    expect(screen.getByText("Loading")).toBeInTheDocument();
    expect(await screen.findByText("Kaeso 40.4.2")).toBeInTheDocument();
    await Ready.preload();
    expect(loads).toBe(1);
  });

  it("asks once more for code whose loading was cancelled, and draws it", async () => {
    let loads = 0;
    const Ready = lazyReady(() => (++loads === 1 ? Promise.reject(new TypeError("Importing a module script failed.")) : Promise.resolve(Banner)));
    render(page(<Ready title="Kaeso 40.4.2" />));
    expect(await screen.findByText("Kaeso 40.4.2")).toBeInTheDocument();
    expect(loads).toBe(2);
  });

  it("keeps still when its code was cancelled because someone leaves the page: no error, no notice, and nothing of the page goes", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const logged = vi.spyOn(console, "error").mockImplementation(() => undefined);
    const said = vi.fn();
    onPartMissing(said, () => undefined);
    onTestFinished(() => {
      vi.useRealTimers();
      vi.restoreAllMocks();
      vi.unstubAllGlobals();
    });
    vi.stubGlobal("fetch", () => Promise.reject(new TypeError("Load failed")));
    let loads = 0;
    const Ready = lazyReady(() => (++loads <= 2 ? Promise.reject(new TypeError("Importing a module script failed.")) : Promise.resolve(Banner)));
    dispatchEvent(new Event("beforeunload"));
    render(
      <>
        <h1>Overview</h1>
        <Late fallback={<p>Loading</p>}>
          <Ready title="Kaeso 40.4.2" />
        </Late>
      </>,
    );
    await act(() => vi.advanceTimersByTimeAsync(4_000));
    expect(loads).toBe(2);
    expect(screen.getByRole("heading", { name: "Overview" })).toBeInTheDocument();
    expect(screen.getByText("Loading")).toBeInTheDocument();
    // Whoever is still here gets it after all.
    await act(() => vi.advanceTimersByTimeAsync(2_000));
    expect(screen.getByText("Kaeso 40.4.2")).toBeInTheDocument();
    expect(said).not.toHaveBeenCalled();
    expect(logged).not.toHaveBeenCalled();
  });

  it("has a try of its own for whoever asks while an older one still fails", async () => {
    let fail = () => {};
    let loads = 0;
    const older = new Promise<never>((_, reject) => (fail = () => reject(new Error("offline"))));
    const Ready = lazyReady(() => (++loads <= 2 ? older : Promise.resolve(Banner)));
    void Ready.preload();
    render(page(<Ready title="Kaeso 40.4.2" />));
    fail();
    expect(await screen.findByText("Kaeso 40.4.2")).toBeInTheDocument();
    expect(loads).toBe(3);
  });

  it("tries again later after its code failed to load twice", async () => {
    let loads = 0;
    const Ready = lazyReady(() => (++loads <= 2 ? Promise.reject(new Error("offline")) : Promise.resolve(Banner)));
    await Ready.preload();
    expect(loads).toBe(2);
    await Ready.preload();
    render(page(<Ready title="Kaeso 40.4.2" />));
    expect(screen.getByText("Kaeso 40.4.2")).toBeInTheDocument();
    expect(loads).toBe(3);
  });

  it("is quiet about code that was fetched ahead and couldn't be had: only whoever is shown the part hears of it", async () => {
    const Part = lazyReady<object>(() => Promise.reject(new TypeError("Importing a module script failed.")));
    await expect(Part.preload()).resolves.toBeUndefined();
  });

  it("is fetched again when it is asked for again, and not when what asked for it closes", async () => {
    vi.spyOn(console, "error").mockImplementation(() => undefined);
    const said = vi.fn();
    const unsaid = vi.fn();
    onPartMissing(said, unsaid);
    onTestFinished(() => {
      onPartMissing(
        () => undefined,
        () => undefined,
      );
      vi.restoreAllMocks();
    });
    let loads = 0;
    const Ready = lazyReady(() => (++loads <= 2 ? Promise.reject(new Error("offline")) : Promise.resolve(Banner)));
    function Window() {
      const [open, setOpen] = useState(false);
      return (
        <>
          <button onClick={() => setOpen(true)}>Open</button>
          <Late asked={open} onFail={() => setOpen(false)}>
            {(open || loads > 0) && <Ready title="Kaeso 40.4.2" />}
          </Late>
        </>
      );
    }
    render(<Window />);
    fireEvent.click(screen.getByRole("button", { name: "Open" }));
    await waitFor(() => expect(said).toHaveBeenCalledOnce());
    await act(() => new Promise((resolve) => setTimeout(resolve, 20)));
    expect(loads).toBe(2);
    expect(unsaid).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Open" }));
    expect(await screen.findByText("Kaeso 40.4.2")).toBeInTheDocument();
    expect(loads).toBe(3);
    expect(unsaid).toHaveBeenCalledOnce();
  });

  it("comes with another try in its own place", async () => {
    vi.spyOn(console, "error").mockImplementation(() => undefined);
    const unsaid = vi.fn();
    onPartMissing(() => undefined, unsaid);
    onTestFinished(() => void vi.restoreAllMocks());
    let loads = 0;
    const Ready = lazyReady(() => (++loads <= 2 ? Promise.reject(new Error("offline")) : Promise.resolve(Banner)));
    render(
      <Late quiet failed={(again) => <button onClick={again}>Try again</button>}>
        <Ready title="Kaeso 40.4.2" />
      </Late>,
    );
    fireEvent.click(await screen.findByRole("button", { name: "Try again" }));
    expect(await screen.findByText("Kaeso 40.4.2")).toBeInTheDocument();
    expect(loads).toBe(3);
    // What was said is about another part.
    expect(unsaid).not.toHaveBeenCalled();
  });
});
