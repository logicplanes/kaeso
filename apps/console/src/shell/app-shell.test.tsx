import { screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { ORG, signedIn } from "~/test/fixtures";
import { me } from "~/test/fixtures/instance-account";
import { on } from "~/test/network";
import { renderApp } from "~/test/render";

const PROFILE = "/settings/account/profile";

vi.hoisted(() => window.history.replaceState(null, "", "/settings/account/profile"));

describe("opening the console on a settings page", () => {
  it("shows the settings sidebar", async () => {
    signedIn();
    on("GET", "me", me());
    await renderApp(PROFILE);
    const nav = await screen.findByRole("navigation", { name: "Settings" });
    expect(await within(nav).findByRole("link", { name: "Profile" })).toHaveAttribute("aria-current", "page");
  });
});

describe("the bar of a narrow window", () => {
  const bar = () => {
    const found = document.querySelector<HTMLElement>("[data-phone-bar]");
    if (!found) throw new Error("the page has no phone bar");
    return within(found);
  };

  it("holds only the button that opens the navigation, without the wordmark", async () => {
    signedIn();
    await renderApp(`/orgs/${ORG}/projects`);
    await screen.findByRole("navigation", { name: "Console" });
    expect(bar().getByRole("button", { name: "Open navigation" })).toBeInTheDocument();
    expect(bar().queryByRole("link")).not.toBeInTheDocument();
    expect(bar().queryByRole("img")).not.toBeInTheDocument();
  });

  it("holds no wordmark on a settings page either", async () => {
    signedIn();
    on("GET", "me", me());
    await renderApp(PROFILE);
    await screen.findByRole("navigation", { name: "Settings" });
    expect(bar().getByRole("button", { name: "Open navigation" })).toBeInTheDocument();
    expect(bar().queryByRole("link")).not.toBeInTheDocument();
    expect(bar().queryByRole("img")).not.toBeInTheDocument();
  });
});
