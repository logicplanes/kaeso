import { describe, expect, it, onTestFinished, vi } from "vitest";
import { act, screen, waitFor, within } from "@testing-library/react";
import { signedIn, whoAmI, user as account } from "~/test/fixtures";
import { instanceSettings, system } from "~/test/fixtures/instance-account";
import type { SettingProblem } from "~/api/generated/types";
import { apiError, on, requests } from "~/test/network";
import { renderApp } from "~/test/render";
import { hoverReason, notifications } from "~/test/fixtures/org";

const PATH = "/settings/instance/system";

describe("instance system page", () => {
  it("shows the gateway, its services, the log buffer and storage", async () => {
    signedIn();
    on("GET", "instance/system", system());
    await renderApp(PATH);
    expect(await screen.findByRole("heading", { name: "System", level: 1 })).toBeInTheDocument();
    expect(await screen.findByText("Ready")).toBeInTheDocument();
    expect(screen.getByText("40.4.2")).toBeInTheDocument();
    expect(screen.getAllByText("Up")).toHaveLength(3);
    expect(screen.getByText("12")).toBeInTheDocument();
    expect(screen.getByText("Every request since the start was logged.")).toBeInTheDocument();
    expect(screen.getByText("2.0 MB")).toBeInTheDocument();
    expect(screen.getByText("10.0 MB")).toBeInTheDocument();
    expect(screen.getByText("48,210")).toBeInTheDocument();
    expect(screen.queryByText("Usage by day")).not.toBeInTheDocument();
  });

  it("says how far usage is counted by day of a new time zone", async () => {
    signedIn();
    on("GET", "instance/system", system({ usage_days: { time_zone: "America/New_York", days: 12, of: 96 } }));
    await renderApp(PATH);
    expect(await screen.findByText("12 of 96 days")).toBeInTheDocument();
    expect(screen.getByText(/^Counting in America\/New York;/)).toBeInTheDocument();
  });

  it("says when a service is down and requests were dropped", async () => {
    signedIn();
    on(
      "GET",
      "instance/system",
      system({
        status: "degraded",
        clickhouse: "unreachable",
        log_buffer: { rows: 900, dropped: 37 },
        storage: { postgres_bytes: 1024, clickhouse_bytes_on_disk: null, request_log_rows: null },
      }),
    );
    await renderApp(PATH);
    expect(await screen.findByText("Degraded")).toBeInTheDocument();
    expect(screen.getByText("Down")).toBeInTheDocument();
    expect(screen.getAllByText("Up")).toHaveLength(2);
    expect(screen.getByText("37")).toBeInTheDocument();
    expect(screen.getByText("The buffer was full: these requests have no log entry.")).toBeInTheDocument();
    expect(screen.getAllByText("Unknown")).toHaveLength(2);
  });

  it("lists the settings that are likely a mistake, each with what to do", async () => {
    signedIn();
    const check = (problem: SettingProblem, setting: string, found: string | null = null, limit: number | null = null) => ({ problem, setting, found, limit });
    on(
      "GET",
      "instance/system",
      system({
        settings_to_check: [
          check("proxy_not_trusted", "KAESO_TRUSTED_PROXIES", "172.18.0.5"),
          check("every_proxy_trusted", "KAESO_TRUSTED_PROXIES", "0.0.0.0/0"),
          check("every_network_allowed", "KAESO_WEBHOOKS_ALLOWED_NETWORKS", "::/0"),
          check("valkey_evicts_keys", "KAESO_VALKEY_URL", "allkeys-lru"),
          check("too_few_postgres_connections", "KAESO_POSTGRES_POOL_SIZE", "1240", 100),
          check("sender_is_localhost", "KAESO_SMTP_FROM", "Kaeso <kaeso@localhost>"),
          check("smtp_password_without_tls", "KAESO_SMTP_TLS", "smtp.example.com"),
          check("sign_in_links_not_sent", "KAESO_MAIL_TRANSPORT"),
        ],
      }),
    );
    await renderApp(PATH);
    const heading = await screen.findByRole("heading", { name: "What to check", level: 2 });
    const section = within(heading.closest("section") ?? document.body);
    expect(section.getAllByText("Warning")).toHaveLength(8);
    for (const [setting, words] of [
      ["KAESO_TRUSTED_PROXIES", "Requests come from 172.18.0.5, which passes them on for others and isn't listed here"],
      ["KAESO_TRUSTED_PROXIES", "0.0.0.0/0 covers every address, so a caller can choose the address Kaeso sees"],
      ["KAESO_WEBHOOKS_ALLOWED_NETWORKS", "::/0 covers every address, your private networks included."],
      ["KAESO_VALKEY_URL", "With its policy allkeys-lru, a full Valkey drops keys"],
      ["KAESO_POSTGRES_POOL_SIZE", "The gateways may open 1,240 connections, but PostgreSQL takes 100."],
      ["KAESO_SMTP_FROM", "Emails are sent from Kaeso <kaeso@localhost>, which most mail servers refuse."],
      ["KAESO_SMTP_TLS", "The SMTP password goes to smtp.example.com without encryption."],
      ["KAESO_MAIL_TRANSPORT", "Passwords are off and this install sends no sign-in links"],
    ] as const) {
      const said = section.getByText((text) => text.startsWith(words));
      expect(said.parentElement).toHaveTextContent(setting);
    }
  });

  it("names what is wrong with the server and the stores, and what to do", async () => {
    signedIn();
    const wrong = (problem: SettingProblem, setting: string, found: string | null = null) => ({ problem, setting, found, limit: null });
    on(
      "GET",
      "instance/system",
      system({
        settings_to_check: [
          wrong("postgres_disk_full", "KAESO_POSTGRES_URL"),
          wrong("valkey_full", "KAESO_VALKEY_URL", "98"),
          wrong("clickhouse_disk_full", "KAESO_CLICKHOUSE_URL"),
          wrong("clickhouse_password_refused", "KAESO_CLICKHOUSE_URL"),
          wrong("clock_wrong", "clock", "600"),
        ],
      }),
    );
    await renderApp(PATH);
    const heading = await screen.findByRole("heading", { name: "What to check", level: 2 });
    const section = within(heading.closest("section") ?? document.body);
    expect(section.getAllByText("Problem")).toHaveLength(5);
    for (const [title, words] of [
      ["PostgreSQL", "Its disk was full within the last 10 minutes."],
      ["Valkey", "98% of its memory is in use."],
      ["ClickHouse", "Its disk is full, so request logs wait in the gateway's memory"],
      ["KAESO_CLICKHOUSE_URL", "ClickHouse refuses this user or password"],
      ["Server clock", "The clock of the gateway's server is 10 min fast."],
    ] as const) {
      const said = section.getByText((text) => text.startsWith(words));
      expect(said.parentElement).toHaveTextContent(title);
    }
  });

  it("says when the server's clock is slow", async () => {
    signedIn();
    on("GET", "instance/system", system({ settings_to_check: [{ problem: "clock_wrong", setting: "clock", found: "-150", limit: null }] }));
    await renderApp(PATH);
    expect(await screen.findByText(/^The clock of the gateway's server is 2 min 30 s slow\./)).toBeInTheDocument();
  });

  it("says nothing about settings when there is nothing to check", async () => {
    signedIn();
    const { settings_to_check: _, ...before } = system();
    on("GET", "instance/system", before);
    await renderApp(PATH);
    expect(await screen.findByText("Ready")).toBeInTheDocument();
    expect(screen.queryByText("What to check")).not.toBeInTheDocument();
  });

  it("shows the model data from KPMR and how it stays current", async () => {
    signedIn();
    on("GET", "instance/system", system());
    await renderApp(PATH);
    expect(await screen.findByRole("heading", { name: "Model data", level: 2 })).toBeInTheDocument();
    expect(screen.getByText("Model names, limits and prices from KPMR, Kaeso's model registry.")).toBeInTheDocument();
    expect(screen.getByText("1,060 models")).toBeInTheDocument();
    expect(screen.getByText(/^Fetched /)).toBeInTheDocument();
    expect(screen.getByText("https://kpmr.kaeso.app/v1/catalogue")).toBeInTheDocument();
    expect(screen.getByText("KPMR")).toBeInTheDocument();
    expect(screen.getByText("On")).toBeInTheDocument();
    expect(screen.getByText("Succeeded")).toBeInTheDocument();
  });

  it("says when the built-in snapshot is in use, sync is off or the last sync failed", async () => {
    signedIn();
    const base = system().model_data;
    on("GET", "instance/system", system({ model_data: { ...base, built_in: true, sync_enabled: false, last_error: "the catalogue is not signed" } }));
    const { user } = await renderApp(PATH);
    expect(await screen.findByText(/^Snapshot, /)).toBeInTheDocument();
    expect(screen.getByText("Off")).toBeInTheDocument();
    await user.hover(screen.getByText("Failed"));
    expect(await screen.findByRole("tooltip")).toHaveTextContent("the catalogue is not signed");
  });

  it("fetches the model data now and refreshes the card", async () => {
    signedIn();
    on("GET", "instance/system", system());
    let answer: unknown = { status: "applied", price_changes: 3, delisted: 0, relisted: 0 };
    on("POST", "instance/kpmr/sync", () => answer);
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("button", { name: "Sync now" }));
    expect(await notifications().findByText("New model data applied: 3 price changes")).toBeInTheDocument();
    expect(requests("POST", "instance/kpmr/sync")).toHaveLength(1);
    await waitFor(() => expect(requests("GET", "instance/system").length).toBeGreaterThan(1));
    answer = { status: "unchanged", price_changes: 0, delisted: 0, relisted: 0 };
    await user.click(screen.getByRole("button", { name: "Sync now" }));
    expect(await notifications().findByText("The model data is current")).toBeInTheDocument();
  });

  it("refreshes the card when fetching the model data failed, and offers no sync while it is off", async () => {
    signedIn();
    on("GET", "instance/system", system());
    on("POST", "instance/kpmr/sync", apiError(503, "unavailable", "Kaeso could not fetch the model data; the System page says why."));
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("button", { name: "Sync now" }));
    expect(await notifications().findByText("Kaeso could not fetch the model data; the System page says why.")).toBeInTheDocument();
    await waitFor(() => expect(requests("GET", "instance/system").length).toBeGreaterThan(1));
  });

  it("explains why it can't sync while sync is off", async () => {
    signedIn();
    const base = system().model_data;
    on("GET", "instance/system", system({ model_data: { ...base, sync_enabled: false } }));
    const { user } = await renderApp(PATH);
    await hoverReason(user, await screen.findByRole("button", { name: "Sync now" }), "Sync is off; set KAESO_KPMR_SYNC=true to fetch model data");
  });

  it("says when the gateway hasn't asked KPMR yet", async () => {
    signedIn();
    const base = system().model_data;
    on("GET", "instance/system", system({ model_data: { ...base, last_attempt_at: null } }));
    await renderApp(PATH);
    expect(await screen.findByText("None yet")).toBeInTheDocument();
  });

  it("says when the gateway isn't ready", async () => {
    signedIn();
    on("GET", "instance/system", system({ status: "not_ready" }));
    await renderApp(PATH);
    expect(await screen.findByText("Not ready")).toBeInTheDocument();
  });

  it("shows an unknown status by its name", async () => {
    signedIn();
    on("GET", "instance/system", system({ status: "starting" as never }));
    await renderApp(PATH);
    expect(await screen.findByText("starting")).toBeInTheDocument();
  });

  it("refreshes by itself every 10 seconds, without a button", async () => {
    signedIn();
    on("GET", "instance/system", system());
    await renderApp(PATH);
    await screen.findByText("Ready");
    expect(screen.getByText("Refreshed every 10 seconds.")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Check now" })).not.toBeInTheDocument();
  });

  it("says when the system status couldn't load", async () => {
    signedIn();
    on("GET", "instance/system", apiError(429, "rate_limited", "Too many requests; try again in a minute."));
    await renderApp(PATH);
    expect(await screen.findByText("The system status couldn't load")).toBeInTheDocument();
  });

  it("keeps saying it couldn't load while the next refresh tries again", async () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval", "setTimeout", "clearTimeout"], shouldAdvanceTime: true });
    onTestFinished(() => void vi.useRealTimers());
    signedIn();
    let calls = 0;
    on("GET", "instance/system", () => (++calls === 1 ? apiError(429, "rate_limited", "Too many requests; try again in a minute.") : new Promise(() => {})));
    await renderApp(PATH);
    expect(await screen.findByText("The system status couldn't load")).toBeInTheDocument();
    await act(() => vi.advanceTimersByTimeAsync(10_000));
    await waitFor(() => expect(calls).toBeGreaterThan(1));
    expect(screen.getByText("The system status couldn't load")).toBeInTheDocument();
  });
});

describe("the instance area", () => {
  it("is only for instance admins", async () => {
    signedIn({ session: whoAmI({ user: account({ is_instance_admin: false }) }) });
    await renderApp(PATH);
    expect(await screen.findByText("For instance admins")).toBeInTheDocument();
    expect(screen.getByText("These pages manage the whole install; an instance admin can make you one.")).toBeInTheDocument();
    expect(requests("GET", "instance/system")).toHaveLength(0);
  });

  it("opens on the general page", async () => {
    signedIn();
    on("GET", "instance/settings", instanceSettings());
    await renderApp("/settings/instance");
    expect(await screen.findByRole("heading", { name: "General", level: 1 })).toBeInTheDocument();
    expect(window.location.pathname).toBe("/settings/instance/general");
  });

  it("shows ClickHouse as off and leaves out the request log when the install keeps none", async () => {
    signedIn();
    on("GET", "instance/system", system({ clickhouse: "off", storage: { postgres_bytes: 2_097_152, clickhouse_bytes_on_disk: null, request_log_rows: null } }));
    await renderApp(PATH);
    expect(await screen.findByText("Off")).toBeInTheDocument();
    expect(screen.getByText("Not set up, so request logs are off.")).toBeInTheDocument();
    expect(screen.getAllByText("Up")).toHaveLength(2);
    expect(screen.queryByText("Down")).not.toBeInTheDocument();
    expect(screen.queryByRole("heading", { name: "Request log buffer" })).not.toBeInTheDocument();
    expect(screen.queryByText("Request log entries")).not.toBeInTheDocument();
    expect(screen.queryByText("Unknown")).not.toBeInTheDocument();
  });
});
