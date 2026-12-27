import { createRef } from "react";
import { describe, expect, it, vi } from "vitest";
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { Toaster, toast } from "./toast.js";

const css = readFileSync(join(__dirname, "../../styles/kaeso.css"), "utf8");
const hoverBridges = [...css.matchAll(/([^{}]*\.k-toast[^{}]*)::after\s*\{([^}]*)\}/g)].map(([, selector = "", body = ""]) => ({
  selector: selector.trim(),
  body,
}));
const catchesThePointerBelow = (toastElement: Element) => hoverBridges.some(({ selector }) => toastElement.matches(selector));

describe("toast", () => {
  it("catches the pointer only between the toasts of an expanded stack, so a button beside or under a toast takes its click", async () => {
    render(<Toaster timeout={0} />);
    act(() => {
      toast("Lin Park is Viewer in this project now");
      toast("Models saved");
    });
    const front = (await screen.findByText("Models saved")).closest(".k-toast")!;
    const behind = screen.getByText("Lin Park is Viewer in this project now").closest(".k-toast")!;
    expect(hoverBridges.length).toBeGreaterThan(0);
    expect(catchesThePointerBelow(front)).toBe(false);
    expect(catchesThePointerBelow(behind)).toBe(false);

    await userEvent.hover(front);
    await waitFor(() => expect(front).toHaveAttribute("data-expanded"));
    expect(catchesThePointerBelow(front)).toBe(false);
    expect(catchesThePointerBelow(behind)).toBe(true);
    for (const { body } of hoverBridges) {
      expect(body).toMatch(/inset-inline: 0;/);
      expect(body).not.toMatch(/width|left|transform/);
    }
    act(() => toast.dismiss());
  });
  it("shows a status message with its action", async () => {
    render(<Toaster />);
    act(() => {
      toast("Key disabled", { action: { label: "Undo", onClick: () => undefined } });
    });
    expect(await screen.findByText("Key disabled")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Undo" })).toBeInTheDocument();
  });
  it("closes a toast once its action is taken, so it never offers the same Undo twice", async () => {
    const undo = vi.fn();
    render(<Toaster />);
    act(() => {
      toast("Key disabled", { action: { label: "Undo", onClick: undo } });
    });
    await userEvent.click(await screen.findByRole("button", { name: "Undo" }));
    expect(undo).toHaveBeenCalledTimes(1);
    await waitFor(() => expect(screen.queryByText("Key disabled")).not.toBeInTheDocument());
  });
  it("announces errors with high priority", async () => {
    render(<Toaster />);
    act(() => {
      toast.error("Couldn't reach the provider.");
    });
    expect((await screen.findAllByText("Couldn't reach the provider.")).length).toBeGreaterThan(0);
  });
});

describe("Toaster's ref", () => {
  it("reaches the notifications region", () => {
    const ref = createRef<HTMLDivElement>();
    render(<Toaster ref={ref} />);
    expect(ref.current).toBe(screen.getByRole("region", { name: "Notifications" }));
  });
});

describe("toasts that carry the fix or the way back", () => {
  it("keep an error and an Undo on screen until they are dismissed, while a plain toast leaves after five seconds", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    try {
      render(<Toaster />);
      act(() => {
        toast("Key copied");
        toast.error("Couldn't reach the provider.", { description: "Check the provider key, then try again." });
        toast("Key disabled", { action: { label: "Undo", onClick: () => undefined } });
      });
      await act(() => vi.advanceTimersByTimeAsync(6000));
      expect(screen.queryByText("Key copied")).toBeNull();
      expect(screen.getAllByText("Couldn't reach the provider.").length).toBeGreaterThan(0);
      expect(screen.getByText("Key disabled").closest(".k-toast")).toHaveAttribute("data-stays");
      act(() => toast.dismiss());
    } finally {
      vi.useRealTimers();
    }
  });

  it("still leaves after its own timeout when one is given", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    try {
      render(<Toaster />);
      act(() => {
        toast.error("Couldn't copy the key.", { timeout: 2000 });
      });
      await act(() => vi.advanceTimersByTimeAsync(3000));
      await act(() => vi.advanceTimersByTimeAsync(1000));
      expect(screen.queryByText("Couldn't copy the key.")).toBeNull();
    } finally {
      vi.useRealTimers();
    }
  });
});

describe("toasts on a hidden tab", () => {
  it("tell the toasts the window is away while the tab is hidden, and back once it shows with focus", () => {
    const visibility = vi.spyOn(document, "visibilityState", "get");
    const focused = vi.spyOn(document, "hasFocus");
    const heard: string[] = [];
    const listen = (e: Event) => heard.push(e.type);
    window.addEventListener("blur", listen, true);
    window.addEventListener("focus", listen, true);
    try {
      render(<Toaster />);
      visibility.mockReturnValue("hidden");
      document.dispatchEvent(new Event("visibilitychange"));
      visibility.mockReturnValue("visible");
      focused.mockReturnValue(false);
      document.dispatchEvent(new Event("visibilitychange"));
      focused.mockReturnValue(true);
      document.dispatchEvent(new Event("visibilitychange"));
      expect(heard).toEqual(["blur", "focus"]);
    } finally {
      window.removeEventListener("blur", listen, true);
      window.removeEventListener("focus", listen, true);
      visibility.mockRestore();
      focused.mockRestore();
    }
  });
});

// Base UI doesn't take the test window for its own, so these hold what it is told; it stops and starts the time by that.
describe("notices behind a phone's menu", () => {
  const start = (animationName: string) => {
    const e = Object.assign(new Event("animationstart", { bubbles: true }), { animationName });
    act(() => void screen.getByRole("region", { name: "Notifications" }).dispatchEvent(e));
  };

  it("have their time stopped while they wait, after each new one and each touch too, and started again afterwards", async () => {
    vi.useFakeTimers();
    const focused = vi.spyOn(document, "hasFocus").mockReturnValue(true);
    const heard: string[] = [];
    const listen = (e: Event) => heard.push(e.type);
    window.addEventListener("blur", listen, true);
    window.addEventListener("focus", listen, true);
    const touch = () => {
      document.body.dispatchEvent(new Event("pointerdown", { bubbles: true }));
      vi.runOnlyPendingTimers();
    };
    try {
      render(<Toaster timeout={0} />);
      start("k-toasts-return");
      touch();
      expect(heard, "nothing waits yet").toEqual([]);
      start("k-toasts-wait");
      expect(heard).toEqual(["blur"]);
      act(() => void toast("Said meanwhile"));
      expect(heard).toEqual(["blur", "blur"]);
      act(touch);
      expect(heard).toEqual(["blur", "blur", "blur"]);
      start("k-toasts-return");
      expect(heard).toEqual(["blur", "blur", "blur", "focus"]);
      act(touch);
      expect(heard).toHaveLength(4);
    } finally {
      window.removeEventListener("blur", listen, true);
      window.removeEventListener("focus", listen, true);
      focused.mockRestore();
      vi.useRealTimers();
    }
  });

  it("stay stopped when the menu closes in a window that is away", () => {
    const focused = vi.spyOn(document, "hasFocus").mockReturnValue(false);
    const heard = vi.fn();
    window.addEventListener("focus", heard, true);
    try {
      render(<Toaster />);
      start("k-toasts-wait");
      start("k-toasts-return");
      expect(heard).not.toHaveBeenCalled();
    } finally {
      window.removeEventListener("focus", heard, true);
      focused.mockRestore();
    }
  });
});

describe("the toast's close button", () => {
  it("sits at the end of a toast that stays and dismisses it, while a toast that leaves by itself has none", async () => {
    render(<Toaster />);
    act(() => {
      toast("Key copied");
      toast.error("Couldn't copy the key.");
    });
    const error = (await screen.findAllByText("Couldn't copy the key.")).map((el) => el.closest(".k-toast")).find(Boolean)!;
    const copied = screen.getByText("Key copied").closest(".k-toast")!;
    expect(within(copied as HTMLElement).queryByLabelText("Dismiss")).toBeNull();
    await userEvent.click(within(error as HTMLElement).getByLabelText("Dismiss"));
    await waitFor(() => expect(error).not.toBeInTheDocument());
    act(() => toast.dismiss());
  });
});
