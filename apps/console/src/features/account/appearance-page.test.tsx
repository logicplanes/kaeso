import { describe, expect, it } from "vitest";
import { act, screen, waitFor } from "@testing-library/react";
import { signedIn, whoAmI } from "~/test/fixtures";
import { me } from "~/test/fixtures/instance-account";
import { apiError, on, requests } from "~/test/network";
import { notifications } from "~/test/fixtures/org";
import { renderApp } from "~/test/render";

const PATH = "/settings/account/appearance";

describe("appearance", () => {
  it("describes only what the page sets, now that the currency is the organization's", async () => {
    signedIn();
    await renderApp(PATH);
    expect(await screen.findByText("The console's theme in this browser, and its language.")).toBeInTheDocument();
    expect(screen.queryByText(/currency/i)).not.toBeInTheDocument();
  });

  it("switches the theme in this browser", async () => {
    signedIn();
    const { user } = await renderApp(PATH);
    const theme = await screen.findByRole("combobox", { name: "Theme" });
    expect(theme).toHaveTextContent("System");
    await user.click(theme);
    await user.click(await screen.findByRole("option", { name: "Dark" }));
    await waitFor(() => expect(screen.getByRole("combobox", { name: "Theme" })).toHaveTextContent("Dark"));
    expect(requests("PATCH", "me")).toHaveLength(0);
  });

  it("shows the language chosen while saving it, then the page in it", async () => {
    signedIn();
    let save!: () => void;
    on(
      "PATCH",
      "me",
      ({ body }: { body: Parameters<typeof me>[0] }) =>
        new Promise((resolve) => {
          save = () => {
            on("GET", "auth/session", whoAmI(body));
            resolve(me(body));
          };
        }),
    );
    const { user } = await renderApp(PATH);
    const language = await screen.findByRole("combobox", { name: "Language" });
    expect(language).toHaveTextContent("Automatic (English)");
    await user.click(language);
    await user.click(await screen.findByRole("option", { name: "Deutsch" }));
    await waitFor(() => expect(screen.getByRole("combobox", { name: "Language" })).toHaveTextContent("Deutsch"));
    expect(screen.getByRole("heading", { name: "Appearance", level: 1 })).toBeInTheDocument();
    save();
    await waitFor(() => expect(screen.getByRole("heading", { name: "Darstellung", level: 1 })).toBeInTheDocument());
    await waitFor(() => expect(screen.getByRole("combobox", { name: "Sprache" })).toHaveTextContent("Deutsch"));
    expect(requests("PATCH", "me").map((r) => r.body)).toEqual([{ locale: "de" }]);
  });

  it("shows the console in the language saved to the account", async () => {
    signedIn({ session: whoAmI({ locale: "zh-CN" }) });
    await renderApp(PATH);
    await waitFor(() => expect(screen.getByRole("heading", { name: "外观", level: 1 })).toBeInTheDocument());
    await waitFor(() => expect(screen.getByRole("combobox", { name: "语言" })).toHaveTextContent("简体中文"));
  });

  it("keeps the language when saving it is refused", async () => {
    signedIn();
    on("PATCH", "me", apiError(422, "invalid_request", "That language isn't supported."));
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("combobox", { name: "Language" }));
    await user.click(await screen.findByRole("option", { name: "English" }));
    expect((await notifications().findAllByText("That language isn't supported.")).length).toBeGreaterThan(0);
    expect(screen.getByRole("combobox", { name: "Language" })).toHaveTextContent("Automatic (English)");
  });
});

describe.each(["windows", "linux"] as const)("appearance in the Kaeso app for %s", (platform) => {
  it("offers no sidebar look, which only the app for Mac has", async () => {
    Object.defineProperty(window, "kaesoShell", { configurable: true, value: { platform, post: () => undefined } });
    try {
      signedIn();
      await renderApp(PATH);
      expect(await screen.findByRole("combobox", { name: "Language" })).toBeInTheDocument();
      expect(screen.queryByRole("combobox", { name: "Sidebar" })).not.toBeInTheDocument();
      expect(screen.queryByRole("switch", { name: "Install updates automatically" })).not.toBeInTheDocument();
    } finally {
      Reflect.deleteProperty(window, "kaesoShell");
    }
  });

  it("offers the update choice with the same messages once the app updates itself", async () => {
    const posted: Record<string, unknown>[] = [];
    Object.defineProperty(window, "kaesoShell", {
      configurable: true,
      value: { platform, post: (message: Record<string, unknown>) => posted.push(message), updates: { automatic: false } },
    });
    try {
      signedIn();
      const { user } = await renderApp(PATH);
      const automatic = await screen.findByRole("switch", { name: "Install updates automatically" });
      expect(automatic).not.toBeChecked();
      expect(screen.queryByRole("combobox", { name: "Sidebar" })).not.toBeInTheDocument();
      await user.click(automatic);
      expect(posted).toEqual([{ type: "updates", automatic: true }]);
    } finally {
      Reflect.deleteProperty(window, "kaesoShell");
    }
  });
});

describe("appearance in the Kaeso app for Mac", () => {
  function inTheApp(appearance: { sidebar: string; transparency: number; styles: string[] }, updates?: { automatic: boolean }) {
    const posted: Record<string, unknown>[] = [];
    let current = appearance;
    let choice = updates;
    Object.defineProperty(window, "kaesoShell", {
      configurable: true,
      value: {
        platform: "macos",
        post: (message: Record<string, unknown>) => posted.push(message),
        get appearance() {
          return current;
        },
        get updates() {
          return choice;
        },
      },
    });
    const change = (next: typeof appearance) => {
      current = next;
      window.dispatchEvent(new CustomEvent("kaeso:shell", { detail: { type: "appearance", ...next } }));
    };
    const choose = (next: { automatic: boolean }) => {
      choice = next;
      window.dispatchEvent(new CustomEvent("kaeso:shell", { detail: { type: "updates", ...next } }));
    };
    return { posted, change, choose };
  }
  const look = { sidebar: "translucent", transparency: 0.5, styles: ["translucent", "glass", "solid"] };
  const leave = () => Reflect.deleteProperty(window, "kaesoShell");

  it("sets how the app's sidebar looks and how much of the desktop shows through it", async () => {
    const app = inTheApp({ sidebar: "translucent", transparency: 0.5, styles: ["translucent", "glass", "solid"] });
    try {
      signedIn();
      const { user } = await renderApp(PATH);
      const sidebar = await screen.findByRole("combobox", { name: "Sidebar" });
      expect(sidebar).toHaveTextContent("Translucent");
      expect(screen.getByText("How the sidebar looks in the Kaeso app for Mac.")).toBeInTheDocument();
      await user.click(sidebar);
      expect(screen.getAllByRole("option").map((o) => o.textContent)).toEqual(["Translucent", "Liquid Glass", "Solid"]);
      await user.click(screen.getByRole("option", { name: "Liquid Glass" }));
      expect(app.posted).toEqual([{ type: "appearance", sidebar: "glass" }]);
      app.change({ sidebar: "glass", transparency: 0.5, styles: ["translucent", "glass", "solid"] });
      await waitFor(() => expect(screen.getByRole("combobox", { name: "Sidebar" })).toHaveTextContent("Liquid Glass"));
      const transparency = screen.getByRole("slider", { name: "Transparency" });
      expect(transparency).toHaveAttribute("aria-valuenow", "50");
      transparency.focus();
      await user.keyboard("{ArrowRight}");
      expect(app.posted.at(-1)).toEqual({ type: "appearance", transparency: 0.55 });
    } finally {
      leave();
    }
  });

  it("holds the transparency while the sidebar is solid, and offers only the looks this Mac can show and the console can name", async () => {
    inTheApp({ sidebar: "solid", transparency: 0.3, styles: ["translucent", "solid", "frosted"] });
    try {
      signedIn();
      const { user } = await renderApp(PATH);
      expect(await screen.findByRole("slider", { name: "Transparency" })).toBeDisabled();
      await user.click(screen.getByRole("combobox", { name: "Sidebar" }));
      expect(screen.getAllByRole("option").map((o) => o.textContent)).toEqual(["Translucent", "Solid"]);
    } finally {
      leave();
    }
  });

  it("chooses whether the app installs its updates by itself, and shows the app's choice", async () => {
    const app = inTheApp(look, { automatic: true });
    try {
      signedIn();
      const { user } = await renderApp(PATH);
      const automatic = await screen.findByRole("switch", { name: "Install updates automatically" });
      expect(screen.getByRole("heading", { name: "App updates", level: 2 })).toBeInTheDocument();
      expect(screen.getByText("When off, the app asks first and shows what's new.")).toBeInTheDocument();
      expect(automatic).toBeChecked();
      await user.click(automatic);
      expect(app.posted).toEqual([{ type: "updates", automatic: false }]);
      expect(automatic).toBeChecked();
      act(() => app.choose({ automatic: false }));
      await waitFor(() => expect(screen.getByRole("switch", { name: "Install updates automatically" })).not.toBeChecked());
      await user.click(screen.getByRole("switch", { name: "Install updates automatically" }));
      expect(app.posted.at(-1)).toEqual({ type: "updates", automatic: true });
      act(() => app.choose({ automatic: true }));
      await waitFor(() => expect(screen.getByRole("switch", { name: "Install updates automatically" })).toBeChecked());
    } finally {
      leave();
    }
  });

  it.each([
    ["de", "Updates automatisch installieren", "App-Updates"],
    ["zh-CN", "自动安装更新", "应用更新"],
  ] as const)("names the update choice in %s", async (locale, name, heading) => {
    inTheApp(look, { automatic: false });
    try {
      signedIn({ session: whoAmI({ locale }) });
      await renderApp(PATH, { locale });
      expect(await screen.findByRole("switch", { name })).not.toBeChecked();
      expect(screen.getByRole("heading", { name: heading, level: 2 })).toBeInTheDocument();
    } finally {
      leave();
    }
  });

  it("offers no update choice in a build of the app that can't update itself", async () => {
    inTheApp(look);
    try {
      signedIn();
      await renderApp(PATH);
      expect(await screen.findByRole("combobox", { name: "Sidebar" })).toBeInTheDocument();
      expect(screen.queryByRole("switch", { name: "Install updates automatically" })).not.toBeInTheDocument();
      expect(screen.queryByRole("heading", { name: "App updates" })).not.toBeInTheDocument();
    } finally {
      leave();
    }
  });

  it("leaves the app's settings out of the page in a browser", async () => {
    signedIn();
    await renderApp(PATH);
    await screen.findByRole("combobox", { name: "Theme" });
    expect(screen.queryByRole("combobox", { name: "Sidebar" })).not.toBeInTheDocument();
    expect(screen.queryByRole("slider", { name: "Transparency" })).not.toBeInTheDocument();
    expect(screen.queryByRole("switch", { name: "Install updates automatically" })).not.toBeInTheDocument();
    expect(screen.queryByRole("heading", { name: "App updates" })).not.toBeInTheDocument();
  });
});
