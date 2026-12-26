import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { useEntered } from "~/kaeso/entered";
import { Late } from "./late";
import { MissingPart } from "./missing-part";

const ENTRY = "/assets/index-1a2B3c4.js";
const server = vi.fn<typeof fetch>();

describe("where a part couldn't load", () => {
  const reload = vi.spyOn(window.location, "reload").mockImplementation(() => undefined);
  const entry = document.createElement("script");
  beforeEach(() => {
    reload.mockClear();
    entry.type = "module";
    entry.setAttribute("src", ENTRY);
    // As text: the test's page would fetch it.
    vi.spyOn(document, "querySelector").mockImplementation((of) => (of === "script[type=module][src]" ? entry : document.body.querySelector(of)));
    vi.stubGlobal("fetch", server.mockReset());
  });
  afterEach(() => {
    vi.mocked(document.querySelector).mockRestore();
    vi.unstubAllGlobals();
  });
  const runs = (file: string) => server.mockResolvedValue(new Response(`<script type="module" src="${file}"></script>`));

  it("offers another try while the same version runs, and takes it by itself once the device is online again", async () => {
    runs(ENTRY);
    const again = vi.fn();
    render(<MissingPart again={again} />);
    await act(() => Promise.resolve());
    expect(screen.getByText(/^Check your connection and try again/)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Try again" }));
    expect(again).toHaveBeenCalledTimes(1);
    fireEvent(window, new Event("online"));
    expect(again).toHaveBeenCalledTimes(2);
    expect(server).toHaveBeenCalledWith("/", expect.objectContaining({ cache: "no-store" }));
  });

  it("offers only to reload once another version runs, since its files are gone for good", async () => {
    runs("/assets/index-5d6E7f8.js");
    render(<MissingPart again={() => undefined} />);
    expect(await screen.findByText(/^Kaeso was updated since you opened it/)).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Try again" })).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Reload" }));
    expect(reload).toHaveBeenCalledOnce();
  });

  it("offers another try when nobody answers", async () => {
    server.mockRejectedValue(new TypeError("Failed to fetch"));
    render(<MissingPart again={() => undefined} />);
    await act(() => Promise.resolve());
    expect(screen.getByRole("button", { name: "Try again" })).toBeInTheDocument();
  });

  it("has the browser ask before it reloads while something is entered in a window, and only then", async () => {
    server.mockRejectedValue(new TypeError("Failed to fetch"));
    const asks = () => !window.dispatchEvent(new Event("beforeunload", { cancelable: true }));
    function Window({ entered }: { entered: boolean }) {
      useEntered(entered);
      return <MissingPart again={() => undefined} />;
    }
    const { rerender } = render(<Window entered={false} />);
    await act(() => Promise.resolve());
    const press = () => fireEvent.click(screen.getByRole("button", { name: "Reload" }));
    press();
    expect(asks()).toBe(false);
    rerender(<Window entered />);
    press();
    expect(asks()).toBe(true);
    // The next one is none of ours, such as a link that leads elsewhere.
    expect(asks()).toBe(false);
    rerender(<Window entered={false} />);
    press();
    expect(asks()).toBe(false);
  });

  it("keeps the focus on its button while the page around it is drawn again", async () => {
    runs(ENTRY);
    const Broken = () => {
      throw new Error("lost");
    };
    vi.spyOn(console, "error").mockImplementation(() => undefined);
    const page = () => (
      <Late quiet failed={(again) => <MissingPart again={again} />}>
        <Broken />
      </Late>
    );
    const { rerender } = render(page());
    await act(() => Promise.resolve());
    const button = screen.getByRole("button", { name: "Try again" });
    button.focus();
    rerender(page());
    rerender(page());
    expect(screen.getByRole("button", { name: "Try again" })).toBe(button);
    expect(button).toHaveFocus();
    expect(server).toHaveBeenCalledTimes(1);
    vi.mocked(console.error).mockRestore();
  });
});
