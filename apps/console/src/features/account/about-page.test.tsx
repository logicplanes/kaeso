import { afterEach, describe, expect, it, vi } from "vitest";
import { screen, waitFor, within } from "@testing-library/react";
import bugReport from "../../../../../.github/ISSUE_TEMPLATE/bug_report.yml?raw";
import { version as consoleVersion } from "../../../package.json";
import { signedIn, user as person, whoAmI } from "~/test/fixtures";
import { available, updates } from "~/test/fixtures/instance-account";
import { apiError, on, requests } from "~/test/network";
import { asPhone } from "~/test/phone";
import { renderApp, renderUi } from "~/test/render";
import { queryClient } from "~/query";
import { sessionQuery } from "~/auth/session";
import { whatsNewQuery } from "~/api/queries/whats-new";
import type { WhatsNewView } from "~/api/generated/types";
import { AboutPage } from "./about-page";

const PATH = "/settings/about";
const CHROME_ON_MAC = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/142.0.0.0 Safari/537.36";
const NOTES = "You can run a Kaeso of your own.\n\n### Highlights\n\n- **Set up in the app.** Choose to run Kaeso on your computer.";

function member(locale?: "de" | "zh-CN") {
  signedIn({ session: whoAmI({ user: person({ is_instance_admin: false }), ...(locale ? { locale } : {}) }) });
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

function inBrowser(agent: string) {
  vi.spyOn(navigator, "userAgent", "get").mockReturnValue(agent);
}

afterEach(() => vi.restoreAllMocks());

const main = () => screen.getByRole("main");

async function report(user: Awaited<ReturnType<typeof renderApp>>["user"], name = "Report a problem") {
  await user.click(await screen.findByRole("button", { name }));
  return within(await screen.findByRole("dialog", { name }));
}

async function copied(user: Awaited<ReturnType<typeof renderApp>>["user"], dialog: Awaited<ReturnType<typeof report>>, name = "Copy details") {
  const writeText = vi.spyOn(navigator.clipboard, "writeText");
  await user.click(dialog.getByRole("button", { name }));
  await waitFor(() => expect(writeText).toHaveBeenCalled());
  return writeText.mock.lastCall?.[0];
}

const prefilled = (dialog: Awaited<ReturnType<typeof report>>) =>
  Object.fromEntries(new URL(dialog.getByRole("link", { name: /^Open GitHub/ }).getAttribute("href") ?? "").searchParams);

describe("the About page", () => {
  it("shows the name, a sentence, one line of words, and who made it at the foot", async () => {
    member();
    on("GET", "me/whats-new", running({ version: consoleVersion, prerelease: false }));
    await renderApp(PATH);
    await screen.findByText(`Version ${consoleVersion}`);
    expect(screen.getByRole("heading", { name: "About", level: 1 })).toHaveClass("sr-only");
    expect(within(main()).getByRole("img", { name: "Kaeso" })).toBeInTheDocument();
    expect(main()).toHaveTextContent(
      new RegExp(
        `The open-source AI gateway you run yourselfVersion ${consoleVersion.replaceAll(".", "\\.")}MIT License.*Documentation.*Source code.*Report a problemDevin Oldenburg$`,
      ),
    );
    const foot = within(main()).getByText("Devin Oldenburg").parentElement as HTMLElement;
    // Read out as "Logicplanes, Devin Oldenburg".
    expect(within(foot).getByRole("img", { name: "Logicplanes" })).toBe(foot.firstElementChild);
    expect(requests("GET", "instance/updates")).toHaveLength(0);
  });

  it("leaves what a release brought and how updates stand to other pages", async () => {
    signedIn();
    on("GET", "me/whats-new", running({ version: "40.4.2", prerelease: false, notes: NOTES }));
    on("GET", "instance/updates", available({ github_stars: 1234 }));
    await renderApp(PATH);
    await screen.findByText("Version 40.4.2");
    expect(main()).not.toHaveTextContent(/New in|Set up in the app|is out|Up to date|Star|1\.2K/);
  });

  it("opens the running version's release notes from the version itself", async () => {
    member();
    on("GET", "me/whats-new", running({ version: "40.4.2", prerelease: false, notes: NOTES }));
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("button", { name: "Version 40.4.2" }));
    const sheet = await screen.findByRole("dialog", { name: "Kaeso 40.4.2" });
    expect(await within(sheet).findByText("Set up in the app.")).toBeInTheDocument();
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
  });

  it("names a version without notes in plain words", async () => {
    member();
    on("GET", "me/whats-new", running({ version: "40.4.2", prerelease: false }));
    await renderApp(PATH);
    expect(await screen.findByText("Version 40.4.2")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Version 40.4.2" })).not.toBeInTheDocument();
  });

  it.each([
    [undefined, { "MIT License": "", Documentation: "https://docs.kaeso.app/", "Source code": "https://github.com/logicplanes/kaeso" }, "(opens in a new tab)"],
    ["de", { "MIT-Lizenz": "", Dokumentation: "https://docs.kaeso.app/de/", Quellcode: "https://github.com/logicplanes/kaeso" }, "(öffnet in einem neuen Tab)"],
  ] as const)("leads to the licence of this build, the documentation and the source in a new tab, in %s", async (lang, links, note) => {
    member(lang);
    await renderApp(PATH, lang ? { locale: lang } : {});
    for (const [name, href] of Object.entries(links)) {
      const link = await within(main()).findByRole("link", { name: `${name} ${note}` });
      expect(link).toHaveAttribute("href", href || `https://github.com/logicplanes/kaeso/blob/v${consoleVersion}/NOTICE.md#kaesos-licence-and-what-it-covers`);
      expect(link).toHaveAttribute("target", "_blank");
    }
    expect(within(main()).getAllByRole("link")).toHaveLength(3);
  });

  it("asks for the running version again on opening, so a report after an update without a reload is current", async () => {
    member();
    await queryClient.fetchQuery(whatsNewQuery);
    on("GET", "me/whats-new", running({ version: "40.5.0", prerelease: false }));
    await renderApp(PATH);
    expect(await screen.findByText("Version 40.5.0")).toBeInTheDocument();
    expect(requests("GET", "me/whats-new").length).toBeGreaterThanOrEqual(2);
  });

  it("says so when the page is of another version than the gateway", async () => {
    member();
    await renderApp(PATH);
    expect(await screen.findByText(`This page is still ${consoleVersion}. Reload it to get the console of 40.4.2.`)).toBeInTheDocument();
    on("GET", "me/whats-new", running({ version: consoleVersion, prerelease: false }));
    await queryClient.invalidateQueries();
    await waitFor(() => expect(screen.queryByText(/This page is still/)).not.toBeInTheDocument());
  });

  it("stands complete while only the version is on its way", async () => {
    member();
    let answer: (value: WhatsNewView) => void = () => {};
    on("GET", "me/whats-new", () => new Promise((resolve) => (answer = resolve)));
    await queryClient.fetchQuery(sessionQuery);
    await renderUi(<AboutPage />);
    expect(await screen.findByText("MIT License")).toBeInTheDocument();
    expect(screen.queryByText(/^Version/)).not.toBeInTheDocument();
    expect(document.title).toBe("About · Kaeso");
    await waitFor(() => expect(requests("GET", "me/whats-new")).toHaveLength(1));
    answer(running({ version: "40.4.2", prerelease: false }));
    expect(await screen.findByText("Version 40.4.2")).toBeInTheDocument();
  });

  it("has its title in the bar on a phone", async () => {
    asPhone();
    member();
    await renderApp(PATH);
    expect(screen.getByRole("heading", { name: "About", level: 1 })).not.toHaveClass("sr-only");
  });
});

describe("Report a problem on the About page", () => {
  it("shows what a report needs, opens GitHub with it filled in, and copies it for those without an account", async () => {
    member();
    on("GET", "me/whats-new", running());
    inBrowser(CHROME_ON_MAC);
    const { user } = await renderApp(PATH);
    await screen.findByText("Version 40.5.0-rc.1");
    const dialog = await report(user);
    for (const value of ["40.5.0-rc.1", consoleVersion, "Chrome 142 on macOS"]) expect(dialog.getByText(value)).toBeInTheDocument();
    expect(dialog.getByRole("link", { name: /^Open GitHub/ })).toHaveAttribute("target", "_blank");
    expect(prefilled(dialog)).toEqual({ template: "bug_report.yml", version: `40.5.0-rc.1, console ${consoleVersion}`, environment: "Chrome 142 on macOS" });
    expect(await copied(user, dialog)).toBe(`Version: 40.5.0-rc.1\nConsole: ${consoleVersion}\nBrowser: Chrome 142 on macOS`);
    expect(dialog.getByText("Details copied")).toHaveAttribute("role", "status");
    expect(dialog.getByRole("button", { name: "Copied" })).toBeInTheDocument();
  });

  it("fills in fields GitHub's form has", () => {
    for (const id of ["version", "environment"]) expect(bugReport).toMatch(new RegExp(`^ {4}id: ${id}$`, "m"));
  });

  it("copies in the reader's language, and fills the form in English", async () => {
    signedIn({ session: whoAmI({ locale: "zh-CN" }) });
    on("GET", "me/whats-new", running({ version: consoleVersion, prerelease: false }));
    on("GET", "instance/updates", available({ installed_with: "helm", can_apply: false, updater: { state: "not_installed", version: null } }));
    inBrowser(CHROME_ON_MAC);
    const { user } = await renderApp(PATH, { locale: "zh-CN" });
    const dialog = await report(user, "报告问题");
    expect(await dialog.findByText("Kubernetes 上的 Helm")).toBeInTheDocument();
    expect(await copied(user, dialog, "复制信息")).toBe(
      `版本：${consoleVersion}\n控制台：${consoleVersion}\n安装方式：Kubernetes 上的 Helm\n浏览器：macOS 上的 Chrome 142`,
    );
    const href = dialog.getByRole("link", { name: /打开 GitHub/ }).getAttribute("href") ?? "";
    expect(Object.fromEntries(new URL(href).searchParams)).toEqual({
      template: "bug_report.yml",
      version: consoleVersion,
      environment: "Helm on Kubernetes, Chrome 142 on macOS",
    });
  });

  it("says for instance admins that Kaeso is installed with Docker Compose", async () => {
    signedIn();
    on("GET", "instance/updates", updates());
    inBrowser("curl/8.0");
    const { user } = await renderApp(PATH);
    const dialog = await report(user);
    expect(await dialog.findByText("Docker Compose")).toBeInTheDocument();
    expect(prefilled(dialog).environment).toBe("Docker Compose");
  });

  it("names only the page's own version while the gateway doesn't answer, and no browser when the user agent names none", async () => {
    member();
    on("GET", "me/whats-new", () => apiError(503, "unavailable", "The gateway is starting."));
    inBrowser("curl/8.0");
    const { user } = await renderApp(PATH);
    expect(await screen.findByText(`Version ${consoleVersion}`)).toBeInTheDocument();
    const dialog = await report(user);
    expect(prefilled(dialog)).toEqual({ template: "bug_report.yml", version: consoleVersion, environment: "" });
    expect(await copied(user, dialog)).toBe(`Console: ${consoleVersion}`);
  });

  it("names the system alone for a browser it doesn't know", async () => {
    member();
    inBrowser("Mozilla/5.0 (X11; Linux x86_64) Gecko");
    const { user } = await renderApp(PATH);
    expect(prefilled(await report(user)).environment).toBe("Linux");
  });
});
