import { act, render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { App } from "./app";
import { fakeShell, lab, snapshotOf, without, work } from "./test/shell";

describe("the app's own page", () => {
  it("shows the selector, then follows what the app reports", async () => {
    const { shell, change } = fakeShell();
    render(<App shell={shell} local={without} first={snapshotOf()} />);
    expect(screen.getByText("Welcome to Kaeso")).toBeInTheDocument();

    shell.snapshot.mockResolvedValueOnce(snapshotOf({ instances: [work], front: { kind: "connecting", instance: "a" } }));
    act(change);
    expect(await screen.findByText("Connecting to Work…")).toBeInTheDocument();

    shell.snapshot.mockResolvedValueOnce(snapshotOf({ instances: [work], front: { kind: "problem", instance: "a", problem: { kind: "timed-out" } } }));
    act(change);
    expect(await screen.findByText("Work isn’t responding")).toBeInTheDocument();

    shell.snapshot.mockResolvedValueOnce(snapshotOf({ instances: [work, lab], current: "a" }));
    act(change);
    expect(await screen.findByText("lab.example.com:8443")).toBeInTheDocument();
    expect(screen.getByText("Current")).toBeInTheDocument();
  });

  it("falls back to the selector when the instance in front was removed", () => {
    const { shell } = fakeShell();
    render(
      <App
        shell={shell}
        local={without}
        first={snapshotOf({ instances: [work], front: { kind: "problem", instance: "gone", problem: { kind: "unreachable" } } })}
      />,
    );
    expect(screen.getByText("Instances")).toBeInTheDocument();
  });

  it("stops listening when it closes", () => {
    const { shell, listeners } = fakeShell();
    const { unmount } = render(<App shell={shell} local={without} first={snapshotOf()} />);
    expect(listeners.size).toBe(1);
    unmount();
    expect(listeners.size).toBe(0);
  });

  it.each([
    ["de", "Willkommen bei Kaeso"],
    ["zh-CN", "欢迎使用 Kaeso"],
  ])("speaks the system's language: %s", (locale, title) => {
    render(<App shell={fakeShell().shell} local={without} first={snapshotOf({ locale })} />);
    expect(screen.getByText(title)).toBeInTheDocument();
  });
});
