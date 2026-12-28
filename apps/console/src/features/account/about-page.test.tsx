import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { screen, waitFor, within } from "@testing-library/react";
import license from "../../../../../LICENSE?raw";
import { version as consoleVersion } from "../../../package.json";
import { signedIn, user as person, whoAmI } from "~/test/fixtures";
import { available, updateJob, updates, updateSettings } from "~/test/fixtures/instance-account";
import { apiError, on, requests } from "~/test/network";
import { asPhone } from "~/test/phone";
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

// What "2 min ago" is counted from; the page's own timers go on.
beforeEach(() => vi.useFakeTimers({ now: new Date("2026-10-15T12:02:00Z"), toFake: ["Date"] }));
afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
});

const TAGLINE = "The open-source AI gateway you run yourself";
const NOTES = `You can run a Kaeso of your own.

### Highlights

- **Set up in the app.** Choose to run Kaeso on your computer. More follows.

### Fixed

- Streams keep their last chunk.`;
const identity = () => screen.getByText(TAGLINE).parentElement as HTMLElement;
const problem = () => screen.getByRole("region", { name: "Something not right?" });
const facts = () => problem().querySelector("dl") as HTMLElement;

function inBrowser(agent: string) {
  vi.spyOn(navigator, "userAgent", "get").mockReturnValue(agent);
}

describe("the About page", () => {
  it("shows every signed-in person Kaeso's name, version and its day, without a word about updates", async () => {
    member();
    await renderApp(PATH);
    expect(screen.getByRole("heading", { name: "About", level: 1 })).toHaveClass("sr-only");
    expect(within(identity()).getByRole("img", { name: "Kaeso" })).toBeInTheDocument();
    expect(identity()).toHaveTextContent(`${TAGLINE}Version 40.4.2Published 1 Oct 2026`);
    expect(within(identity()).queryByText("Pre-release")).not.toBeInTheDocument();
    expect(screen.queryByText(/Up to date|Checked|is out/)).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Check now" })).not.toBeInTheDocument();
    expect(screen.queryByText("Installed with")).not.toBeInTheDocument();
    expect(requests("GET", "instance/updates")).toHaveLength(0);
  });

  it("sets a release without a publish date or notes as the version alone", async () => {
    member();
    on("GET", "me/whats-new", running({ version: "40.4.2", prerelease: false, published_at: null }));
    await renderApp(PATH);
    expect(identity()).toHaveTextContent(new RegExp(`^${TAGLINE}Version 40\\.4\\.2$`));
    expect(screen.queryByRole("button", { name: "Release notes" })).not.toBeInTheDocument();
  });

  it("shows what the running release brought, and opens its notes beside the page", async () => {
    member();
    on("GET", "me/whats-new", running({ version: "40.4.2", prerelease: false, notes: NOTES }));
    const { user } = await renderApp(PATH);
    const news = await screen.findByRole("region", { name: "New in 40.4.2" });
    expect(within(news).getByText("You can run a Kaeso of your own.")).toBeInTheDocument();
    expect(within(news).getByText("Set up in the app").nextElementSibling).toHaveTextContent(/^Choose to run Kaeso on your computer\.$/);
    await user.click(within(news).getByRole("button", { name: "Release notes" }));
    const sheet = await screen.findByRole("dialog", { name: "Kaeso 40.4.2" });
    expect(await within(sheet).findByText("Streams keep their last chunk.")).toBeInTheDocument();
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
  });

  it("says in one line what a bug report needs, opens it to read and copies it in one go, saying so to screen readers", async () => {
    member();
    on("GET", "me/whats-new", running());
    inBrowser(CHROME_ON_MAC);
    const { user } = await renderApp(PATH);
    const line = within(problem()).getByRole("button", { name: "Kaeso 40.5.0-rc.1, Chrome on macOS" });
    expect(line).toHaveAttribute("aria-expanded", "false");
    expect(facts()).not.toBeVisible();
    await user.click(line);
    expect(facts()).toBeVisible();
    expect(facts()).toHaveTextContent(`Version40.5.0-rc.1Console${consoleVersion}BrowserChrome 142 on macOS`);
    expect(within(identity()).getByText("Pre-release")).toBeInTheDocument();
    const writeText = vi.spyOn(navigator.clipboard, "writeText");
    await user.click(screen.getByRole("button", { name: "Copy details" }));
    await waitFor(() => expect(writeText).toHaveBeenCalledWith(`Version: 40.5.0-rc.1\nConsole: ${consoleVersion}\nBrowser: Chrome 142 on macOS`));
    expect(screen.getByText("Details copied")).toHaveAttribute("role", "status");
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
    expect(screen.getAllByRole("region", { name: "Something not right?" }).at(-1)?.querySelector("dl")).toHaveTextContent(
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

  it("says so when the page is of another version than the gateway; the same version it doesn't say twice", async () => {
    member();
    await renderApp(PATH);
    expect(screen.getByText(`This page is still ${consoleVersion}. Reload it to get the console of 40.4.2.`)).toBeInTheDocument();
    on("GET", "me/whats-new", running({ version: consoleVersion, prerelease: false }));
    await queryClient.invalidateQueries();
    await waitFor(() => expect(screen.queryByText(/This page is still/)).not.toBeInTheDocument());
    expect(within(problem()).getByRole("button", { name: new RegExp(`^Kaeso ${consoleVersion.replaceAll(".", "\\.")}`) })).toBeInTheDocument();
  });

  it("ends in one line of links in the console's language, with this build's license and notices, and the license's own copyright line", async () => {
    member();
    on("GET", "auth/session", whoAmI({ user: person({ is_instance_admin: false }), locale: "de" }));
    await renderApp(PATH, { locale: "de" });
    expect(await screen.findByRole("heading", { name: "Info", level: 1 })).toBeInTheDocument();
    expect(screen.getByText("Das Open-Source-AI-Gateway, das Sie selbst betreiben")).toBeInTheDocument();
    const more = {
      Dokumentation: "https://docs.kaeso.app/de/",
      Änderungsprotokoll: "https://kaeso.app/de/changelog",
      Website: "https://kaeso.app/de",
      Quellcode: "https://github.com/logicplanes/kaeso",
      "GitHub-Stern geben": "https://github.com/logicplanes/kaeso",
    };
    const legal = {
      "MIT-Lizenz": `https://github.com/logicplanes/kaeso/blob/v${consoleVersion}/LICENSE`,
      Hinweise: `https://github.com/logicplanes/kaeso/blob/v${consoleVersion}/NOTICE.md`,
      Sicherheitsrichtlinie: "https://github.com/logicplanes/kaeso/security/policy",
    };
    for (const [nav, links] of [
      ["Mehr über Kaeso", more],
      ["Lizenz und Hinweise", legal],
    ] as const)
      for (const [name, href] of Object.entries(links)) {
        const link = within(screen.getByRole("navigation", { name: nav })).getByRole("link", { name: `${name} (öffnet in einem neuen Tab)` });
        expect(link).toHaveAttribute("href", href);
        expect(link).toHaveAttribute("target", "_blank");
      }
    const holder = /Copyright \(c\) (.+)/.exec(license)?.[1];
    expect(screen.getByText(`© ${holder}`)).toBeInTheDocument();
  });

  it("writes the English links without a language in their path", async () => {
    member();
    await renderApp(PATH);
    expect(screen.getByRole("link", { name: /^Website/ })).toHaveAttribute("href", "https://kaeso.app");
    expect(screen.getByRole("link", { name: /^Changelog/ })).toHaveAttribute("href", "https://kaeso.app/changelog");
  });

  it("says why the version is missing and loads it again on request", async () => {
    member();
    let fail = true;
    on("GET", "me/whats-new", () => (fail ? apiError(503, "unavailable", "The gateway is starting.") : running({ version: "40.4.2", prerelease: false })));
    const { user } = await renderApp(PATH);
    expect(await screen.findByText("The running version couldn't load")).toBeInTheDocument();
    expect(screen.getByText("The gateway is starting.")).toBeInTheDocument();
    fail = false;
    await user.click(screen.getByRole("button", { name: "Try again" }));
    await waitFor(() => expect(identity()).toHaveTextContent("Version 40.4.2"));
  });
});

describe("the About page without an answer", () => {
  // Something in front of the gateway answers in its place, as a proxy does while Kaeso restarts.
  const notTheGateway = () => new Response("<html>", { headers: { "content-type": "application/json" } });

  it("says that the gateway can't be reached where the version would stand", async () => {
    member();
    on("GET", "me/whats-new", notTheGateway);
    await renderApp(PATH);
    expect(await screen.findByText("The running version couldn't load")).toBeInTheDocument();
    expect(screen.getByText("Can't reach the gateway; try again.")).toBeInTheDocument();
  });

  it("says so for the update status too, in its hint", async () => {
    signedIn();
    on("GET", "instance/updates", notTheGateway);
    const { user } = await renderApp(PATH);
    await user.hover(await within(identity()).findByText("The update status couldn't load"));
    expect((await screen.findAllByText("Can't reach the gateway; try again.")).length).toBeGreaterThan(0);
  });
});

describe("the About page on a phone", () => {
  it("has its title in the bar, and the name below it", async () => {
    asPhone();
    member();
    await renderApp(PATH);
    const title = screen.getByRole("heading", { name: "About", level: 1 });
    expect(title).not.toHaveClass("sr-only");
    expect(within(identity()).getByRole("img", { name: "Kaeso" })).toBeInTheDocument();
  });
});

describe("the About page for instance admins", () => {
  it("says how the version stands in the words of Updates, and looks again on Check now", async () => {
    signedIn();
    on("GET", "instance/updates", updates());
    on("POST", "instance/updates/check", updates());
    const { user } = await renderApp(PATH);
    expect(identity()).toHaveTextContent(/Version 40\.4\.2Up to date·Checked 2 min ago·Check now/);
    expect(facts()).toHaveTextContent("Installed withDocker Compose");
    await user.click(screen.getByRole("button", { name: "Check now" }));
    await waitFor(() => expect(requests("POST", "instance/updates/check")).toHaveLength(1));
    queryClient.setQueryData(
      updatesQuery.queryKey,
      updates({ state: "unknown", check: { last_checked_at: null, last_success_at: null, next_check_at: null, error: null } }),
    );
    await waitFor(() => expect(identity()).toHaveTextContent(/40\.4\.2Not checked yet·Check now/));
    queryClient.setQueryData(
      updatesQuery.queryKey,
      updates({ check: { last_checked_at: null, last_success_at: null, next_check_at: null, error: "update.kaeso.app answered 502" } }),
    );
    await waitFor(() => expect(identity()).toHaveTextContent("The last check failed·update.kaeso.app answered 502·Check now"));
    expect(identity()).not.toHaveTextContent("Up to date");
  });

  it.each([
    ["installs by itself", available()],
    ["waits for an admin", available({ settings: updateSettings({ mode: "manual", next_auto_update_at: null }) })],
    ["comes with Helm", available({ installed_with: "helm", can_apply: false, updater: { state: "not_installed", version: null } })],
  ])("says a release is out and leads to Updates when it %s", async (_, u) => {
    signedIn();
    on("GET", "instance/updates", u);
    await renderApp(PATH);
    expect(within(identity()).getByText("40.4.3 is out")).toBeInTheDocument();
    expect(within(identity()).getByRole("link", { name: "See what it brings" })).toHaveAttribute("href", "/settings/instance/updates");
    expect(identity()).toHaveTextContent("Version 40.4.2");
    expect(facts()).toHaveTextContent(u.installed_with === "helm" ? "Installed withHelm on Kubernetes" : "Installed withDocker Compose");
  });

  it.each([
    ["en", 99, "Star on GitHub (opens in a new tab)"],
    ["en", null, "Star on GitHub (opens in a new tab)"],
    ["en", 100, "Star on GitHub 100 (opens in a new tab)"],
    ["en", 1234, "Star on GitHub 1.2K (opens in a new tab)"],
    ["de", 12_345, "GitHub-Stern geben 12.345 (öffnet in einem neuen Tab)"],
    ["zh-CN", 12_345, /^在 GitHub 上加星标 1\.2万\s*（在新标签页中打开）$/],
  ] as const)("asks for a star beside the source code, in %s with %s stars", async (locale, github_stars, name) => {
    signedIn({ session: whoAmI({ locale }) });
    on("GET", "instance/updates", updates({ github_stars }));
    await renderApp(PATH, { locale });
    expect(await screen.findByRole("link", { name })).toHaveAttribute("href", "https://github.com/logicplanes/kaeso");
  });

  it("says when Kaeso is updating, and leads to its steps", async () => {
    signedIn();
    on("GET", "instance/updates", available({ job: updateJob() }));
    await renderApp(PATH);
    expect(within(identity()).getByText("Updating to Kaeso 40.4.3")).toBeInTheDocument();
    expect(within(identity()).getByRole("link", { name: "See how far it is" })).toHaveAttribute("href", "/settings/instance/updates");
  });

  it("keeps the rest of the page when the update status is missing, and asks for it again", async () => {
    signedIn();
    let fail = true;
    on("GET", "instance/updates", () => (fail ? apiError(500, "internal", "Something went wrong on the gateway.") : updates()));
    const { user } = await renderApp(PATH);
    expect(await within(identity()).findByText("The update status couldn't load")).toBeInTheDocument();
    expect(facts()).not.toHaveTextContent("Installed with");
    fail = false;
    await user.click(within(identity()).getByRole("button", { name: "Try again" }));
    expect(await within(identity()).findByText("Up to date")).toBeInTheDocument();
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
    expect(screen.queryByRole("region", { name: "Something not right?" })).not.toBeInTheDocument();
    expect(identity()).toHaveTextContent(new RegExp(`^${TAGLINE}$`));
    answerUpdates(updates());
    await waitFor(() => expect(identity()).toHaveTextContent("Version 40.4.2"));
    expect(identity()).toHaveTextContent("Up to date");
    expect(document.title).toBe("About · Kaeso");
    void queryClient.invalidateQueries({ queryKey: updatesQuery.queryKey });
    await waitFor(() => expect(requests("GET", "instance/updates")).toHaveLength(2));
    expect(identity()).toHaveTextContent("Up to date");
  });

  it("waits only for the version when the person can't administer the instance", async () => {
    member();
    await renderApp(PATH);
    expect(identity()).toHaveTextContent("Version 40.4.2");
    expect(requests("GET", "instance/updates")).toHaveLength(0);
  });
});
