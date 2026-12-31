import { screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { ORG, OTHER_PROJECT, PROJECT, org, project, signedIn, without } from "~/test/fixtures";
import { hoverReason, notifications } from "~/test/fixtures/org";
import { logSettings, projectData, projectPath } from "~/test/fixtures/project";
import { apiError, on, requests } from "~/test/network";
import { renderApp } from "~/test/render";

const PROJECT_URL = "orgs/:org/projects/:project";
const LOG_SETTINGS = "orgs/:org/projects/:project/logs/settings";
const KEY_POLICY = "orgs/:org/projects/:project/key-policy";

function setUp({
  rights,
  view = project(),
  settings = logSettings(),
}: { rights?: string[]; view?: ReturnType<typeof project>; settings?: ReturnType<typeof logSettings> } = {}) {
  signedIn({ ...(rights ? { projectRights: rights } : {}), projects: [view, project({ id: OTHER_PROJECT, name: "Support triage" })] });
  projectData();
  on("GET", LOG_SETTINGS, settings);
}

// The name's Save comes first on the page, the key lifetime's second.
const saveName = () => screen.getByRole("button", { name: "Save project name" });
const saveLifetime = () => screen.getByRole("button", { name: "Save key lifetime" });

describe("project settings", () => {
  it.each([
    ["everyone who may change them", undefined, ["API keys", "Content logging", "Requests"]],
    ["someone who may only see the project", ["project.view"], ["Content logging", "Requests"]],
  ])("hold the place of the rows that come for %s", async (_, rights, sections) => {
    setUp(rights ? { rights } : {});
    on("GET", "orgs/:org/projects/:project/response-cache", () => new Promise(() => {}));
    await renderApp(projectPath("settings"));
    await screen.findByRole("heading", { name: "Settings", level: 1 });
    await waitFor(() => expect(screen.getAllByRole("heading", { level: 2 }).map((h) => h.textContent)).toEqual(expect.arrayContaining(sections)));
    expect(screen.queryByRole("heading", { level: 2, name: "API keys" }) !== null).toBe(!rights);
    expect(screen.queryByRole("textbox")).not.toBeInTheDocument();
  });

  it("open also when the organization's projects can't be loaded", async () => {
    setUp();
    on("GET", "orgs/:org/projects", () => apiError(500, "internal", "The gateway hit an error."));
    await renderApp(projectPath("settings"));
    expect(await screen.findByRole("textbox", { name: "Project name" })).toHaveValue("Checkout assistant");
  });

  it("shows the project's name, id and creation date", async () => {
    setUp();
    await renderApp(projectPath("settings"));

    expect(await screen.findByRole("textbox", { name: "Project name" })).toHaveValue("Checkout assistant");
    expect(screen.getByText(PROJECT)).toBeInTheDocument();
    expect(screen.getByText("15 Oct 2026")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Upload" })).toBeInTheDocument();
  });

  it("shows a project without a picture in a colour of the palette and its first letter", async () => {
    setUp();
    await renderApp(projectPath("settings"));

    await screen.findByRole("button", { name: "Upload" });
    const picture = () => document.querySelector<HTMLElement>(".size-32[aria-hidden]");
    await waitFor(() => expect(picture()?.style.backgroundColor).toMatch(/^var\(--k-swatch-\d+\)$/));
    expect(picture()).toHaveTextContent(/^C$/);
  });

  it("centres its title and its settings in one column beside the sidebar, the way every settings page does", async () => {
    setUp();
    await renderApp(projectPath("settings"));

    const column = (await screen.findByRole("textbox", { name: "Project name" })).closest("[data-frame-body] > div");
    expect(column).toHaveClass("w-full", "px-gutter", "settings-column");
    expect(column).toContainElement(within(screen.getByRole("main")).getByRole("heading", { level: 1, name: "Settings" }));
    expect(document.title).toBe("Settings · Checkout assistant · Kaeso");
  });

  it("renames the project with the trimmed name on Enter", async () => {
    setUp();
    on("PATCH", PROJECT_URL, ({ body }: { body: { name: string } }) => project({ name: body.name }));
    const { user } = await renderApp(projectPath("settings"));

    const input = await screen.findByRole("textbox", { name: "Project name" });
    await user.clear(input);
    await user.type(input, "  Checkout bot  {Enter}");
    expect(await notifications().findByText("Project renamed")).toBeInTheDocument();
    expect(requests("PATCH", PROJECT_URL).map((r) => r.body)).toEqual([{ name: "Checkout bot" }]);
  });

  it("reloads the project and the project list after a rename, not the project's other data", async () => {
    setUp();
    on("PATCH", PROJECT_URL, ({ body }: { body: { name: string } }) => project({ name: body.name }));
    const { user } = await renderApp(projectPath("settings"));

    const input = await screen.findByRole("textbox", { name: "Project name" });
    await screen.findByRole("switch", { name: "Log request content" });
    const before = {
      view: requests("GET", PROJECT_URL).length,
      list: requests("GET", "orgs/:org/projects").length,
      logging: requests("GET", LOG_SETTINGS).length,
    };
    await user.clear(input);
    await user.type(input, "Checkout bot{Enter}");
    expect(await notifications().findByText("Project renamed")).toBeInTheDocument();
    await waitFor(() => expect(requests("GET", PROJECT_URL).length).toBeGreaterThan(before.view));
    await waitFor(() => expect(requests("GET", "orgs/:org/projects").length).toBeGreaterThan(before.list));
    expect(requests("GET", LOG_SETTINGS)).toHaveLength(before.logging);
  });

  it("saves the name only with Save or Enter, and shows Save with a change", async () => {
    setUp();
    on("PATCH", PROJECT_URL, ({ body }: { body: { name: string } }) => project({ name: body.name }));
    const { user } = await renderApp(projectPath("settings"));

    const input = await screen.findByRole("textbox", { name: "Project name" });
    expect(screen.queryByRole("button", { name: /^Save/ })).not.toBeInTheDocument();
    await user.clear(input);
    await user.tab();
    await hoverReason(user, saveName(), "Enter a name");
    await user.type(input, "Checkout bot");
    await user.click(document.body);
    expect(requests("PATCH", PROJECT_URL)).toHaveLength(0);
    await user.click(saveName());
    expect(await notifications().findByText("Project renamed")).toBeInTheDocument();
    expect(requests("PATCH", PROJECT_URL).map((r) => r.body)).toEqual([{ name: "Checkout bot" }]);
  });

  it("shows the API's message under the name and keeps the typed name when the rename is refused", async () => {
    setUp();
    on("PATCH", PROJECT_URL, apiError(422, "invalid_request", "That name is taken.", { param: "name" }));
    const { user } = await renderApp(projectPath("settings"));

    const input = await screen.findByRole("textbox", { name: "Project name" });
    await user.clear(input);
    await user.type(input, "Support triage");
    await user.click(saveName());
    expect((await notifications().findAllByText("That name is taken.")).length).toBeGreaterThan(0);
    expect(input).toHaveValue("Support triage");
    expect(input).toHaveAccessibleDescription("That name is taken.");
    expect(input).toHaveAttribute("aria-invalid", "true");
    await user.type(input, "s");
    expect(input).not.toHaveAttribute("aria-invalid");
    expect(input).not.toHaveAccessibleDescription("That name is taken.");
  });

  it("sends one rename when Enter is followed by leaving the field", async () => {
    setUp();
    let answer: (view: unknown) => void = () => {};
    on("PATCH", PROJECT_URL, () => new Promise((resolve) => (answer = resolve)));
    const { user } = await renderApp(projectPath("settings"));

    const input = await screen.findByRole("textbox", { name: "Project name" });
    await user.clear(input);
    await user.type(input, "Checkout bot{Enter}");
    await user.tab();
    answer(project({ name: "Checkout bot" }));
    expect(await notifications().findByText("Project renamed")).toBeInTheDocument();
    expect(requests("PATCH", PROJECT_URL)).toHaveLength(1);
  });

  it("sets how many times the project's requests try their model again", async () => {
    setUp();
    on("PATCH", PROJECT_URL, ({ body }: { body: { retries?: number } }) => project({ retries: body.retries ?? 0 }));
    const { user } = await renderApp(projectPath("settings"));
    const tries = await screen.findByRole("combobox", { name: "Retries" });
    expect(tries).toHaveTextContent("Never");
    await user.click(tries);
    expect((await screen.findAllByRole("option")).map((o) => o.textContent)).toEqual(["Never", "Once", "Twice", "3 times"]);
    await user.click(screen.getByRole("option", { name: "3 times" }));
    expect(await notifications().findByText("Tries again: 3 times")).toBeInTheDocument();
    expect(requests("PATCH", PROJECT_URL).map((r) => r.body)).toEqual([{ retries: 3 }]);
  });

  it("shows the project's retries without letting someone change them who may not edit the project", async () => {
    setUp({ rights: without("project.update"), view: project({ retries: 1 }) });
    await renderApp(projectPath("settings"));
    const tries = await screen.findByRole("combobox", { name: "Retries" });
    expect(tries).toHaveTextContent("Once");
    expect(tries).toBeDisabled();
    expect(tries.closest("[role=group] > *")).toHaveTextContent(/After a dropped connection, a 5xx or an overload\.You need Edit project; ask .+ for it\./);
  });

  it("locks the name and picture without Edit project and hides the sections that need other rights", async () => {
    setUp({ rights: without("project.update", "security.key_policy.project.manage", "project.archive", "logs.content.manage") });
    const { user } = await renderApp(projectPath("settings"));

    const input = await screen.findByRole("textbox", { name: "Project name" });
    expect(input).toBeDisabled();
    expect(screen.queryByRole("button", { name: /^Save/ })).not.toBeInTheDocument();
    const upload = screen.getByRole("button", { name: "Upload" });
    expect(upload).toHaveAttribute("aria-disabled", "true");
    await hoverReason(user, upload, /You need Edit project/);
    expect(screen.queryByText("Use the organization's key lifetime")).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Archive project" })).not.toBeInTheDocument();
    const logging = await screen.findByRole("switch", { name: "Log request content" });
    expect(logging).toHaveAttribute("aria-disabled", "true");
    await hoverReason(user, logging, /^You need Switch content logging; ask .+ for it\.$/);
  });

  it("keeps the name and picture of an archived project", async () => {
    setUp({ view: project({ archived_at: "2026-10-15T12:00:00Z", avatar_url: "/avatars/project.webp" }) });
    const { user } = await renderApp(projectPath("settings"));

    expect(await screen.findByRole("textbox", { name: "Project name" })).toBeDisabled();

    const replace = await screen.findByRole("button", { name: "Replace" });
    expect(replace).toHaveAttribute("aria-disabled", "true");
    await hoverReason(user, replace, "An archived project can't change");
    expect(screen.queryByRole("button", { name: "Remove" })).not.toBeInTheDocument();
  });

  it("says when an archived project was archived instead of offering to archive it again", async () => {
    setUp({ view: project({ archived_at: "2026-10-19T12:00:00Z" }) });
    await renderApp(projectPath("settings"));

    expect(await screen.findByText("Its keys and service accounts went with it; history is kept.")).toBeInTheDocument();
    expect(screen.getByText("19 Oct 2026")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Archive project" })).not.toBeInTheDocument();
    expect(await screen.findByRole("switch", { name: "Use the organization's key lifetime" })).toHaveAttribute("aria-disabled", "true");
    expect(await screen.findByRole("switch", { name: "Log request content" })).toHaveAttribute("aria-disabled", "true");
  });

  it("keeps an archived project's own key lifetime as it is", async () => {
    setUp({ view: project({ archived_at: "2026-10-19T12:00:00Z", max_key_lifetime_days: 30 }) });
    await renderApp(projectPath("settings"));

    const days = await screen.findByRole("spinbutton", { name: "Maximum key lifetime" });
    expect(days).toBeDisabled();
    expect(days.closest<HTMLElement>("[role=group] > *")).toHaveTextContent("An archived project can't change");
  });

  it("removes the picture", async () => {
    setUp({ view: project({ avatar_url: "/avatars/project.webp" }) });
    on("DELETE", "orgs/:org/projects/:project/avatar", project());
    const { user } = await renderApp(projectPath("settings"));

    await user.click(await screen.findByRole("button", { name: "Remove" }));
    expect(await notifications().findByText("Picture removed")).toBeInTheDocument();
    expect(requests("DELETE", "orgs/:org/projects/:project/avatar")).toHaveLength(1);
  });

  it("uploads a new picture", async () => {
    setUp();
    on("PUT", "orgs/:org/projects/:project/avatar", project({ avatar_url: "/avatars/project.webp" }));
    vi.stubGlobal(
      "createImageBitmap",
      vi.fn(async () => ({ width: 300, height: 300, close: vi.fn() })),
    );
    const context = vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue({ drawImage: vi.fn(), imageSmoothingQuality: "low" } as never);
    const blob = vi
      .spyOn(HTMLCanvasElement.prototype, "toBlob")
      .mockImplementation((done: BlobCallback) => done(new Blob([new Uint8Array([7])], { type: "image/webp" })));
    try {
      const { user, container } = await renderApp(projectPath("settings"));
      await screen.findByRole("button", { name: "Upload" });
      const picker = container.ownerDocument.querySelector<HTMLInputElement>('input[type="file"]') as HTMLInputElement;
      await user.upload(picker, new File(["png"], "logo.png", { type: "image/png" }));
      expect(await notifications().findByText("Picture saved")).toBeInTheDocument();
      expect(requests("PUT", "orgs/:org/projects/:project/avatar").map((r) => r.body)).toEqual([{ content_type: "image/webp", data: btoa("\u0007") }]);
    } finally {
      context.mockRestore();
      blob.mockRestore();
      vi.unstubAllGlobals();
    }
  });
});

describe("key lifetime", () => {
  it("follows the organization's limit and sets one of the project's own", async () => {
    setUp();
    on("GET", "orgs/:org", org({ max_key_lifetime_days: 30 }));
    on("PUT", KEY_POLICY, ({ body }: { body: { max_key_lifetime_days: number | null } }) => body);
    const { user } = await renderApp(projectPath("settings"));

    expect(await screen.findByText("At most 30 days.")).toBeInTheDocument();
    const inherit = screen.getByRole("switch", { name: "Use the organization's key lifetime" });
    expect(inherit).toBeChecked();
    expect(screen.queryByRole("spinbutton", { name: "Maximum key lifetime" })).not.toBeInTheDocument();
    await user.click(inherit);
    expect(await notifications().findByText("Key lifetime saved")).toBeInTheDocument();
    expect(requests("PUT", KEY_POLICY).map((r) => r.body)).toEqual([{ max_key_lifetime_days: 30 }]);
  });

  it("saves a lifetime within the organization's limit", async () => {
    setUp({ view: project({ max_key_lifetime_days: 14 }) });
    on("GET", "orgs/:org", org({ max_key_lifetime_days: 30 }));
    on("PUT", KEY_POLICY, ({ body }: { body: { max_key_lifetime_days: number | null } }) => body);
    const { user } = await renderApp(projectPath("settings"));

    const days = await screen.findByRole("spinbutton", { name: "Maximum key lifetime" });
    expect(days).toHaveValue("14");
    expect(screen.queryByRole("button", { name: /^Save/ })).not.toBeInTheDocument();
    await user.clear(days);
    await user.type(days, "45");
    await hoverReason(user, saveLifetime(), "The organization allows at most 30 days.");
    await user.clear(days);
    await user.type(days, "0");
    await hoverReason(user, saveLifetime(), "Enter whole days, at least 1.");
    await user.clear(days);
    await user.type(days, "21");
    await user.click(saveLifetime());
    await waitFor(() => expect(requests("PUT", KEY_POLICY).map((r) => r.body)).toEqual([{ max_key_lifetime_days: 21 }]));

    await user.click(screen.getByRole("switch", { name: "Use the organization's key lifetime" }));
    await waitFor(() => expect(requests("PUT", KEY_POLICY).map((r) => r.body)).toContainEqual({ max_key_lifetime_days: null }));
  });

  it("asks for nothing where a name or a lifetime was only written another way", async () => {
    setUp({ view: project({ max_key_lifetime_days: 14 }) });
    const { user } = await renderApp(projectPath("settings"));
    const input = await screen.findByRole("textbox", { name: "Project name" });
    await user.type(input, "  {Enter}");
    await waitFor(() => expect(input).toHaveValue("Checkout assistant"));
    const days = await screen.findByRole("spinbutton", { name: "Maximum key lifetime" });
    await user.clear(days);
    await user.type(days, "014{Enter}");
    await waitFor(() => expect(days).toHaveValue("14"));
    expect([...requests("PATCH", PROJECT_URL), ...requests("PUT", KEY_POLICY)]).toEqual([]);
  });

  it("starts at 90 days when the organization sets no limit", async () => {
    setUp();
    on("PUT", KEY_POLICY, ({ body }: { body: { max_key_lifetime_days: number | null } }) => body);
    const { user } = await renderApp(projectPath("settings"));

    expect(await screen.findByText("The organization sets no limit.")).toBeInTheDocument();
    await user.click(screen.getByRole("switch", { name: "Use the organization's key lifetime" }));
    await waitFor(() => expect(requests("PUT", KEY_POLICY).map((r) => r.body)).toEqual([{ max_key_lifetime_days: 90 }]));
  });
});

describe("content logging", () => {
  it("turns content logging off and on", async () => {
    setUp();
    on("PATCH", LOG_SETTINGS, ({ body }: { body: { content_logging: boolean } }) =>
      logSettings({ content_logging: body.content_logging, effective_content_logging: body.content_logging }),
    );
    const { user } = await renderApp(projectPath("settings"));

    const toggle = await screen.findByRole("switch", { name: "Log request content" });
    await waitFor(() => expect(toggle).toBeChecked());
    expect(screen.getByText("Bodies are kept for the organization's content retention.")).toBeInTheDocument();
    await user.click(toggle);
    expect(await notifications().findByText("Content logging turned off")).toBeInTheDocument();
    expect(requests("PATCH", LOG_SETTINGS).map((r) => r.body)).toEqual([{ content_logging: false }]);
  });

  it("turns content logging on", async () => {
    setUp({ settings: logSettings({ content_logging: false, effective_content_logging: false }) });
    on("PATCH", LOG_SETTINGS, logSettings());
    const { user } = await renderApp(projectPath("settings"));

    expect(await screen.findByText("Only metadata is kept: timing, tokens, cost and errors.")).toBeInTheDocument();
    await user.click(screen.getByRole("switch", { name: "Log request content" }));
    expect(await notifications().findByText("Content logging turned on")).toBeInTheDocument();
  });

  it("can't be turned on when the organization turned it off", async () => {
    setUp({ settings: logSettings({ content_logging: true, effective_content_logging: false }) });
    await renderApp(projectPath("settings"));

    expect(await screen.findByText("Off for the organization; it can't be turned on here.")).toBeInTheDocument();
    expect(screen.getByRole("switch", { name: "Log request content" })).toHaveAttribute("aria-disabled", "true");
  });
});

describe("kept media", () => {
  it("turns keeping media on and off", async () => {
    setUp();
    let current = logSettings();
    on("GET", LOG_SETTINGS, () => current);
    on(
      "PATCH",
      LOG_SETTINGS,
      ({ body }: { body: { keep_media: boolean } }) => (current = logSettings({ keep_media: body.keep_media, effective_keep_media: body.keep_media })),
    );
    const { user } = await renderApp(projectPath("settings"));

    const toggle = await screen.findByRole("switch", { name: "Keep media" });
    expect(await screen.findByText("Media is logged as its type and size only.")).toBeInTheDocument();
    expect(toggle).not.toBeChecked();
    await user.click(toggle);
    expect(await notifications().findByText("Media is kept from now on")).toBeInTheDocument();
    await waitFor(() => expect(screen.getByRole("switch", { name: "Keep media" })).toBeChecked());
    await user.click(screen.getByRole("switch", { name: "Keep media" }));
    expect(await notifications().findByText("Media is no longer kept")).toBeInTheDocument();
    expect(requests("PATCH", LOG_SETTINGS).map((r) => r.body)).toEqual([{ keep_media: true }, { keep_media: false }]);
  });

  it("says that media is kept with the bodies", async () => {
    setUp({ settings: logSettings({ keep_media: true, effective_keep_media: true }) });
    await renderApp(projectPath("settings"));
    expect(await screen.findByText("Images, audio and files are kept with the bodies.")).toBeInTheDocument();
    expect(screen.getByRole("switch", { name: "Keep media" })).toBeChecked();
  });

  it("can't be turned on where the organization keeps none", async () => {
    setUp({ settings: logSettings({ keep_media: true, effective_keep_media: false }) });
    await renderApp(projectPath("settings"));
    expect(await screen.findByText("Off for the organization; it can't be turned on here.")).toBeInTheDocument();
    expect(screen.getByRole("switch", { name: "Keep media" })).toHaveAttribute("aria-disabled", "true");
  });

  it("waits for content logging", async () => {
    setUp({ settings: logSettings({ content_logging: false, effective_content_logging: false, keep_media: true }) });
    await renderApp(projectPath("settings"));
    expect(await screen.findByText("Media is kept only where request content is logged.")).toBeInTheDocument();
    expect(screen.getByRole("switch", { name: "Keep media" })).toHaveAttribute("aria-disabled", "true");
  });
});

describe("archiving the project", () => {
  it("archives the project once its name is typed", async () => {
    setUp();
    on("POST", "orgs/:org/projects/:project/archive", project({ archived_at: "2026-10-15T12:00:00Z" }));
    const { user, router } = await renderApp(projectPath("settings"));

    await user.click(await screen.findByRole("button", { name: "Archive project" }));
    const dialog = await screen.findByRole("alertdialog", { name: "Archive project?" });
    expect(dialog).toHaveTextContent("The keys of Checkout assistant stop at once, and their limits go.");
    await user.type(within(dialog).getByRole("textbox"), "Checkout assistant");
    await user.click(within(dialog).getByRole("button", { name: "Archive project" }));
    expect(await notifications().findByText("Checkout assistant archived")).toBeInTheDocument();
    expect(requests("POST", "orgs/:org/projects/:project/archive")).toHaveLength(1);
    await waitFor(() => expect(router.state.location.pathname).not.toBe(projectPath("settings")));
    expect(router.state.location.pathname.startsWith(`/orgs/${ORG}`)).toBe(true);
  });
});

describe("the project's allowed networks", () => {
  const PUT = "orgs/:org/projects/:project/allowed-networks";

  it("saves the project's list", async () => {
    setUp();
    on("GET", "me/address", { address: "203.0.113.7" });
    on("PUT", PUT, project({ allowed_networks: ["203.0.113.0/24"] }));
    const { user } = await renderApp(projectPath("settings"));
    expect(await screen.findByText("The organization's networks apply.")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Edit allowed networks" }));
    const field = screen.getByRole("textbox", { name: "Networks" });
    expect(field).toHaveAccessibleDescription("One network per line, inside the organization's list; empty leaves just that list.");
    await user.type(field, "203.0.113.0/24");
    await waitFor(() => expect(requests("GET", "me/address")).toHaveLength(1));
    await user.click(screen.getAllByRole("button", { name: "Save" }).at(-1) as HTMLElement);
    expect(await notifications().findByText("Allowed networks saved")).toBeInTheDocument();
    expect(requests("PUT", PUT).map((r) => r.body)).toEqual([{ allowed_networks: ["203.0.113.0/24"] }]);
  });

  it("asks before leaving out the person's own address and shows why the gateway refuses a list", async () => {
    setUp();
    on("GET", "me/address", { address: "2001:db8::7" });
    on("PUT", PUT, apiError(400, "invalid_request", "`198.51.100.0/24` is outside the organization's allowed networks.", { param: "allowed_networks" }));
    const { user } = await renderApp(projectPath("settings"));
    await user.click(await screen.findByRole("button", { name: "Edit allowed networks" }));
    await user.type(screen.getByRole("textbox", { name: "Networks" }), "198.51.100.0/24");
    await waitFor(() => expect(requests("GET", "me/address")).toHaveLength(1));
    await user.click(screen.getAllByRole("button", { name: "Save" }).at(-1) as HTMLElement);
    const dialog = await screen.findByRole("alertdialog", { name: "Save a list without your address?" });
    expect(dialog).toHaveTextContent("Your address 2001:db8::7 isn't in this list, so API keys you use from here stop working.");
    await user.click(within(dialog).getByRole("button", { name: "Save anyway" }));
    const field = screen.getByRole("textbox", { name: "Networks" });
    await waitFor(() =>
      expect(field).toHaveAccessibleDescription(expect.stringMatching(/198\.51\.100\.0\/24\s+is outside the organization's allowed networks\./)),
    );
    expect(field).toHaveValue("198.51.100.0/24");
  });

  it("hides the list without the right to set it", async () => {
    setUp({ rights: ["project.view"], view: project({ allowed_networks: ["203.0.113.0/24"] }) });
    await renderApp(projectPath("settings"));
    expect(await screen.findByText(PROJECT)).toBeInTheDocument();
    expect(screen.queryByText("Allowed networks")).not.toBeInTheDocument();
  });
});
