import { useEffect, useLayoutEffect } from "react";
import { QueryClientProvider } from "@tanstack/react-query";
import { screen, waitFor } from "@testing-library/react";
import { createRoot } from "react-dom/client";
import { afterEach, describe, expect, it, vi } from "vitest";
import { change, load, t } from "~/i18n";
import { queryClient } from "~/query";
import { signedIn, whoAmI } from "~/test/fixtures";
import { me } from "~/test/fixtures/instance-account";
import { on, requests } from "~/test/network";
import { renderApp } from "~/test/render";
import { I18nProvider } from "./provider";

const PATH = "/settings/account/appearance";

afterEach(() => {
  vi.restoreAllMocks();
});

describe("the console's language", () => {
  it("follows the language saved to the account", async () => {
    signedIn({ session: whoAmI({ locale: "de" }) });
    await renderApp(PATH);
    expect(await screen.findByRole("heading", { name: "Darstellung", level: 1 })).toBeInTheDocument();
    expect(document.documentElement.lang).toBe("de");
    expect(window.localStorage.getItem("kaeso:locale")).toBe("de");
  });

  it("draws no page in another language before that of the account, nor asks for its data twice", async () => {
    signedIn({ session: whoAmI({ locale: "de" }) });
    const titles = new Set<string>();
    const watch = new MutationObserver(() => {
      for (const h of document.querySelectorAll("h1, h2")) titles.add(h.textContent ?? "");
    });
    watch.observe(document.body, { childList: true, subtree: true, characterData: true });
    await renderApp("/settings/account/profile");
    await screen.findByRole("heading", { name: "Profil", level: 1 });
    watch.disconnect();
    expect([...titles]).not.toContain("Profile");
    expect(requests("GET", "me")).toHaveLength(1);
  });

  it("shows a language that is known before the first paint's effects have run", async () => {
    const acting = globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean | undefined };
    const before = acting.IS_REACT_ACT_ENVIRONMENT;
    acting.IS_REACT_ACT_ENVIRONMENT = false;
    const order: string[] = [];
    function Page() {
      useEffect(() => void order.push("effects"), []);
      // As a session that answers at once: after the commit, before what waits for the paint.
      useLayoutEffect(() => void Promise.resolve().then(() => (order.push("known"), change("de"))), []);
      return <p>{t("account.appearance", "Appearance")}</p>;
    }
    const at = document.body.appendChild(document.createElement("div"));
    const root = createRoot(at);
    try {
      root.render(
        <QueryClientProvider client={queryClient}>
          <I18nProvider initial={await load("en")}>
            <Page />
          </I18nProvider>
        </QueryClientProvider>,
      );
      await vi.waitFor(() => expect(at).toHaveTextContent("Darstellung"));
      expect(order.slice(0, 2)).toEqual(["known", "effects"]);
    } finally {
      root.unmount();
      at.remove();
      acting.IS_REACT_ACT_ENVIRONMENT = before;
    }
  });

  it("loads the page's data again in the new language", async () => {
    signedIn();
    on("PATCH", "me", ({ body }: { body: Parameters<typeof me>[0] }) => {
      on("GET", "auth/session", whoAmI(body));
      return me(body);
    });
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("combobox", { name: "Language" }));
    const before = requests("GET", "me/memberships").length;
    await user.click(await screen.findByRole("option", { name: "简体中文" }));
    await waitFor(() => expect(requests("GET", "me/memberships").length).toBeGreaterThan(before));
    await waitFor(() => expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent("外观"));
  });

  it("follows the browser when the person leaves it automatic", async () => {
    signedIn();
    const languages = vi.spyOn(navigator, "languages", "get").mockReturnValue(["en-US"]);
    await renderApp(PATH);
    await screen.findByRole("heading", { name: "Appearance", level: 1 });
    languages.mockReturnValue(["de-AT", "en"]);
    window.dispatchEvent(new Event("languagechange"));
    expect(await screen.findByRole("heading", { name: "Darstellung", level: 1 })).toBeInTheDocument();
  });

  it("ends in the language the browser changed to last", async () => {
    signedIn();
    const languages = vi.spyOn(navigator, "languages", "get").mockReturnValue(["en-US"]);
    await renderApp(PATH);
    await screen.findByRole("heading", { name: "Appearance", level: 1 });
    languages.mockReturnValue(["de-DE"]);
    window.dispatchEvent(new Event("languagechange"));
    languages.mockReturnValue(["zh-CN"]);
    window.dispatchEvent(new Event("languagechange"));
    expect(await screen.findByRole("heading", { name: "外观", level: 1 })).toBeInTheDocument();
    expect(document.documentElement.lang).toBe("zh-CN");
  });

  it("keeps a language the person chose when the browser's changes", async () => {
    signedIn({ session: whoAmI({ locale: "en" }) });
    const languages = vi.spyOn(navigator, "languages", "get").mockReturnValue(["en-US"]);
    await renderApp(PATH);
    await screen.findByRole("heading", { name: "Appearance", level: 1 });
    await waitFor(() => expect(window.localStorage.getItem("kaeso:locale")).toBe("en"));
    languages.mockReturnValue(["de-DE"]);
    window.dispatchEvent(new Event("languagechange"));
    await screen.findByRole("combobox", { name: "Language" });
    expect(screen.queryByRole("heading", { name: "Darstellung" })).not.toBeInTheDocument();
    expect(document.documentElement.lang).toBe("en");
  });
});
