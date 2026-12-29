import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const CANCELLED = "Importing a module script failed.";
const page = { default: "page" };

/** A route's loader as the build writes it, whose tries end as `ends` says. */
function loader(...ends: (Error | typeof page)[]) {
  const load = vi.fn(() => {
    const end = ends.shift();
    return end instanceof Error ? Promise.reject(end) : Promise.resolve(end);
  });
  return Object.assign(load, { toString: () => "()=>v(()=>import(`./_app-1a2B3c4.js`),__vite__mapDeps([0,1]))" });
}

const server = vi.fn<typeof fetch>();
const answers = (status: number, type = "text/javascript") => server.mockResolvedValue(new Response(null, { status, headers: { "content-type": type } }));

describe("a route's file", () => {
  let routeFile: typeof import("./route-file").routeFile;
  beforeEach(async () => {
    // The wait for someone who leaves is one for the whole page.
    vi.resetModules();
    ({ routeFile } = await import("./route-file"));
    vi.useFakeTimers();
    vi.stubGlobal("fetch", server.mockReset());
  });
  afterEach(() => {
    vi.useRealTimers();
    vi.unstubAllGlobals();
  });

  /** Milliseconds until the router hears that the file can't be loaded, and what it hears. */
  async function failure(load: () => Promise<unknown>) {
    const start = Date.now();
    const heard = routeFile(load)().then(
      () => Promise.reject(new Error("it loaded")),
      (error: Error) => ({ message: error.message, after: Date.now() - start }),
    );
    await vi.runAllTimersAsync();
    return heard;
  }

  it("is asked for once more when the browser cancelled it, and the router hears nothing", async () => {
    const load = loader(new TypeError(CANCELLED), page);
    await expect(routeFile(load)()).resolves.toBe(page);
    expect(load).toHaveBeenCalledTimes(2);
    expect(server).not.toHaveBeenCalled();
  });

  it("that is gone fails at once after the second try, in every browser", async () => {
    answers(404, "text/plain");
    const inSafari = loader(new TypeError(CANCELLED), new TypeError(CANCELLED));
    expect((await failure(inSafari)).after).toBe(0);
    expect(inSafari).toHaveBeenCalledTimes(2);
    expect(server).toHaveBeenCalledWith(
      expect.objectContaining({ pathname: expect.stringMatching(/\/_app-1a2B3c4\.js$/) as string }),
      expect.objectContaining({ cache: "no-store" }),
    );

    const message = "Failed to fetch dynamically imported module: https://kaeso.example.com/assets/_app-1a2B3c4.js";
    expect(await failure(loader(new TypeError(message), new TypeError(message)))).toEqual({ message, after: 0 });
    expect(server).toHaveBeenCalledTimes(1);
  });

  it("that is gone fails at once too where a server answers with the console's page, and offline", async () => {
    answers(200, "text/html");
    expect((await failure(loader(new TypeError(CANCELLED), new TypeError(CANCELLED)))).after).toBe(0);
    server.mockRejectedValue(new TypeError("Load failed"));
    expect((await failure(loader(new TypeError(CANCELLED), new TypeError(CANCELLED)))).after).toBe(0);
  });

  it("that is still there fails only after five seconds, since someone may be leaving, and the next one doesn't wait again", async () => {
    answers(200);
    const cancelled = () => loader(new TypeError(CANCELLED), new TypeError(CANCELLED));
    expect((await failure(cancelled())).after).toBe(5_000);
    expect((await failure(cancelled())).after).toBe(0);
  });

  it("that was cancelled because someone leaves says nothing, though the browser refuses to say whether it is still there", async () => {
    server.mockRejectedValue(new TypeError("Load failed"));
    dispatchEvent(new Event("beforeunload"));
    const heard = vi.fn();
    const load = loader(new TypeError(CANCELLED), new TypeError(CANCELLED), page);
    void routeFile(load)().then(heard, heard);
    await vi.advanceTimersByTimeAsync(4_900);
    expect(heard).not.toHaveBeenCalled();
    // It was a download, or they came back.
    await vi.advanceTimersByTimeAsync(200);
    expect(heard).toHaveBeenCalledExactlyOnceWith(page);
    expect(load).toHaveBeenCalledTimes(3);
  });

  it("that is gone still fails after someone nearly left, and at once when that is long ago", async () => {
    answers(404);
    const gone = () => loader(...Array.from({ length: 3 }, () => new TypeError(CANCELLED)));
    dispatchEvent(new Event("beforeunload"));
    expect((await failure(gone())).after).toBe(5_000);
    expect((await failure(gone())).after).toBe(0);
    // Each time someone leaves, it waits anew.
    dispatchEvent(new Event("beforeunload"));
    expect((await failure(gone())).after).toBe(5_000);
  });

  // The router remembers in the tab which messages it has reloaded for.
  it("names the running build in its failure, whichever file it was, so the next update brings a reload of its own", async () => {
    answers(404);
    const { message } = await failure(loader(new TypeError(CANCELLED), new TypeError(CANCELLED)));
    expect(message).toMatch(/^Importing a module script failed\. .*\/route-file\.ts/);
    const other = Object.assign(loader(new TypeError(CANCELLED), new TypeError(CANCELLED)), { toString: () => '()=>import("./logs-5d6E7f8.js")' });
    expect((await failure(other)).message).toBe(message);
  });

  it("that breaks as it runs fails as it did", async () => {
    expect(await failure(loader(new Error("boom"), new Error("boom")))).toEqual({ message: "boom", after: 0 });
    expect(server).not.toHaveBeenCalled();
  });
});
