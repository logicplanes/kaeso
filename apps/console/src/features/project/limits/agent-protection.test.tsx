import { screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import type { AgentProtectionSettings, AgentProtectionView } from "~/api/generated/types";
import { signedIn, without } from "~/test/fixtures";
import { limit, projectData, projectPath } from "~/test/fixtures/project";
import { methods } from "~/test/fixtures/public";
import { apiError, on, requests } from "~/test/network";
import { renderApp } from "~/test/render";
import { protectionProblem } from "./agent-protection";

const PROTECTION = "orgs/:org/projects/:project/agent-protection";

const RECOMMENDED: AgentProtectionSettings = {
  repeats: { action: "stop", after: 8 },
  errors: { action: "stop", after: 6 },
  stalls: { action: "alert", after: 8 },
  bursts: { action: "slow", per_minute: 60, factor: 5 },
  slow_seconds: 10,
};

const view = (overrides: Partial<AgentProtectionView> = {}): AgentProtectionView => ({
  repeats: { action: "off", after: 8 },
  errors: { action: "off", after: 6 },
  stalls: { action: "off", after: 8 },
  bursts: { action: "off", per_minute: 60, factor: 5 },
  slow_seconds: 10,
  on: false,
  recommended: RECOMMENDED,
  updated_at: null,
  revision: 0,
  ...overrides,
});

async function open(withLimits = true) {
  projectData(withLimits ? { limits: [limit()] } : { limits: [] });
  const app = await renderApp(projectPath("limits"));
  await app.user.click(await screen.findByRole("button", { name: "Agent protection" }));
  return { ...app, dialog: await screen.findByRole("dialog", { name: "Agent protection" }) };
}

describe("agent protection", () => {
  it("says what is wrong with numbers out of range", () => {
    expect(protectionProblem(RECOMMENDED)).toBeNull();
    expect(protectionProblem({ ...RECOMMENDED, errors: { action: "stop", after: 2 } })).toBe("Each rule trips after 3 to 1,000 requests in a row.");
    expect(protectionProblem({ ...RECOMMENDED, bursts: { action: "slow", per_minute: 9, factor: 5 } })).toBe("A burst is 10 to 100,000 requests a minute.");
    expect(protectionProblem({ ...RECOMMENDED, bursts: { action: "slow", per_minute: 60, factor: 1.5 } })).toBe(
      "A burst is 2 to 100 times the session's usual minute.",
    );
    expect(protectionProblem({ ...RECOMMENDED, slow_seconds: 61 })).toBe("Slowed requests wait 1 to 60 seconds.");
  });

  it("is one window while its settings load and after, with the focus on the first rule once it is there", async () => {
    signedIn();
    let answer = () => {};
    on("GET", PROTECTION, async () => {
      await new Promise<void>((resolve) => (answer = resolve));
      return view();
    });
    const { dialog } = await open(false);
    expect(await within(dialog).findByText("Loading agent protection")).toBeInTheDocument();
    answer();
    const first = await within(dialog).findByRole("combobox", { name: "Repeated steps: action" });
    expect(screen.getByRole("dialog", { name: "Agent protection" })).toBe(dialog);
    await waitFor(() => expect(first).toHaveFocus());
  });

  it("takes the recommended settings and saves them", async () => {
    signedIn();
    on("GET", PROTECTION, view());
    on("PATCH", PROTECTION, view({ ...RECOMMENDED, on: true, revision: 1 }));
    const { user, dialog } = await open(false);
    await user.click(within(dialog).getByRole("button", { name: "Use recommended" }));
    await user.click(within(dialog).getByRole("button", { name: "Save" }));
    await waitFor(() => expect(requests("PATCH", PROTECTION)).toHaveLength(1));
    expect(requests("PATCH", PROTECTION)[0]?.body).toEqual(RECOMMENDED);
    expect(await screen.findByText("Agent protection saved")).toBeInTheDocument();
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Agent protection" })).not.toBeInTheDocument());
  });

  it("changes each rule and number, and saves only numbers in range", async () => {
    signedIn();
    on("GET", PROTECTION, view());
    on("PATCH", PROTECTION, view({ revision: 1 }));
    const { user, dialog } = await open();
    const actions = ["Repeated steps", "Repeated errors", "Replies that add nothing", "Bursts"].map((rule) =>
      within(dialog).getByRole("combobox", { name: `${rule}: action` }),
    );
    expect(within(dialog).queryAllByRole("spinbutton"), "a rule that is off shows no numbers").toEqual([]);
    const choose = async (box: HTMLElement, option: string) => {
      await user.click(box);
      await user.click(await screen.findByRole("option", { name: new RegExp(`^${option}`) }));
    };
    await choose(actions[0] as HTMLElement, "Stop");
    await choose(actions[1] as HTMLElement, "Alert");
    await choose(actions[2] as HTMLElement, "Slow down");
    await choose(actions[3] as HTMLElement, "Stop");
    const afters = within(dialog).getAllByRole("spinbutton", { name: "After" });
    const set = async (box: HTMLElement, value: string) => {
      await user.clear(box);
      if (value) await user.type(box, value);
    };
    await set(afters[0] as HTMLElement, "2");
    const save = within(dialog).getByRole("button", { name: "Save" });
    expect(save).toHaveAttribute("aria-disabled", "true");
    await set(afters[0] as HTMLElement, "12");
    await set(afters[1] as HTMLElement, "4");
    await set(afters[2] as HTMLElement, "9");
    await set(within(dialog).getByRole("spinbutton", { name: "At least" }), "80");
    await set(within(dialog).getByRole("spinbutton", { name: "Times its usual" }), "4");
    await set(within(dialog).getByRole("spinbutton", { name: "A slowed session's requests wait" }), "");
    expect(save).toHaveAttribute("aria-disabled", "true");
    await set(within(dialog).getByRole("spinbutton", { name: "A slowed session's requests wait" }), "20");
    // Enter in a field saves, as the button does.
    await user.type(within(dialog).getByRole("spinbutton", { name: "A slowed session's requests wait" }), "{Enter}");
    await waitFor(() => expect(requests("PATCH", PROTECTION)).toHaveLength(1));
    expect(requests("PATCH", PROTECTION)[0]?.body).toEqual({
      repeats: { action: "stop", after: 12 },
      errors: { action: "alert", after: 4 },
      stalls: { action: "slow", after: 9 },
      bursts: { action: "stop", per_minute: 80, factor: 4 },
      slow_seconds: 20,
    });
  });

  it("offers alerts to webhooks alone where the install sends no email", async () => {
    signedIn();
    on("GET", "auth/methods", methods({ sends_email: false }));
    on("GET", PROTECTION, view());
    const { user, dialog } = await open();
    await user.click(within(dialog).getByRole("combobox", { name: "Bursts: action" }));
    expect(await screen.findByRole("option", { name: /^Alert.*To webhooks; this install sends no email/ })).toBeInTheDocument();
  });

  it("takes back a number that can't be saved when its rule is turned off, where nobody would see it", async () => {
    signedIn();
    on("GET", PROTECTION, view({ ...RECOMMENDED, on: true, revision: 3 }));
    on("PATCH", PROTECTION, view({ revision: 4 }));
    const { user, dialog } = await open();
    const choose = async (rule: string, option: string) => {
      await user.click(within(dialog).getByRole("combobox", { name: `${rule}: action` }));
      await user.click(await screen.findByRole("option", { name: new RegExp(`^${option}`) }));
    };
    const save = within(dialog).getByRole("button", { name: "Save" });
    const bursts = within(within(dialog).getByRole("group", { name: "Bursts" }));
    await user.clear(bursts.getByRole("spinbutton", { name: "At least" }));
    await user.type(bursts.getByRole("spinbutton", { name: "At least" }), "200000");
    expect(save).toHaveAttribute("aria-disabled", "true");
    await choose("Bursts", "Off");
    expect(bursts.queryByRole("spinbutton")).not.toBeInTheDocument();
    for (const rule of ["Repeated steps", "Repeated errors", "Replies that add nothing"]) await choose(rule, "Alert");
    expect(within(dialog).queryByRole("spinbutton", { name: "A slowed session's requests wait" })).not.toBeInTheDocument();
    await user.click(save);
    await waitFor(() => expect(requests("PATCH", PROTECTION)).toHaveLength(1));
    expect(requests("PATCH", PROTECTION)[0]?.body).toMatchObject({ bursts: { ...RECOMMENDED.bursts, action: "off" } });
  });

  it("shows the settings to someone who may not change them, with a way to close only", async () => {
    signedIn({ projectRights: without("limits.manage") });
    on("GET", PROTECTION, view({ ...RECOMMENDED, on: true, revision: 3 }));
    const { user, dialog } = await open();
    expect(within(dialog).queryByRole("button", { name: "Save" })).not.toBeInTheDocument();
    expect(within(dialog).queryByRole("button", { name: "Use recommended" })).not.toBeInTheDocument();
    const closes = within(dialog).getAllByRole("button", { name: "Close" });
    await user.click(closes[closes.length - 1] as HTMLElement);
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Agent protection" })).not.toBeInTheDocument());
  });

  it("says when the settings can't load", async () => {
    signedIn();
    on("GET", PROTECTION, apiError(500, "internal", "Something broke."));
    const { user, dialog } = await open();
    expect(await within(dialog).findByText("Agent protection couldn't load")).toBeInTheDocument();
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Agent protection" })).not.toBeInTheDocument());
  });
});
