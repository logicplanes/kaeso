import { act, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { sessionQuery } from "~/auth/session-queries";
import { queryClient } from "~/query";
import { signedIn, whoAmI } from "~/test/fixtures";
import { me } from "~/test/fixtures/instance-account";
import { methods } from "~/test/fixtures/public";
import { applyLanguage } from "~/test/language";
import { on } from "~/test/network";
import { renderApp } from "~/test/render";

afterEach(() => applyLanguage("en"));

it("follows a language the person has chosen on another device meanwhile", async () => {
  signedIn();
  on("GET", "me", me());
  on("GET", "auth/methods", methods());
  await renderApp("/settings/account/profile");
  expect(await screen.findByRole("heading", { level: 1, name: "Profile" })).toBeInTheDocument();
  const elsewhere = whoAmI({ locale: "de" });
  on("GET", "auth/session", elsewhere);
  act(() => void queryClient.setQueryData(sessionQuery.queryKey, elsewhere));
  // Every text of a language comes with it.
  expect(await screen.findByRole("heading", { level: 1, name: "Profil" }, { timeout: 12_000 })).toBeInTheDocument();
}, 15_000);

it("has nothing to show again before the console is drawn", async () => {
  vi.resetModules();
  const { missing, showAgain } = await import("./index");
  await expect(showAgain()).resolves.toBeUndefined();
  expect(missing()).toBe(false);
});
