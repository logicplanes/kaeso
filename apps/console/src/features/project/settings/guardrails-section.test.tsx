import { screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { ADMIN_ORG_RIGHTS, PROJECT, asAdmin, project, signedIn } from "~/test/fixtures";
import { hoverReason, notifications, paged } from "~/test/fixtures/org";
import { logSettings, projectData, projectPath } from "~/test/fixtures/project";
import { apiError, on, requests } from "~/test/network";
import { renderApp } from "~/test/render";
import type { GuardrailView, ProjectGuardrailView } from "~/api/generated/types";

const USED = "orgs/:org/projects/:project/guardrails";
const ALL = "orgs/:org/guardrails";
const SET = "orgs/:org/guardrails/projects";

const used = (over: Partial<ProjectGuardrailView> = {}): ProjectGuardrailView => ({
  id: "grd_pii",
  name: "PII check",
  phases: ["request"],
  on_error: "block",
  streams: "skip",
  timeout_ms: 2000,
  ...over,
});

const org = (over: Partial<GuardrailView> = {}): GuardrailView =>
  ({
    ...used(),
    kind: "http",
    url: "https://guardrail.example.com/check",
    rules: null,
    projects: [],
    created_by: { kind: "user", id: "usr_ada", name: "Ada Okafor" },
    created_at: "2026-11-01T10:00:00Z",
    updated_at: "2026-11-01T10:00:00Z",
    revision: 1,
    ...over,
  }) as GuardrailView;

function setUp(list: ProjectGuardrailView[], orgRights?: string[]) {
  if (orgRights) asAdmin(orgRights);
  else signedIn({ projects: [project()] });
  projectData();
  on("GET", "orgs/:org/projects/:project/logs/settings", logSettings());
  on("GET", "orgs/:org/projects/:project/response-cache", { enabled: false, ttl_seconds: 3600, org_allowed: true, available: true, effective: false });
  on("GET", USED, paged(list));
}

describe("project guardrails", () => {
  it("lists the project's guardrails in the order they run", async () => {
    setUp([used(), used({ id: "grd_out", name: "Output check", phases: ["reply"], on_error: "allow", streams: "hold" })]);
    await renderApp(projectPath("settings"));
    const list = await screen.findByRole("grid", { name: "Guardrails" });
    const pii = await within(list).findByRole("gridcell", { name: /PII check/ });
    expect(pii).toHaveTextContent("Requests");
    expect(pii).toHaveTextContent("Refuses requests when it fails");
    expect(pii).toHaveTextContent("1 of 2");
    const out = within(list).getByRole("gridcell", { name: /Output check/ });
    expect(out).toHaveTextContent("Replies, streams held");
    expect(out).toHaveTextContent("Lets requests through when it fails");
    expect(out).toHaveTextContent("2 of 2");
    expect(screen.getByText("Realtime sessions, transcriptions, voice changes and media inside requests pass unchecked.")).toBeInTheDocument();
  });

  it("says when the project uses none", async () => {
    setUp([]);
    await renderApp(projectPath("settings"));
    expect(await screen.findByText("No guardrails; requests go to models unchecked.")).toBeInTheDocument();
    expect(screen.queryByText("Realtime sessions, transcriptions, voice changes and media inside requests pass unchecked.")).not.toBeInTheDocument();
  });

  it("says when the project's guardrails couldn't load instead of claiming it has none", async () => {
    setUp([]);
    on("GET", USED, apiError(500, "internal_error", "Down."));
    await renderApp(projectPath("settings"));
    expect(await screen.findByText("The guardrails couldn't load")).toBeInTheDocument();
    expect(screen.queryByText("No guardrails; requests go to models unchecked.")).not.toBeInTheDocument();
  });

  it("is hidden from people who can't choose guardrails while the project has none", async () => {
    setUp(
      [],
      ADMIN_ORG_RIGHTS.filter((r) => r !== "guardrails.manage"),
    );
    await renderApp(projectPath("settings"));
    await screen.findByRole("switch", { name: "Response cache" });
    expect(requests("GET", USED)).toHaveLength(1);
    expect(screen.queryByRole("heading", { name: "Guardrails" })).not.toBeInTheDocument();
  });

  it("can't be changed by people without Manage guardrails", async () => {
    setUp(
      [used()],
      ADMIN_ORG_RIGHTS.filter((r) => r !== "guardrails.manage"),
    );
    await renderApp(projectPath("settings"));
    await screen.findByRole("grid", { name: "Guardrails" });
    expect(screen.queryByRole("button", { name: "Choose guardrails" })).not.toBeInTheDocument();
  });

  it("chooses the guardrails and their order", async () => {
    setUp([used(), used({ id: "grd_gone", name: "Deleted meanwhile" })]);
    on("GET", ALL, paged([org(), org({ id: "grd_out", name: "Output check", phases: ["reply"] }), org({ id: "grd_jb", name: "Jailbreak" })]));
    on("PUT", SET, paged([]));
    const { user } = await renderApp(projectPath("settings"));
    await screen.findByRole("grid", { name: "Guardrails" });
    await user.click(screen.getByRole("button", { name: "Choose guardrails" }));
    const dialog = await screen.findByRole("dialog", { name: "Choose guardrails" });
    expect(await within(dialog).findByRole("checkbox", { name: /PII check/ })).toBeChecked();
    expect(within(dialog).getByRole("button", { name: "Move PII check up" })).toBeDisabled();
    expect(within(dialog).queryByRole("checkbox", { name: /Deleted meanwhile/ })).not.toBeInTheDocument();
    await user.click(within(dialog).getByRole("checkbox", { name: /Output check/ }));
    await user.click(within(dialog).getByRole("checkbox", { name: /Jailbreak/ }));
    await user.click(within(dialog).getByRole("button", { name: "Move Jailbreak up" }));
    await user.click(within(dialog).getByRole("button", { name: "Move PII check down" }));
    await user.click(within(dialog).getByRole("checkbox", { name: /Output check/ }));
    await user.click(within(dialog).getByRole("button", { name: "Save" }));
    expect(await notifications().findByText("Guardrails saved")).toBeInTheDocument();
    expect(requests("PUT", SET).map((r) => r.body)).toEqual([{ project: PROJECT, guardrails: ["grd_jb", "grd_pii"] }]);
    expect(screen.queryByRole("dialog", { name: "Choose guardrails" })).not.toBeInTheDocument();
  });

  it("never saves before the organization's guardrails are there, which would take every one off the project", async () => {
    setUp([used()]);
    let failing = true;
    on("GET", ALL, () => (failing ? apiError(500, "internal", "The gateway failed.") : paged([org()])));
    on("PUT", SET, paged([]));
    const { user } = await renderApp(projectPath("settings"));
    await screen.findByRole("grid", { name: "Guardrails" });
    await user.click(screen.getByRole("button", { name: "Choose guardrails" }));
    const dialog = await screen.findByRole("dialog", { name: "Choose guardrails" });
    expect(await within(dialog).findByText("The guardrails couldn't load")).toBeInTheDocument();
    await hoverReason(user, within(dialog).getByRole("button", { name: "Save" }), "The guardrails haven't loaded yet");
    await user.keyboard("{Meta>}{Enter}{/Meta}");
    expect(requests("PUT", SET)).toEqual([]);
    failing = false;
    await user.click(within(dialog).getByRole("button", { name: "Try again" }));
    expect(await within(dialog).findByRole("checkbox", { name: /PII check/ })).toBeChecked();
    await user.click(within(dialog).getByRole("button", { name: "Save" }));
    await waitFor(() => expect(requests("PUT", SET).map((r) => r.body)).toEqual([{ project: PROJECT, guardrails: ["grd_pii"] }]));
  });

  it("has its list there with the page, so the dialog opens on it", async () => {
    setUp([used()]);
    on("GET", ALL, paged([org()]));
    const { user } = await renderApp(projectPath("settings"));
    await screen.findByRole("grid", { name: "Guardrails" });
    await waitFor(() => expect(requests("GET", ALL)).toHaveLength(1));
    await user.click(screen.getByRole("button", { name: "Choose guardrails" }));
    const dialog = screen.getByRole("dialog", { name: "Choose guardrails" });
    expect(within(dialog).getByRole("checkbox", { name: /PII check/ })).toBeChecked();
  });

  it("hands the keyboard from the empty row's button to the heading's once the first are chosen", async () => {
    setUp([]);
    let current: ReturnType<typeof used>[] = [];
    on("GET", USED, () => paged(current));
    on("GET", ALL, paged([org()]));
    on("PUT", SET, () => paged((current = [used()])));
    const { user } = await renderApp(projectPath("settings"));
    expect(await screen.findByText("No guardrails; requests go to models unchecked.")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Choose guardrails" }));
    const dialog = await screen.findByRole("dialog", { name: "Choose guardrails" });
    await user.click(await within(dialog).findByRole("checkbox", { name: /PII check/ }));
    await user.click(within(dialog).getByRole("button", { name: "Save" }));
    await screen.findByRole("grid", { name: "Guardrails" });
    await waitFor(() => expect(screen.getByRole("button", { name: "Choose guardrails" })).toHaveFocus());
  });

  it("hands the keyboard from the heading's button to the empty row's once the last is left out", async () => {
    setUp([]);
    let current = [used()];
    on("GET", USED, () => paged(current));
    on("GET", ALL, paged([org()]));
    on("PUT", SET, () => paged((current = [])));
    const { user } = await renderApp(projectPath("settings"));
    await screen.findByRole("grid", { name: "Guardrails" });
    await user.click(screen.getByRole("button", { name: "Choose guardrails" }));
    const dialog = await screen.findByRole("dialog", { name: "Choose guardrails" });
    await user.click(await within(dialog).findByRole("checkbox", { name: /PII check/ }));
    await user.click(within(dialog).getByRole("button", { name: "Save" }));
    await screen.findByText("No guardrails; requests go to models unchecked.");
    await waitFor(() => expect(screen.getByRole("button", { name: "Choose guardrails" })).toHaveFocus());
  });

  it("points to the organization's settings when it has no guardrails", async () => {
    setUp([]);
    on("GET", ALL, paged([]));
    const { user } = await renderApp(projectPath("settings"));
    await screen.findByText("No guardrails; requests go to models unchecked.");
    await user.click(screen.getByRole("button", { name: "Choose guardrails" }));
    const dialog = await screen.findByRole("dialog", { name: "Choose guardrails" });
    expect(await within(dialog).findByText("Add one under Settings › Northwind Labs › Guardrails first.")).toBeInTheDocument();
    await user.click(within(dialog).getByRole("button", { name: "Cancel" }));
    expect(screen.queryByRole("dialog", { name: "Choose guardrails" })).not.toBeInTheDocument();
  });
});
