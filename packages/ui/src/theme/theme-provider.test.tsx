import { afterEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { THEME_STORAGE_KEY, ThemeProvider, installFocusModality, themeScript, useTheme } from "./theme-provider.js";

function Probe() {
  const { theme, resolvedTheme, setTheme } = useTheme();
  return (
    <div>
      <output>{`${theme}/${resolvedTheme}`}</output>
      <button onClick={() => setTheme("dark")}>Dark</button>
      <button onClick={() => setTheme("system")}>System</button>
    </div>
  );
}

function mockSystem(dark: boolean) {
  const listeners = new Set<() => void>();
  const mq = {
    matches: dark,
    addEventListener: (_: string, l: () => void) => listeners.add(l),
    removeEventListener: (_: string, l: () => void) => listeners.delete(l),
  };
  vi.spyOn(window, "matchMedia").mockReturnValue(mq as unknown as MediaQueryList);
  return {
    change(next: boolean) {
      mq.matches = next;
      listeners.forEach((l) => l());
    },
  };
}

afterEach(() => {
  vi.restoreAllMocks();
  localStorage.clear();
  document.documentElement.removeAttribute("data-theme");
});

describe("ThemeProvider", () => {
  it("follows the system until a theme is chosen, then stores and applies it", async () => {
    const system = mockSystem(true);
    render(
      <ThemeProvider>
        <Probe />
      </ThemeProvider>,
    );
    expect(screen.getByRole("status")).toHaveTextContent("system/dark");
    act(() => system.change(false));
    expect(screen.getByRole("status")).toHaveTextContent("system/light");
    await userEvent.click(screen.getByRole("button", { name: "Dark" }));
    expect(localStorage.getItem(THEME_STORAGE_KEY)).toBe("dark");
    expect(document.documentElement).toHaveAttribute("data-theme", "dark");
    await userEvent.click(screen.getByRole("button", { name: "System" }));
    expect(localStorage.getItem(THEME_STORAGE_KEY)).toBeNull();
    expect(document.documentElement).not.toHaveAttribute("data-theme");
  });

  it("switches the theme without transitions, for the one frame it changes in", async () => {
    mockSystem(false);
    const frames: FrameRequestCallback[] = [];
    vi.spyOn(window, "requestAnimationFrame").mockImplementation((cb) => frames.push(cb));
    render(
      <ThemeProvider>
        <Probe />
      </ThemeProvider>,
    );
    act(() => frames.splice(0).forEach((cb) => cb(0)));
    await userEvent.click(screen.getByRole("button", { name: "Dark" }));
    const root = document.documentElement;
    expect(root).toHaveAttribute("data-theme", "dark");
    expect(root).toHaveAttribute("data-k-theming");
    act(() => frames.splice(0).forEach((cb) => cb(0)));
    expect(root).not.toHaveAttribute("data-k-theming");
  });

  it("holds transitions for the frame the system switches between light and dark in", () => {
    const system = mockSystem(false);
    const frames: FrameRequestCallback[] = [];
    vi.spyOn(window, "requestAnimationFrame").mockImplementation((cb) => frames.push(cb));
    render(
      <ThemeProvider>
        <Probe />
      </ThemeProvider>,
    );
    act(() => frames.splice(0).forEach((cb) => cb(0)));
    const root = document.documentElement;
    act(() => system.change(true));
    expect(screen.getByRole("status")).toHaveTextContent("system/dark");
    expect(root).toHaveAttribute("data-k-theming");
    act(() => frames.splice(0).forEach((cb) => cb(0)));
    expect(root).not.toHaveAttribute("data-k-theming");
  });

  it("keeps the theme the head script applied while it mounts", () => {
    mockSystem(false);
    localStorage.setItem(THEME_STORAGE_KEY, "dark");
    document.documentElement.setAttribute("data-theme", "dark");
    const seen: (string | null)[] = [];
    const observer = new MutationObserver((records) => records.forEach((r) => seen.push(r.oldValue)));
    observer.observe(document.documentElement, { attributes: true, attributeFilter: ["data-theme"], attributeOldValue: true });
    render(
      <ThemeProvider>
        <Probe />
      </ThemeProvider>,
    );
    observer.takeRecords().forEach((r) => seen.push(r.oldValue));
    observer.disconnect();
    expect(screen.getByRole("status")).toHaveTextContent("dark/dark");
    expect(document.documentElement).toHaveAttribute("data-theme", "dark");
    expect(seen.filter((v) => v !== "dark")).toEqual([]);
  });

  it("restyles nothing while it mounts on the theme the head script applied", () => {
    mockSystem(false);
    const frame = vi.spyOn(window, "requestAnimationFrame");
    const root = document.documentElement;
    for (const stored of ["dark", "light", null] as const) {
      if (stored) localStorage.setItem(THEME_STORAGE_KEY, stored);
      else localStorage.removeItem(THEME_STORAGE_KEY);
      if (stored) root.setAttribute("data-theme", stored);
      else root.removeAttribute("data-theme");
      const observer = new MutationObserver(() => undefined);
      observer.observe(root, { attributes: true, attributeFilter: ["data-theme", "data-k-theming"] });
      const { unmount } = render(
        <ThemeProvider>
          <Probe />
        </ThemeProvider>,
      );
      expect(observer.takeRecords()).toEqual([]);
      observer.disconnect();
      unmount();
    }
    expect(frame).not.toHaveBeenCalled();
  });

  it("holds transitions while it mounts when the page's theme differs from the stored one", () => {
    mockSystem(false);
    const frames: FrameRequestCallback[] = [];
    vi.spyOn(window, "requestAnimationFrame").mockImplementation((cb) => frames.push(cb));
    localStorage.setItem(THEME_STORAGE_KEY, "dark");
    render(
      <ThemeProvider>
        <Probe />
      </ThemeProvider>,
    );
    const root = document.documentElement;
    expect(root).toHaveAttribute("data-theme", "dark");
    expect(root).toHaveAttribute("data-k-theming");
    act(() => frames.splice(0).forEach((cb) => cb(0)));
    expect(root).not.toHaveAttribute("data-k-theming");
  });

  it("starts from a stored theme, or from defaultTheme when none is stored", () => {
    mockSystem(false);
    localStorage.setItem(THEME_STORAGE_KEY, "dark");
    const { unmount } = render(
      <ThemeProvider>
        <Probe />
      </ThemeProvider>,
    );
    expect(screen.getByRole("status")).toHaveTextContent("dark/dark");
    unmount();
    localStorage.clear();
    render(
      <ThemeProvider defaultTheme="light">
        <Probe />
      </ThemeProvider>,
    );
    expect(screen.getByRole("status")).toHaveTextContent("light/light");
  });

  it("applies the theme to a target element and survives storage that throws", async () => {
    mockSystem(false);
    vi.spyOn(Storage.prototype, "getItem").mockImplementation(() => {
      throw new Error("blocked");
    });
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("blocked");
    });
    const region = document.createElement("section");
    render(
      <ThemeProvider defaultTheme="dark" target={() => region}>
        <Probe />
      </ThemeProvider>,
    );
    expect(region).toHaveAttribute("data-theme", "dark");
    await userEvent.click(screen.getByRole("button", { name: "Dark" }));
    expect(screen.getByRole("status")).toHaveTextContent("dark/dark");
  });

  it("keeps every provider on the page on the same theme", async () => {
    mockSystem(false);
    const { unmount } = render(
      <>
        <ThemeProvider>
          <Probe />
        </ThemeProvider>
        <ThemeProvider>
          <Probe />
        </ThemeProvider>
      </>,
    );
    await userEvent.click(screen.getAllByRole("button", { name: "Dark" })[0]!);
    expect(screen.getAllByRole("status").map((s) => s.textContent)).toEqual(["dark/dark", "dark/dark"]);
    await userEvent.click(screen.getAllByRole("button", { name: "System" })[1]!);
    expect(screen.getAllByRole("status").map((s) => s.textContent)).toEqual(["system/light", "system/light"]);
    unmount();
  });

  it("works without a provider, in light", () => {
    render(<Probe />);
    expect(screen.getByRole("status")).toHaveTextContent("system/light");
    fireEvent.click(screen.getByRole("button", { name: "Dark" }));
    expect(screen.getByRole("status")).toHaveTextContent("system/light");
  });
});

describe("focus modality", () => {
  it("marks pointer use and clears it on a plain key press", () => {
    installFocusModality();
    installFocusModality();
    const root = document.documentElement;
    fireEvent.pointerDown(document.body);
    expect(root).toHaveAttribute("data-k-pointer");
    fireEvent.keyDown(document.body, { key: "c", metaKey: true });
    expect(root).toHaveAttribute("data-k-pointer");
    fireEvent.keyDown(document.body, { key: "Tab" });
    expect(root).not.toHaveAttribute("data-k-pointer");
  });

  describe.each([
    ["the function", installFocusModality],
    ["the inline script", () => new Function(themeScript)()],
  ])("in %s", (_, install) => {
    // Its own listener alone: the other copy's, on the document since an earlier test, would hide a fault in this one.
    const press = (key: string, held: KeyboardEventInit = {}) => {
      const listen = vi.spyOn(document, "addEventListener").mockImplementation(() => {});
      delete (window as unknown as { __kModality?: number }).__kModality;
      install();
      const [, onKey] = listen.mock.calls.find(([type]) => type === "keydown")!;
      listen.mockRestore();
      document.documentElement.setAttribute("data-k-pointer", "");
      (onKey as (e: KeyboardEvent) => void)(new KeyboardEvent("keydown", { key, ...held }));
      return document.documentElement.hasAttribute("data-k-pointer") ? "pointer" : "keyboard";
    };

    it.each([
      ["Tab", {}],
      ["Tab", { shiftKey: true }],
      ["Tab", { altKey: true }],
      ["Tab", { altKey: true, shiftKey: true }],
      ["ArrowDown", {}],
    ])("%s with %o moves by keyboard, so the focus ring shows", (key, held) => {
      expect(press(key, held)).toBe("keyboard");
    });

    it.each([
      ["a", { altKey: true }],
      ["Alt", { altKey: true }],
      ["Tab", { ctrlKey: true }],
      ["Tab", { metaKey: true }],
    ])("%s with %o is a shortcut and leaves the pointer in charge", (key, held) => {
      expect(press(key, held)).toBe("pointer");
    });
  });

  it("ships an inline script that applies a stored theme before the first paint", () => {
    localStorage.setItem(THEME_STORAGE_KEY, "light");
    new Function(themeScript)();
    expect(document.documentElement).toHaveAttribute("data-theme", "light");
  });

  it("listens to nothing but the pointer and the keyboard, so any framework can ship it", () => {
    const listen = vi.spyOn(document, "addEventListener");
    delete (window as unknown as { __kModality?: number }).__kModality;
    new Function(themeScript)();
    expect(listen.mock.calls.map(([type]) => type).sort()).toEqual(["keydown", "pointerdown"]);
    listen.mockRestore();
  });
});
