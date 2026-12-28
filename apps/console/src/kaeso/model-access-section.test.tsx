import { screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { ALL_PROJECT_RIGHTS, USER, project, signedIn } from "~/test/fixtures";
import { notifications } from "~/test/fixtures/org";
import { access, apiKey, catalogueModel, memberRights, projectData, projectMember, projectPath, serviceAccount } from "~/test/fixtures/project";
import { model } from "~/test/fixtures/shell";
import { apiError, on, requests } from "~/test/network";
import { renderApp } from "~/test/render";

const sonnet = catalogueModel({ effective: { ...catalogueModel().effective, display_name: "Sonnet 4.5" } });

const MEMBER = "orgs/:org/projects/:project/members/:user";
const MODELS = [sonnet, model()];
const haiku = catalogueModel({ id: "cm_haiku", effective: { ...catalogueModel().effective, display_name: "Haiku 4.5" } });

async function memberSheet(memberAccess = access({ effective: ["cm_sonnet", "cm_gpt"] }), rights: readonly string[] = ALL_PROJECT_RIGHTS) {
  signedIn({ projectRights: rights });
  projectData({ members: [projectMember()], models: MODELS });
  on("GET", MEMBER, projectMember());
  on("GET", `${MEMBER}/rights`, memberRights(["project.view"]));
  on("GET", `${MEMBER}/models`, memberAccess);
  const view = await renderApp(projectPath("members?member=usr_grace"));
  const sheet = await screen.findByRole("dialog", { name: "Grace Hopper" });
  await within(sheet).findByRole("heading", { name: "Models" });
  return { ...view, sheet };
}

describe("ModelAccessSection", () => {
  it("says how many catalogue models a member may call", async () => {
    const { sheet } = await memberSheet();
    expect(await within(sheet).findByText("Every model in the catalogue: 2 models.")).toBeInTheDocument();
  });

  it("names the models a member is narrowed to", async () => {
    const { sheet } = await memberSheet(access({ all: false, models: ["cm_sonnet", "cm_retired"], effective: ["cm_sonnet"] }));
    expect(await within(sheet).findByText("Sonnet 4.5, cm_retired")).toBeInTheDocument();
  });

  it("says when a member may call no model", async () => {
    const { sheet } = await memberSheet(access({ all: false, models: [], effective: [] }));
    expect(await within(sheet).findByText("None")).toBeInTheDocument();
  });

  it("doesn't give every model to someone whose list lost its last one, unless every model is pressed", async () => {
    on("PATCH", `${MEMBER}/models`, access({ all: true, models: [], effective: ["cm_sonnet", "cm_gpt"] }));
    const { user, sheet } = await memberSheet(access({ all: false, models: [], effective: [] }));
    await within(sheet).findByText("None");
    await user.click(within(sheet).getByRole("button", { name: "Edit" }));
    const picker = within(sheet).getByRole("button", { description: "Models" });
    expect(picker).toHaveTextContent("No model");
    await user.click(within(sheet).getByRole("button", { name: "Save" }));
    expect(requests("PATCH", `${MEMBER}/models`)).toHaveLength(0);
    await user.click(picker);
    const all = await screen.findByRole("option", { name: "Every model in the catalogue" });
    expect(all).toHaveAttribute("aria-selected", "false");
    await user.click(all);
    await user.keyboard("{Escape}");
    await user.click(within(sheet).getByRole("button", { name: "Save" }));
    await waitFor(() => expect(requests("PATCH", `${MEMBER}/models`).map((r) => r.body)).toEqual([{ all: true }]));
  });

  it("narrows a member to chosen models", async () => {
    on("PATCH", `${MEMBER}/models`, access({ all: false, models: ["cm_gpt"], effective: ["cm_gpt"] }));
    const { user, sheet } = await memberSheet();

    await within(sheet).findByText("Every model in the catalogue: 2 models.");
    await user.click(within(sheet).getByRole("button", { name: "Edit" }));
    expect(within(sheet).getByText("Their keys' model lists are narrowed to match.")).toBeInTheDocument();
    const picker = within(sheet).getByRole("button", { description: "Models" });
    expect(picker).toHaveTextContent("Every model in the catalogue");
    await user.click(picker);
    await user.click(await screen.findByRole("option", { name: /GPT-5 mini/ }));
    await user.keyboard("{Escape}");
    await user.click(within(sheet).getByRole("button", { name: "Save" }));

    expect(await notifications().findByText("Models saved")).toBeInTheDocument();
    expect(requests("PATCH", `${MEMBER}/models`).map((r) => r.body)).toEqual([{ models: ["cm_gpt"] }]);
    await waitFor(() => expect(within(sheet).queryByRole("button", { description: "Models" })).not.toBeInTheDocument());
  });

  it("asks before Escape loses the models being chosen", async () => {
    const { user, sheet } = await memberSheet();
    await within(sheet).findByText("Every model in the catalogue: 2 models.");
    await user.click(within(sheet).getByRole("button", { name: "Edit" }));
    await user.click(within(sheet).getByRole("button", { description: "Models" }));
    await user.click(await screen.findByRole("option", { name: /GPT-5 mini/ }));
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("option")).not.toBeInTheDocument());
    await user.click(within(sheet).getByRole("button", { name: "Close" }));
    const question = await screen.findByRole("alertdialog", { name: "Close without saving?" });
    await user.click(within(question).getByRole("button", { name: "Go back" }));
    await waitFor(() => expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument());
    expect(within(sheet).getByRole("button", { description: "Models" })).toHaveTextContent("GPT-5 mini");
  });

  it("opens every model again when the list is emptied", async () => {
    on("PATCH", `${MEMBER}/models`, access({ effective: ["cm_sonnet", "cm_gpt"] }));
    const { user, sheet } = await memberSheet(access({ all: false, models: ["cm_sonnet"], effective: ["cm_sonnet"] }));

    await within(sheet).findByText("Sonnet 4.5");
    await user.click(within(sheet).getByRole("button", { name: "Edit" }));
    await user.click(within(sheet).getByRole("button", { description: "Models" }));
    const chosen = await screen.findByRole("option", { name: /Sonnet 4.5/ });
    expect(chosen).toHaveAttribute("aria-selected", "true");
    await user.click(chosen);
    await user.keyboard("{Escape}");
    await user.click(within(sheet).getByRole("button", { name: "Save" }));
    await waitFor(() => expect(requests("PATCH", `${MEMBER}/models`).map((r) => r.body)).toEqual([{ all: true }]));
  });

  it("discards the edit on cancel and keeps it when saving fails", async () => {
    on("PATCH", `${MEMBER}/models`, apiError(422, "invalid_request", "That model isn't in the catalogue."));
    const { user, sheet } = await memberSheet();

    await within(sheet).findByText("Every model in the catalogue: 2 models.");
    await user.click(within(sheet).getByRole("button", { name: "Edit" }));
    const models = within(sheet).getByRole("heading", { name: "Models" }).closest("section") as HTMLElement;
    await user.click(within(models).getByRole("button", { name: "Cancel" }));
    expect(within(sheet).getByText("Every model in the catalogue: 2 models.")).toBeInTheDocument();
    await user.click(within(sheet).getByRole("button", { name: "Edit" }));
    await user.click(within(sheet).getByRole("button", { name: "Save" }));
    expect((await notifications().findAllByText("That model isn't in the catalogue.")).length).toBeGreaterThan(0);
    expect(within(sheet).getByRole("button", { description: "Models" })).toBeInTheDocument();
  });

  it("can't be edited without Manage limits", async () => {
    const { sheet } = await memberSheet(
      undefined,
      ALL_PROJECT_RIGHTS.filter((r) => r !== "limits.manage"),
    );
    expect(await within(sheet).findByText("Every model in the catalogue: 2 models.")).toBeInTheDocument();
    expect(within(sheet).queryByRole("button", { name: "Edit" })).not.toBeInTheDocument();
  });

  it("narrows a service account", async () => {
    signedIn();
    projectData({ accounts: [serviceAccount()], models: MODELS });
    on("GET", "orgs/:org/projects/:project/service-accounts/:account", serviceAccount());
    on("GET", "orgs/:org/projects/:project/service-accounts/:account/models", access({ effective: ["cm_sonnet"] }));
    on("PATCH", "orgs/:org/projects/:project/service-accounts/:account/models", access({ all: false, models: ["cm_sonnet"], effective: ["cm_sonnet"] }));
    const { user } = await renderApp(projectPath("service-accounts?account=sa_deploy"));

    const sheet = await screen.findByRole("dialog", { name: "ci-deploy" });
    expect(await within(sheet).findByText("Every model in the catalogue: 1 model.")).toBeInTheDocument();
    await user.click(within(sheet).getByRole("button", { name: "Edit" }));
    await user.click(within(sheet).getByRole("button", { description: "Models" }));
    await user.click(await screen.findByRole("option", { name: /Sonnet 4.5/ }));
    await user.keyboard("{Escape}");
    await user.click(within(sheet).getByRole("button", { name: "Save" }));
    await waitFor(() =>
      expect(requests("PATCH", "orgs/:org/projects/:project/service-accounts/:account/models").map((r) => [r.params.account, r.body])).toEqual([
        ["sa_deploy", { models: ["cm_sonnet"] }],
      ]),
    );
  });

  it("offers a key only the models its owner may use", async () => {
    signedIn();
    projectData({ keys: [apiKey()], models: MODELS });
    on("GET", "orgs/:org/projects/:project/keys/:key", apiKey());
    on("GET", "orgs/:org/projects/:project/keys/:key/models", access({ effective: ["cm_gpt"] }));
    on("GET", `${MEMBER}/models`, access({ all: false, models: ["cm_gpt", "cm_custom"], effective: ["cm_gpt", "cm_custom"] }));
    on("PATCH", "orgs/:org/projects/:project/keys/:key/models", access({ all: false, models: ["cm_custom"], effective: ["cm_custom"] }));
    const { user } = await renderApp(projectPath("keys?key=key_web"));

    const sheet = await screen.findByRole("dialog", { name: /checkout-web/ });
    expect(await within(sheet).findByText("Every model its owner may use: 1 model.")).toBeInTheDocument();
    await user.click(within(sheet).getByRole("button", { name: "Edit" }));
    expect(within(sheet).queryByText("Their keys' model lists are narrowed to match.")).not.toBeInTheDocument();
    const picker = within(sheet).getByRole("button", { description: "Models" });
    expect(picker).toHaveTextContent("Every model its owner may use");
    await user.click(picker);
    expect(await screen.findByRole("option", { name: /GPT-5 mini/ })).toBeInTheDocument();
    expect(screen.queryByRole("option", { name: /Sonnet 4.5/ })).not.toBeInTheDocument();
    await user.click(screen.getByRole("option", { name: /cm_custom/ }));
    await user.keyboard("{Escape}");
    await user.click(within(sheet).getByRole("button", { name: "Save" }));
    await waitFor(() => expect(requests("PATCH", "orgs/:org/projects/:project/keys/:key/models").map((r) => r.body)).toEqual([{ models: ["cm_custom"] }]));
  });

  it("offers your own key every catalogue model when you reach the project through the organization, without asking for member models", async () => {
    signedIn();
    projectData({ keys: [apiKey()], models: [...MODELS, haiku] });
    on("GET", "orgs/:org/projects/:project/my-rights", {
      project_id: project().id,
      user_id: USER,
      role: null,
      rights: ALL_PROJECT_RIGHTS.map((right) => ({ right, sources: [{ kind: "owner" }] })),
    });
    on("GET", "orgs/:org/projects/:project/keys/:key", apiKey());
    on("GET", "orgs/:org/projects/:project/keys/:key/models", access({ all: false, models: ["cm_sonnet"], effective: ["cm_sonnet"] }));
    on("GET", `${MEMBER}/models`, apiError(404, "not_found", "No such project member, or you cannot see it."));
    const { user } = await renderApp(projectPath("keys?key=key_web"));

    const sheet = await screen.findByRole("dialog", { name: /checkout-web/ });
    await user.click(await within(sheet).findByRole("button", { name: "Edit" }));
    await user.click(within(sheet).getByRole("button", { description: "Models" }));
    expect(await screen.findByRole("option", { name: /Sonnet 4.5/ })).toBeInTheDocument();
    expect(screen.getByRole("option", { name: /GPT-5 mini/ })).toBeInTheDocument();
    expect(screen.getByRole("option", { name: /Haiku 4.5/ })).toBeInTheDocument();
    expect(requests("GET", `${MEMBER}/models`)).toEqual([]);
  });

  it("offers every catalogue model for a key whose owner isn't a member of the project", async () => {
    signedIn();
    const theirs = apiKey({ principal: { kind: "user", id: "usr_grace" } });
    projectData({ keys: [theirs], models: [...MODELS, haiku] });
    on("GET", "orgs/:org/projects/:project/keys/:key", theirs);
    on("GET", "orgs/:org/projects/:project/keys/:key/models", access({ all: false, models: ["cm_sonnet"], effective: ["cm_sonnet"] }));
    on("GET", `${MEMBER}/models`, apiError(404, "not_found", "No such project member, or you cannot see it."));
    const { user } = await renderApp(projectPath("keys?key=key_web"));

    const sheet = await screen.findByRole("dialog", { name: /checkout-web/ });
    await user.click(await within(sheet).findByRole("button", { name: "Edit" }));
    await user.click(within(sheet).getByRole("button", { description: "Models" }));
    expect(await screen.findByRole("option", { name: /Sonnet 4.5/ })).toBeInTheDocument();
    expect(screen.getByRole("option", { name: /GPT-5 mini/ })).toBeInTheDocument();
    expect(screen.getByRole("option", { name: /Haiku 4.5/ })).toBeInTheDocument();
  });
});
