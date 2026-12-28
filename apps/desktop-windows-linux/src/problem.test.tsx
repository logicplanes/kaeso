import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { Connecting, ProblemScreen } from "./problem";
import { fakeShell, work } from "./test/shell";
import { translator } from "./text";
import type { Problem } from "./types";

const t = translator("en", "linux");

afterEach(() => {
  vi.useRealTimers();
});

describe("while an instance loads", () => {
  it("names the instance and its address, and can switch to another", async () => {
    const { shell } = fakeShell();
    render(<Connecting t={t} shell={shell} instance={work} />);
    expect(screen.getByText("Connecting to Work…")).toBeInTheDocument();
    expect(screen.getByText("kaeso.example.com")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Switch instance" }));
    expect(shell.showSelector).toHaveBeenCalledOnce();
  });
});

describe("when an instance can't be opened", () => {
  const cases: [Problem, string, string][] = [
    [
      { kind: "not-kaeso" },
      "Can’t open Work",
      "No Kaeso install answers at kaeso.example.com. Check the address in your browser, or switch to another instance.",
    ],
    [
      { kind: "host-not-found" },
      "Can’t find Work",
      "No server answers to kaeso.example.com. Check your internet connection, the address, or your network’s DNS.",
    ],
    [{ kind: "unreachable" }, "Can’t reach Work", "The install isn’t answering. It may be restarting, or it’s stopped."],
    [{ kind: "timed-out" }, "Work isn’t responding", "The install took too long to answer."],
    [{ kind: "gateway", status: 502 }, "Work is unavailable", "The server in front of Kaeso answered with error 502. The gateway may be restarting."],
    [{ kind: "certificate" }, "Can’t connect securely to Work", "The install’s certificate isn’t valid, or this computer doesn’t trust it."],
  ];

  it.each(cases)("says what is wrong and what to do: %o", (problem, title, hint) => {
    render(<ProblemScreen t={t} shell={fakeShell().shell} instance={work} problem={problem} />);
    expect(screen.getByText(title)).toBeInTheDocument();
    expect(screen.getByText(hint)).toBeInTheDocument();
  });

  it("tries again, opens the browser or switches instance on request", async () => {
    const { shell } = fakeShell();
    render(<ProblemScreen t={t} shell={shell} instance={work} problem={{ kind: "certificate" }} />);
    await userEvent.click(screen.getByRole("button", { name: "Try again" }));
    expect(shell.retryInstance).toHaveBeenCalledExactlyOnceWith("a", true);
    await userEvent.click(screen.getByRole("button", { name: "Open in browser" }));
    expect(shell.openInBrowser).toHaveBeenCalledExactlyOnceWith("a");
    await userEvent.click(screen.getByRole("button", { name: "Switch instance" }));
    expect(shell.showSelector).toHaveBeenCalledOnce();
  });

  it("tries again by itself five seconds after the last answer while the install may come back, and stops when the screen goes", async () => {
    vi.useFakeTimers();
    let answer = () => {};
    const { shell } = fakeShell({ retryInstance: () => new Promise((resolve) => (answer = resolve)) });
    const { unmount } = render(<ProblemScreen t={t} shell={shell} instance={work} problem={{ kind: "unreachable" }} />);
    expect(screen.getByText("Trying again automatically…")).toBeInTheDocument();
    await vi.advanceTimersByTimeAsync(4999);
    expect(shell.retryInstance).not.toHaveBeenCalled();
    await vi.advanceTimersByTimeAsync(1);
    expect(shell.retryInstance).toHaveBeenCalledExactlyOnceWith("a", true);
    await vi.advanceTimersByTimeAsync(20_000);
    expect(shell.retryInstance).toHaveBeenCalledTimes(1);
    answer();
    await vi.advanceTimersByTimeAsync(5000);
    expect(shell.retryInstance).toHaveBeenCalledTimes(2);
    unmount();
    answer();
    await vi.advanceTimersByTimeAsync(20_000);
    expect(shell.retryInstance).toHaveBeenCalledTimes(2);
  });

  it("never retries by itself what only a person can fix", () => {
    vi.useFakeTimers();
    const { shell } = fakeShell();
    render(<ProblemScreen t={t} shell={shell} instance={work} problem={{ kind: "not-kaeso" }} />);
    vi.advanceTimersByTime(60_000);
    expect(shell.retryInstance).not.toHaveBeenCalled();
  });
});
