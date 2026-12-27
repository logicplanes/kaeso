import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Toaster } from "@logicplanes/kaeso-ui";
import { describe, expect, it } from "vitest";
import { Logs } from "./logs";
import { fakeLog } from "./test/shell";
import { translator } from "./text";

function show() {
  const fake = fakeLog();
  render(
    <>
      <Logs t={translator("en", "linux")} locale="en" shell={fake.shell} />
      <Toaster />
    </>,
  );
  return fake;
}

const line = (service: string, text: string) => ({ service, line: text });

describe("the logs of an install", () => {
  it("waits for the first line, then counts what comes", async () => {
    const { shell, say, end } = show();
    expect(shell.follow).toHaveBeenCalledWith(null, 1);
    expect(screen.getByText("Waiting for the first line…")).toBeInTheDocument();
    act(() => say(line("gateway", "listening")));
    expect(screen.getByText("1 line")).toBeInTheDocument();
    act(() => say(line("postgres", "ready"), line("gateway", "ran the migrations")));
    expect(screen.getByText("3 lines")).toBeInTheDocument();
    expect(screen.getByRole("log")).toHaveTextContent("gatewaylisteningpostgresreadygatewayran the migrations");
    act(end);
    expect(await screen.findByText("3 lines, ended")).toBeInTheDocument();
  });

  it("shows the moment of each line, and which ones warn", async () => {
    const { shell, say } = show();
    act(() =>
      say(
        line("gateway", "2026-12-27T17:02:11.120000000Z WARN  a provider answered slowly"),
        line("gateway", "2026-12-27T17:02:12.5Z ERROR no provider answers"),
      ),
    );
    const time = new Date("2026-12-27T17:02:11Z").toLocaleTimeString("en-GB");
    expect(screen.getByText(time)).toBeInTheDocument();
    expect(screen.getByText("WARN")).toHaveClass("text-warning-text");
    expect(screen.getByText("ERROR")).toHaveClass("text-danger-text");
    await userEvent.click(screen.getByRole("button", { name: "Save…" }));
    expect(shell.save).toHaveBeenCalledWith(expect.stringContaining(`${time}\tgateway\tWARN  a provider answered slowly\n`));
  });

  it("reads JSON and leaves out what only a terminal understands, and saves the lines as they came", async () => {
    const { shell, say } = show();
    const json =
      '{"timestamp":"2026-12-27T17:02:11Z","level":"WARN","message":"a provider answered slowly","seconds":14,"provider":"example","target":"kaeso_server"}';
    const fields = '{"timestamp":"2026-12-27T17:02:11Z","level":"INFO","fields":{"message":"the updater listens","listen":"0.0.0.0:8081"}}';
    act(() =>
      say(
        line("gateway", json),
        line("updater", fields),
        line("caddy", "\u001b[Kcaddy-init-1 exited with code 0"),
        line("caddy", "{broken"),
        line("caddy", "{}"),
      ),
    );
    const log = screen.getByRole("log");
    expect(log).toHaveTextContent("WARN a provider answered slowly seconds=14 provider=example");
    expect(log).toHaveTextContent("the updater listens listen=0.0.0.0:8081");
    expect(log).toHaveTextContent("caddycaddy-init-1 exited with code 0caddy{brokencaddy{}");
    await userEvent.type(screen.getByRole("searchbox", { name: "Search logs" }), "kaeso_server");
    await userEvent.click(screen.getByRole("button", { name: "Save…" }));
    expect(shell.save).toHaveBeenCalledWith(`gateway\t${json}\n`);
  });

  it("says what to do when there are none", async () => {
    const { end } = show();
    act(end);
    expect(await screen.findByText("No logs. Start Kaeso to see some.")).toBeInTheDocument();
  });

  it("finds lines, and copies and saves what is shown", async () => {
    const { shell, say } = show();
    act(() => say(line("gateway", "a provider answered slowly"), line("caddy", "server running")));
    await userEvent.type(screen.getByRole("searchbox", { name: "Search logs" }), "PROVIDER");
    expect(screen.queryByText("server running")).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Save…" }));
    expect(shell.save).toHaveBeenCalledWith("gateway\ta provider answered slowly\n");
    await userEvent.type(screen.getByRole("searchbox", { name: "Search logs" }), " nowhere");
    expect(screen.getByText("No matching lines")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Copy logs" })).toBeDisabled();
  });

  it("says when the logs couldn't be saved", async () => {
    const { shell, say } = show();
    shell.save.mockRejectedValueOnce(undefined);
    act(() => say(line("gateway", "listening")));
    await userEvent.click(screen.getByRole("button", { name: "Save…" }));
    expect((await screen.findAllByText(/couldn’t be saved there/)).length).toBeGreaterThan(0);
  });

  it("follows one service alone", async () => {
    const { shell, say, late } = show();
    act(() => say(line("gateway", "listening")));
    await userEvent.click(screen.getByRole("combobox", { name: "Service" }));
    await userEvent.click(await screen.findByRole("option", { name: "postgres" }));
    await waitFor(() => expect(shell.follow).toHaveBeenLastCalledWith("postgres", 2));
    expect(screen.queryByText("listening")).not.toBeInTheDocument();
    act(() => late(line("gateway", "still on its way")));
    act(() => say(line("postgres", "ready")));
    expect(screen.getByRole("log")).toHaveTextContent(/^ready$/);
  });

  it("asks for more once it shows what came, and begins anew when somebody wants an ended log again", async () => {
    const { shell, say, end, showAgain } = show();
    expect(shell.read).not.toHaveBeenCalled();
    act(() => say(line("gateway", "listening")));
    expect(shell.read).toHaveBeenCalledTimes(1);
    act(showAgain);
    expect(shell.follow).toHaveBeenCalledTimes(1);
    act(end);
    expect(await screen.findByText(/ended/)).toBeInTheDocument();
    act(showAgain);
    expect(shell.follow).toHaveBeenLastCalledWith(null, 2);
    expect(screen.getByText("Waiting for the first line…")).toBeInTheDocument();
  });

  it("keeps the last 10,000 lines, and stays where somebody reads", async () => {
    const { say } = show();
    act(() => say(...Array.from({ length: 10_900 }, (_, n) => line("gateway", `early ${n}`))));
    expect(screen.getByText("10,900 lines")).toBeInTheDocument();
    act(() => say(...Array.from({ length: 10_500 }, (_, n) => line("gateway", `line ${n}`))));
    expect(screen.getByText("10,000 lines")).toBeInTheDocument();
    expect(screen.queryByText("line 499")).not.toBeInTheDocument();
    expect(screen.getByText("line 10499")).toBeInTheDocument();
    const log = screen.getByRole("log");
    Object.defineProperties(log, { scrollHeight: { value: 9000 }, clientHeight: { value: 500 } });
    log.scrollTop = 100;
    act(() => void log.dispatchEvent(new Event("scroll", { bubbles: true })));
    await userEvent.click(await screen.findByRole("button", { name: "Show latest" }));
    expect(log.scrollTop).toBe(9000);
  });
});
