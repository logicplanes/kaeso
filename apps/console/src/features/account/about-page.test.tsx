import { afterEach, describe, expect, it, vi } from "vitest";
import { screen, waitFor, within } from "@testing-library/react";
import license from "../../../../../LICENSE?raw";
import { version as consoleVersion } from "../../../package.json";
import { signedIn, user as person, whoAmI } from "~/test/fixtures";
import { available, release, updateJob, updates, updateSettings } from "~/test/fixtures/instance-account";
import { apiError, on, requests } from "~/test/network";
import { renderApp, renderUi } from "~/test/render";
import { queryClient } from "~/query";
import { sessionQuery } from "~/auth/session";
import { updatesQuery } from "~/api/queries/instance";
import { whatsNewQuery } from "~/api/queries/whats-new";
import type { WhatsNewView } from "~/api/generated/types";
import { AboutPage } from "./about-page";

const PATH = "/settings/about";
const CHROME_ON_MAC = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/142.0.0.0 Safari/537.36";

function member() {
  signedIn({ session: whoAmI({ user: person({ is_instance_admin: false }) }) });
}

function running(overrides: Partial<WhatsNewView["running"]> = {}): WhatsNewView {
  const version = overrides.version ?? "40.5.0-rc.1";
  return {
    current: version,
    seen: version,
    releases: [],
    running: { version, published_at: "2026-11-28T12:00:00Z", prerelease: true, notes: "", url: "", art: null, ...overrides },
  };
}

afterEach(() => void vi.restoreAllMocks());

const TAGLINE = "The open-source AI gateway you run yourself";
const identity = () => screen.getByText(TAGLINE).parentElement as HTMLElement;
const details = () => screen.getByRole("region", { name: "Details for a bug report" });
const facts = () => details().querySelector("dl") as HTMLElement;

function inBrowser(agent: string) {
  vi.spyOn(navigator, "userAgent", "get").mockReturnValue(agent);
}

describe("the About page", () => {
  it("shows every signed-in person Kaeso's name, version and release, without anything only instance admins see", async () => {
    member();
    await renderApp(PATH);
    expect(screen.getByRole("heading", { name: "About", level: 1 })).toHaveClass("sr-only");
    expect(within(identity()).getByRole("img", { name: "Kaeso" })).toBeInTheDocument();
    expect(identity()).toHaveTextContent(`${TAGLINE}Version40.4.2Published 1 Oct 2026What's new in Kaeso`);
    expect(within(identity()).queryByText("Pre-release")).not.toBeInTheDocument();
    expect(screen.queryByRole("region", { name: "Updates" })).not.toBeInTheDocument();
    expect(screen.queryByText("Installed with")).not.toBeInTheDocument();
    expect(requests("GET", "instance/updates")).toHaveLength(0);
  });

  it("sets a release without a publish date or badge as the version alone", async () => {
    member();
    on("GET", "me/whats-new", running({ version: "40.4.2", prerelease: false, published_at: null }));
    await renderApp(PATH);
    expect(identity()).toHaveTextContent(`${TAGLINE}Version40.4.2What's new in Kaeso`);
  });

  it("lists the details a bug report asks for and copies them in one go, saying so to screen readers", async () => {
    member();
    on("GET", "me/whats-new", running());
    inBrowser(CHROME_ON_MAC);
    const { user } = await renderApp(PATH);
    expect(facts()).toHaveTextContent(`Version40.5.0-rc.1Console${consoleVersion}BrowserChrome 142 on macOS`);
    expect(within(identity()).getByText("Pre-release")).toBeInTheDocument();
    const writeText = vi.spyOn(navigator.clipboard, "writeText");
    await user.click(screen.getByRole("button", { name: "Copy details" }));
    await waitFor(() => expect(writeText).toHaveBeenCalledWith(`Version: 40.5.0-rc.1\nConsole: ${consoleVersion}\nBrowser: Chrome 142 on macOS`));
    expect(screen.getByRole("status")).toHaveTextContent("Details copied");
    expect(screen.getByRole("button", { name: "Copied" })).toBeInTheDocument();
    expect(screen.getByRole("link", { name: /Report a problem/ })).toHaveAttribute("href", "https://github.com/logicplanes/kaeso/issues/new/choose");
  });

  it("copies the details with the colons of the reader's language", async () => {
    signedIn({ session: whoAmI({ user: person({ is_instance_admin: false }), locale: "zh-CN" }) });
    on("GET", "me/whats-new", running());
    inBrowser(CHROME_ON_MAC);
    const { user } = await renderApp(PATH, { locale: "zh-CN" });
    const writeText = vi.spyOn(navigator.clipboard, "writeText");
    await user.click(await screen.findByRole("button", { name: "复制信息" }));
    await waitFor(() => expect(writeText).toHaveBeenCalledWith(`版本：40.5.0-rc.1\n控制台：${consoleVersion}\n浏览器：macOS 上的 Chrome 142`));
  });

  it("leaves the browser out when the user agent names none", async () => {
    member();
    inBrowser("Mozilla/5.0 (X11; Linux x86_64) Gecko");
    await renderApp(PATH);
    expect(facts()).toHaveTextContent(`Version40.4.2Console${consoleVersion}BrowserLinux`);
    inBrowser("curl/8.0");
    await renderApp(PATH);
    expect(screen.getAllByRole("region", { name: "Details for a bug report" }).at(-1)?.querySelector("dl")).toHaveTextContent(
      `Version40.4.2Console${consoleVersion}`,
    );
  });

  it("asks for the running version again on opening, so details after an update without a reload are current", async () => {
    member();
    await queryClient.fetchQuery(whatsNewQuery);
    on("GET", "me/whats-new", running({ version: "40.5.0", prerelease: false }));
    await renderApp(PATH);
    await waitFor(() => expect(facts()).toHaveTextContent("Version40.5.0"));
    expect(requests("GET", "me/whats-new").length).toBeGreaterThanOrEqual(2);
  });

  it("opens what's new in the release this install runs", async () => {
    member();
    const { user } = await renderApp(PATH);
    await user.click(screen.getByRole("button", { name: "What's new in Kaeso" }));
    const dialog = await screen.findByRole("dialog", { name: "What's new in Kaeso" });
    expect(within(dialog).getByRole("img", { name: "Kaeso 40.4.2" })).toBeInTheDocument();
  });

  it("ends in a colophon: the site, docs, changelog and source in the console's language, then the license's own copyright line and this build's license, notices and security policy", async () => {
    member();
    on("GET", "auth/session", whoAmI({ user: person({ is_instance_admin: false }), locale: "de" }));
    await renderApp(PATH, { locale: "de" });
    expect(await screen.findByRole("heading", { name: "Info", level: 1 })).toBeInTheDocument();
    expect(screen.getByText("Das Open-Source-AI-Gateway, das Sie selbst betreiben")).toBeInTheDocument();
    const more = screen.getByRole("navigation", { name: "Mehr über Kaeso" });
    expect(within(more).getByRole("link", { name: /^Website/ })).toHaveAttribute("href", "https://kaeso.app/de");
    expect(within(more).getByRole("link", { name: /^Dokumentation/ })).toHaveAttribute("href", "https://docs.kaeso.app/de/");
    expect(within(more).getByRole("link", { name: /^Änderungsprotokoll/ })).toHaveAttribute("href", "https://kaeso.app/de/changelog");
    expect(within(more).getByRole("link", { name: /^Quellcode/ })).toHaveAttribute("href", "https://github.com/logicplanes/kaeso");
    const holder = /Copyright \(c\) (.+)/.exec(license)?.[1];
    expect(screen.getByText(`© ${holder}`)).toBeInTheDocument();
    expect(screen.getByText("Kaeso ist Open-Source-Software unter der MIT-Lizenz.")).toBeInTheDocument();
    const legal = screen.getByRole("navigation", { name: "Lizenz und Hinweise" });
    expect(within(legal).getByRole("link", { name: /MIT-Lizenz/ })).toHaveAttribute(
      "href",
      `https://github.com/logicplanes/kaeso/blob/v${consoleVersion}/LICENSE`,
    );
    expect(within(legal).getByRole("link", { name: /Hinweise/ })).toHaveAttribute(
      "href",
      `https://github.com/logicplanes/kaeso/blob/v${consoleVersion}/NOTICE.md`,
    );
    expect(within(legal).getByRole("link", { name: /Sicherheitsrichtlinie/ })).toHaveAttribute("href", "https://github.com/logicplanes/kaeso/security/policy");
  });

  it("writes the English links without a language in their path", async () => {
    member();
    await renderApp(PATH);
    expect(screen.getByRole("link", { name: /^Website/ })).toHaveAttribute("href", "https://kaeso.app");
    expect(screen.getByRole("link", { name: /^Changelog/ })).toHaveAttribute("href", "https://kaeso.app/changelog");
    expect(screen.getByText("Set in Inter and Geist Mono, with icons drawn for Kaeso.")).toBeInTheDocument();
  });

  it("says why the version is missing and loads it again on request", async () => {
    member();
    let fail = true;
    on("GET", "me/whats-new", () => (fail ? apiError(503, "unavailable", "The gateway is starting.") : running({ version: "40.4.2", prerelease: false })));
    const { user } = await renderApp(PATH);
    expect(await screen.findByText("The running version couldn't load")).toBeInTheDocument();
    expect(screen.getByText("The gateway is starting.")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "What's new in Kaeso" })).not.toBeInTheDocument();
    fail = false;
    await user.click(screen.getByRole("button", { name: "Try again" }));
    expect(await screen.findByText(TAGLINE)).toBeInTheDocument();
    expect(identity()).toHaveTextContent("Version40.4.2");
  });
});

describe("the About page for instance admins", () => {
  const status = () => screen.getByRole("region", { name: "Updates" }).querySelector("dl") as HTMLElement;

  it("adds how Kaeso was installed and a newer release that waits for an admin, with nothing to press", async () => {
    signedIn();
    on("GET", "instance/updates", available({ installed_with: "helm", can_apply: false, updater: { state: "not_installed", version: null } }));
    await renderApp(PATH);
    expect(facts()).toHaveTextContent("Installed withHelm on Kubernetes");
    expect(status()).toHaveTextContent(/^StatusKaeso 40\.4\.3 is available New$/);
    const updatesRegion = screen.getByRole("region", { name: "Updates" });
    expect(within(updatesRegion).queryByRole("link")).not.toBeInTheDocument();
    expect(within(updatesRegion).queryByRole("button")).not.toBeInTheDocument();
  });

  it("says when the updater last updated Kaeso, when the next update window opens and what installs in it", async () => {
    signedIn();
    on("GET", "instance/updates", available({ updated_at: "2026-10-14T03:04:00Z" }));
    await renderApp(PATH);
    expect(status()).toHaveTextContent(
      /^StatusKaeso 40\.4\.3 installs in the next update windowHow updates installAutomaticallyLast updated14 Oct 2026, 03:04Next update window16 Oct 2026, 03:00$/,
    );
    queryClient.setQueryData(updatesQuery.queryKey, updates({ updater: { state: "not_installed", version: null } }));
    await waitFor(() => expect(status()).toHaveTextContent(/^StatusKaeso is up to date$/));
    queryClient.setQueryData(updatesQuery.queryKey, updates({ settings: updateSettings({ check: false }) }));
    await waitFor(() => expect(status(), "with checks off nothing installs by itself").toHaveTextContent(/^StatusKaeso is up to date$/));
    queryClient.setQueryData(updatesQuery.queryKey, available({ settings: updateSettings({ check: false, next_auto_update_at: null }) }));
    await waitFor(() =>
      expect(status(), "a release found before checks were turned off waits for an admin").toHaveTextContent(/^StatusKaeso 40\.4\.3 is available New$/),
    );
  });

  it("with manual updates, says a new release is available and leads to Updates to install it", async () => {
    signedIn();
    on("GET", "instance/updates", available({ settings: updateSettings({ mode: "manual", next_auto_update_at: null }), updated_at: "2026-10-14T03:04:00Z" }));
    await renderApp(PATH);
    expect(status()).toHaveTextContent(/^StatusKaeso 40\.4\.3 is available NewHow updates installManuallyLast updated14 Oct 2026, 03:04$/);
    const updatesRegion = screen.getByRole("region", { name: "Updates" });
    expect(within(updatesRegion).getByRole("link", { name: "Open Updates" })).toHaveAttribute("href", "/settings/instance/updates");
    queryClient.setQueryData(updatesQuery.queryKey, updates({ settings: updateSettings({ mode: "manual", next_auto_update_at: null }) }));
    await waitFor(() => expect(status()).toHaveTextContent(/^StatusKaeso is up to dateHow updates installManually$/));
    expect(within(updatesRegion).queryByRole("link")).not.toBeInTheDocument();
  });

  it("says when Kaeso is up to date, hasn't looked yet, or is updating", async () => {
    signedIn();
    on("GET", "instance/updates", updates());
    await renderApp(PATH);
    expect(status()).toHaveTextContent("StatusKaeso is up to dateHow updates installAutomaticallyNext update window16 Oct 2026, 03:00");
    expect(facts()).toHaveTextContent("Installed withDocker Compose");
    queryClient.setQueryData(updatesQuery.queryKey, updates({ state: "unknown" }));
    await waitFor(() => expect(status()).toHaveTextContent("Kaeso hasn't looked for releases yet"));
    queryClient.setQueryData(updatesQuery.queryKey, available({ job: updateJob({ to: release().version }) }));
    await waitFor(() => expect(status()).toHaveTextContent("Updating to Kaeso 40.4.3"));
  });

  it("says why the update state is missing, also when something other than the gateway answers", async () => {
    signedIn();
    on("GET", "instance/updates", apiError(500, "internal", "Something went wrong on the gateway."));
    await renderApp(PATH);
    expect(await screen.findByText("The update status couldn't load")).toBeInTheDocument();
    expect(within(screen.getByRole("region", { name: "Updates" })).getByText("Something went wrong on the gateway.")).toBeInTheDocument();
    on("GET", "instance/updates", () => new Response("<!doctype html><title>Portal</title>", { status: 200, headers: { "content-type": "text/html" } }));
    queryClient.clear();
    await renderApp(PATH);
    await waitFor(() =>
      expect(
        within(screen.getAllByRole("region", { name: "Updates" }).at(-1) as HTMLElement).getByText("Can't reach the gateway; try again."),
      ).toBeInTheDocument(),
    );
  });
});

describe("the About page while it loads", () => {
  it("draws the name at once and the rest together once the version and update state are in, and never goes back to waiting", async () => {
    signedIn();
    let answer: (value: WhatsNewView) => void = () => {};
    let answerUpdates: (value: ReturnType<typeof updates>) => void = () => {};
    on("GET", "me/whats-new", () => new Promise((resolve) => (answer = resolve)));
    on("GET", "instance/updates", () => new Promise((resolve) => (answerUpdates = resolve)));
    await queryClient.fetchQuery(sessionQuery);
    await renderUi(<AboutPage />);
    expect(await screen.findByText(TAGLINE)).toBeInTheDocument();
    expect(identity()).toHaveTextContent(new RegExp(`^${TAGLINE}$`));
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent("Loading"));
    answer(running({ version: "40.4.2", prerelease: false }));
    await waitFor(() => expect(requests("GET", "me/whats-new")).toHaveLength(1));
    expect(screen.queryByRole("region", { name: "Details for a bug report" })).not.toBeInTheDocument();
    expect(identity()).toHaveTextContent(new RegExp(`^${TAGLINE}$`));
    answerUpdates(updates());
    await waitFor(() => expect(identity()).toHaveTextContent("Version40.4.2"));
    expect(screen.getByRole("region", { name: "Updates" })).toHaveTextContent("Kaeso is up to date");
    expect(document.title).toBe("About · Kaeso");
    void queryClient.invalidateQueries({ queryKey: updatesQuery.queryKey });
    await waitFor(() => expect(requests("GET", "instance/updates")).toHaveLength(2));
    expect(screen.getByRole("region", { name: "Updates" })).toHaveTextContent("Kaeso is up to date");
  });

  it("waits only for the version when the person can't administer the instance", async () => {
    member();
    await renderApp(PATH);
    expect(identity()).toHaveTextContent("Version40.4.2");
    expect(requests("GET", "instance/updates")).toHaveLength(0);
  });
});
