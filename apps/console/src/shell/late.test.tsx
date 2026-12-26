import { lazy } from "react";
import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Contained, Late, onPartMissing } from "./late";
import { MissingPart } from "./missing-part";
import { CommandPaletteHost } from "./palette";
import "./listeners";

// Every update names the files anew, so a tab that was open before asks for one that is gone.
const gone = () => Promise.reject(new TypeError("Failed to fetch dynamically imported module"));
vi.mock("./palette-ui", () => {
  throw new TypeError("Failed to fetch dynamically imported module");
});

describe("a part whose code comes late", () => {
  const said = vi.fn();
  const unsaid = vi.fn();
  beforeEach(() => {
    said.mockReset();
    onPartMissing(said, unsaid);
    vi.spyOn(console, "error").mockImplementation(() => undefined);
    vi.spyOn(console, "warn").mockImplementation(() => undefined);
  });
  afterEach(() => void vi.restoreAllMocks());

  it("shows once it is there, after its fallback", async () => {
    let arrive = () => {};
    const Part = lazy(() => new Promise<{ default: () => string }>((resolve) => (arrive = () => resolve({ default: () => "The part" }))));
    render(
      <Late fallback={<p>On its way</p>}>
        <Part />
      </Late>,
    );
    expect(screen.getByText("On its way")).toBeInTheDocument();
    await act(async () => arrive());
    expect(await screen.findByText("The part")).toBeInTheDocument();
    expect(said).not.toHaveBeenCalled();
  });

  it("leaves only its own place when it can't be loaded, and says so", async () => {
    const Part = lazy(gone);
    const failed = vi.fn();
    render(
      <main>
        <h1>The page</h1>
        <Late fallback={<p>On its way</p>} failed={<p>Not here</p>} onFail={failed}>
          <Part />
        </Late>
      </main>,
    );
    expect(await screen.findByText("Not here")).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "The page" })).toBeInTheDocument();
    expect(screen.queryByText("On its way")).not.toBeInTheDocument();
    expect(said).toHaveBeenCalledOnce();
    expect(failed).toHaveBeenCalledOnce();
  });

  it("says so once the notice is there, where a part was missing before it", async () => {
    vi.resetModules();
    const fresh = await import("./late");
    fresh.sayPartIsMissing();
    fresh.sayPartIsMissing();
    fresh.onPartMissing(said, unsaid);
    expect(said).toHaveBeenCalledOnce();
    fresh.onPartMissing(said, unsaid);
    expect(said).toHaveBeenCalledOnce();
  });

  it("says nothing any more where the part came before the notice did", async () => {
    vi.resetModules();
    const fresh = await import("./late");
    fresh.sayPartIsMissing();
    fresh.sayPartIsThere();
    fresh.onPartMissing(said, unsaid);
    expect(said).not.toHaveBeenCalled();
  });

  it("says nothing where nobody misses it", async () => {
    const Part = lazy(gone);
    render(
      <Late quiet failed={<p>Not here</p>}>
        <Part />
      </Late>,
    );
    expect(await screen.findByText("Not here")).toBeInTheDocument();
    expect(said).not.toHaveBeenCalled();
  });

  it("says so in the page itself where the part is all of it", async () => {
    const Part = lazy(gone);
    render(
      <Late quiet failed={<MissingPart again={() => undefined} />}>
        <Part />
      </Late>,
    );
    expect(await screen.findByText("Part of the console couldn't load")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Reload" })).toBeInTheDocument();
    expect(said).not.toHaveBeenCalled();
  });

  it("keeps a banner that breaks away from the page it stands on", () => {
    const Broken = () => {
      throw new Error("broken");
    };
    render(
      <main>
        <Contained>
          <Broken />
        </Contained>
        <p>The page</p>
      </main>,
    );
    expect(screen.getByText("The page")).toBeInTheDocument();
    expect(said).toHaveBeenCalledOnce();
  });

  it("offers to reload each time search is asked for and its code is gone", async () => {
    render(
      <main>
        <p>The page</p>
        <CommandPaletteHost />
      </main>,
    );
    for (const times of [1, 2]) {
      said.mockClear();
      // Its code is asked for with the first key of the two, which says nothing by itself, not in the log either.
      fireEvent.keyDown(window, { key: "Control", ctrlKey: true });
      expect(said).not.toHaveBeenCalled();
      fireEvent.keyDown(window, { key: "k", ctrlKey: true });
      expect(screen.getByRole("dialog", { name: "Command palette" })).toHaveAttribute("aria-busy", "true");
      await waitFor(() => expect(said, `press ${times}`).toHaveBeenCalled());
      expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
      expect(screen.getByText("The page")).toBeInTheDocument();
    }
  });
});
