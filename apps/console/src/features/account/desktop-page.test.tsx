import { afterEach, describe, expect, it } from "vitest";
import { act, screen, waitFor, within } from "@testing-library/react";
import { signedIn, whoAmI } from "~/test/fixtures";
import { renderApp, renderUi } from "~/test/render";
import { DesktopPage } from "./desktop-page";

const PATH = "/settings/account/desktop";

type Platform = "macos" | "windows" | "linux";

function inTheApp(platform: Platform, updates?: { automatic: boolean; version: string }) {
  const posted: Record<string, unknown>[] = [];
  let current = updates;
  Object.defineProperty(window, "kaesoShell", {
    configurable: true,
    value: {
      platform,
      post: (message: Record<string, unknown>) => posted.push(message),
      get updates() {
        return current;
      },
    },
  });
  const choose = (next: { automatic: boolean; version: string }) => {
    current = next;
    window.dispatchEvent(new CustomEvent("kaeso:shell", { detail: { type: "updates", ...next } }));
  };
  return { posted, choose };
}

const settingsNav = (name = "Settings") => screen.getByRole("navigation", { name });

afterEach(() => {
  Reflect.deleteProperty(window, "kaesoShell");
});

describe("desktop in the Kaeso app for Mac", () => {
  it("shows the app and its version, checks for updates and chooses how they install", async () => {
    const app = inTheApp("macos", { automatic: true, version: "0.7.10" });
    signedIn();
    const { user } = await renderApp(PATH);
    expect(await screen.findByRole("heading", { name: "Desktop", level: 1 })).toBeInTheDocument();
    expect(screen.getByText("The Kaeso app on this computer and how it updates.")).toBeInTheDocument();
    expect(screen.getByText("Kaeso app for Mac")).toBeInTheDocument();
    expect(screen.getByText("Version 0.7.10")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Check for updates" }));
    expect(app.posted).toEqual([{ type: "check-for-updates" }]);

    const automatic = screen.getByRole("switch", { name: "Install updates automatically" });
    expect(screen.getByText("When off, the app asks first and shows what's new.")).toBeInTheDocument();
    expect(automatic).toBeChecked();
    await user.click(automatic);
    expect(app.posted.at(-1)).toEqual({ type: "updates", automatic: false });
    expect(automatic).toBeChecked();
    act(() => app.choose({ automatic: false, version: "0.7.10" }));
    await waitFor(() => expect(screen.getByRole("switch", { name: "Install updates automatically" })).not.toBeChecked());
    await user.click(screen.getByRole("switch", { name: "Install updates automatically" }));
    expect(app.posted.at(-1)).toEqual({ type: "updates", automatic: true });
  });

  it("follows a version the app installed while the page was open", async () => {
    const app = inTheApp("macos", { automatic: true, version: "0.7.10" });
    signedIn();
    await renderApp(PATH);
    expect(await screen.findByText("Version 0.7.10")).toBeInTheDocument();
    act(() => app.choose({ automatic: true, version: "0.7.11" }));
    expect(await screen.findByText("Version 0.7.11")).toBeInTheDocument();
  });

  it("sits next to Appearance in the account's settings", async () => {
    inTheApp("macos", { automatic: true, version: "0.7.10" });
    signedIn();
    await renderApp(PATH);
    await screen.findByRole("heading", { name: "Desktop", level: 1 });
    const links = within(settingsNav())
      .getAllByRole("link")
      .map((l) => l.getAttribute("href"));
    expect(links.indexOf("/settings/account/desktop")).toBe(links.indexOf("/settings/account/appearance") + 1);
  });

  it.each([
    ["de", "Einstellungen", "Desktop", "Kaeso-App für den Mac", "Version 0.7.10", "Nach Updates suchen", "Updates automatisch installieren"],
    ["zh-CN", "设置", "桌面应用", "Mac 版 Kaeso 应用", "版本 0.7.10", "检查更新", "自动安装更新"],
  ] as const)("speaks %s", async (locale, settings, heading, app, version, check, automatic) => {
    inTheApp("macos", { automatic: false, version: "0.7.10" });
    signedIn({ session: whoAmI({ locale }) });
    await renderApp(PATH, { locale });
    expect(await screen.findByRole("heading", { name: heading, level: 1 })).toBeInTheDocument();
    expect(within(settingsNav(settings)).getByRole("link", { name: heading })).toHaveAttribute("href", PATH);
    expect(screen.getByText(app)).toBeInTheDocument();
    expect(screen.getByText(version)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: check })).toBeInTheDocument();
    expect(screen.getByRole("switch", { name: automatic })).not.toBeChecked();
  });

  it("names no version that an older app doesn't send", async () => {
    const app = inTheApp("macos", { automatic: true, version: "" });
    signedIn();
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("button", { name: "Check for updates" }));
    expect(app.posted).toEqual([{ type: "check-for-updates" }]);
    expect(screen.queryByText(/^Version/)).not.toBeInTheDocument();
  });

  it("offers no check and no choice in a build of the app that can't update itself", async () => {
    inTheApp("macos");
    signedIn();
    await renderApp(PATH);
    expect(await screen.findByText("This copy of the app doesn't update itself.")).toBeInTheDocument();
    expect(screen.getByText("Kaeso app for Mac")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Check for updates" })).not.toBeInTheDocument();
    expect(screen.queryByRole("switch", { name: "Install updates automatically" })).not.toBeInTheDocument();
  });
});

describe.each([
  ["windows", "Kaeso app for Windows"],
  ["linux", "Kaeso app for Linux"],
] as const)("desktop in the Kaeso app for %s", (platform, name) => {
  it("uses the same messages as the app for Mac", async () => {
    const app = inTheApp(platform, { automatic: false, version: "0.7.10" });
    signedIn();
    const { user } = await renderApp(PATH);
    expect(await screen.findByText(name)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Check for updates" }));
    await user.click(screen.getByRole("switch", { name: "Install updates automatically" }));
    expect(app.posted).toEqual([{ type: "check-for-updates" }, { type: "updates", automatic: true }]);
  });

  it("says when updates come from somewhere else, such as a package manager", async () => {
    inTheApp(platform);
    signedIn();
    await renderApp(PATH);
    expect(await screen.findByText(name)).toBeInTheDocument();
    expect(screen.getByText("This copy of the app doesn't update itself.")).toBeInTheDocument();
  });
});

describe("desktop in a browser", () => {
  it("has no tab and sends its address to the account", async () => {
    signedIn();
    const { router } = await renderApp(PATH);
    await waitFor(() => expect(router.state.location.pathname).toBe("/settings/account/profile"));
    expect(within(settingsNav()).queryByRole("link", { name: "Desktop" })).not.toBeInTheDocument();
    expect(within(settingsNav()).getByRole("link", { name: "Appearance" })).toBeInTheDocument();
  });

  it("shows only its heading when the page is drawn without the app", async () => {
    await renderUi(<DesktopPage />);
    expect(screen.getByRole("heading", { name: "Desktop", level: 1 })).toBeInTheDocument();
    expect(screen.queryByText("Kaeso app for Mac")).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Check for updates" })).not.toBeInTheDocument();
  });
});
