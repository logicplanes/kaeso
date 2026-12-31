import { screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import type { PromptUsage, PromptVersionView, PromptView } from "~/api/generated/types";
import { signedIn, without } from "~/test/fixtures";
import { hoverReason, notifications } from "~/test/fixtures/org";
import { projectData, projectPath } from "~/test/fixtures/project";
import { apiError, on, page, requests } from "~/test/network";
import { asPhone } from "~/test/phone";
import { renderApp } from "~/test/render";
import { placeholders } from "./text";

const PROMPTS = "orgs/:org/projects/:project/prompts";
const PROMPT = `${PROMPTS}/:prompt`;

const prompt = (p: Partial<PromptView> = {}): PromptView => ({
  id: "prompt_support",
  project_id: "proj_checkout",
  name: "support-reply",
  description: "Replies to support mail.",
  latest_version: 2,
  labels: [{ label: "production", version: 1 }],
  created_by: "usr_owner",
  created_at: "2026-10-14T09:00:00Z",
  updated_at: "2026-10-15T09:00:00Z",
  archived_at: null,
  ...p,
});

const version = (v: Partial<PromptVersionView> = {}): PromptVersionView => ({
  id: "pver_1",
  prompt_id: "prompt_support",
  version: 1,
  messages: [
    { role: "system", content: "You answer mail for {{company}}." },
    { role: "user", content: "Example: {{example}}" },
  ],
  variables: [{ name: "company" }, { name: "example", default: "a late parcel" }],
  settings: { model: "claude-haiku-4-5", temperature: 0.2, top_p: 0.9, max_output_tokens: 300, reasoning_effort: "low" },
  note: "First draft",
  labels: ["production"],
  created_by: "usr_owner",
  created_at: "2026-10-14T09:00:00Z",
  ...v,
});

const two = version({
  id: "pver_2",
  version: 2,
  messages: [{ role: "system", content: "Shorter, for {{company}}." }],
  variables: [{ name: "company" }],
  settings: {},
  note: "",
  labels: [],
  created_by: null,
});

const usage: PromptUsage = {
  from: "2026-09-15T00:00:00Z",
  to: "2026-10-15T00:00:00Z",
  versions: [
    {
      version: 2,
      requests: 1,
      failed: 0,
      input_tokens: 10,
      output_tokens: 5,
      cost: "0.01",
      converted_cost: "0.01",
      currency: "USD",
      mean_duration_ms: null,
      last_used_at: "2026-10-15T09:00:00Z",
      feedback: [],
    },
    {
      version: 1,
      requests: 12,
      failed: 2,
      input_tokens: 1200,
      output_tokens: 300,
      cost: "0.42",
      converted_cost: "0.42",
      currency: "USD",
      mean_duration_ms: 830,
      last_used_at: "2026-10-15T09:00:00Z",
      feedback: [{ name: "helpful", count: 4, mean: 0.75 }],
    },
  ],
};

function promptsApi(list: PromptView[] = [prompt()], versions: PromptVersionView[] = [two, version()]) {
  on("GET", PROMPTS, page(list));
  on(
    "GET",
    PROMPT,
    ({ params }: { params: Record<string, string> }) =>
      list.find((p) => p.id === params.prompt) ?? apiError(404, "not_found", "No such prompt, or you cannot see it."),
  );
  on("GET", `${PROMPT}/versions`, page(versions));
  on("GET", `${PROMPT}/usage`, usage);
}

const body = (method: string, path: string) => requests(method, path).at(-1)?.body;

describe("placeholders", () => {
  it("lists each variable once, as the gateway reads them", () => {
    expect(placeholders("{{a}} {{ b }} {{a}} {{{c}}} {{9x}} {{_d1}}")).toEqual(["a", "c", "_d1"]);
  });
});

describe("PromptsPage", () => {
  it("on a phone, says a prompt's newest version beside its date, and keeps the badges for labels and what has no version", async () => {
    asPhone();
    signedIn();
    projectData();
    promptsApi([
      prompt(),
      prompt({ id: "prompt_plain", name: "order-summary", labels: [] }),
      prompt({ id: "prompt_draft", name: "draft", latest_version: 0, labels: [] }),
    ]);
    await renderApp(projectPath("prompts"));
    const [draft, plain, support] = within(await screen.findByRole("grid", { name: "Prompts" })).getAllByRole("gridcell") as [
      HTMLElement,
      HTMLElement,
      HTMLElement,
    ];
    expect(draft).toHaveTextContent("No versions");
    expect(draft).not.toHaveTextContent("v0");
    expect(plain).toHaveTextContent(/v2\s· /);
    expect(support).toHaveTextContent("production · v1");
    expect(support).toHaveTextContent(/v2\s· /);
  });

  it("lists the active prompts with their labels and newest version, and the archived ones on their tab", async () => {
    signedIn();
    projectData();
    promptsApi([
      prompt(),
      prompt({ id: "prompt_draft", name: "draft", description: "", latest_version: 0, labels: [] }),
      prompt({ id: "prompt_old", name: "old-reply", archived_at: "2026-10-01T00:00:00Z", labels: [{ label: "staging", version: 2 }] }),
    ]);
    const { user } = await renderApp(projectPath("prompts"));
    const grid = await screen.findByRole("grid", { name: "Prompts" });
    const rows = within(grid).getAllByRole("gridcell");
    expect(rows).toHaveLength(2);
    expect(rows[0]).toHaveTextContent("draft");
    expect(rows[0]).toHaveTextContent("No description");
    expect(rows[0]).toHaveTextContent("No versions");
    expect(rows[1]).toHaveTextContent("support-reply");
    expect(rows[1]).toHaveTextContent("production · v1");
    expect(rows[1]).toHaveTextContent("v2");
    await user.click(screen.getByRole("tab", { name: "Archived" }));
    await waitFor(() => expect(within(screen.getByRole("grid", { name: "Prompts" })).getAllByRole("gridcell")).toHaveLength(1));
    expect(screen.getByRole("grid", { name: "Prompts" })).toHaveTextContent("staging · v2");
    await user.click(screen.getByRole("tab", { name: "All" }));
    await waitFor(() => expect(within(screen.getByRole("grid", { name: "Prompts" })).getAllByRole("gridcell")).toHaveLength(3));
  });

  it("offers the first prompt, with nothing to choose between until there is one", async () => {
    signedIn();
    projectData();
    promptsApi([]);
    await renderApp(projectPath("prompts"));
    expect(await screen.findByText("No prompts yet")).toBeInTheDocument();
    expect(screen.getByRole("link", { name: /Read about prompts/ })).toHaveAttribute("href", expect.stringContaining("/console/prompts"));
    expect(screen.queryByRole("tab", { name: "Archived" })).not.toBeInTheDocument();
  });

  it("says when none is archived", async () => {
    signedIn();
    projectData();
    promptsApi([prompt()]);
    const { user } = await renderApp(projectPath("prompts"));
    await user.click(await screen.findByRole("tab", { name: "Archived" }));
    expect(await screen.findByText("No archived prompts")).toBeInTheDocument();
  });

  it("says why the prompts couldn't load", async () => {
    signedIn();
    projectData();
    on("GET", PROMPTS, apiError(400, "invalid_request", "That project can't list prompts."));
    await renderApp(projectPath("prompts"));
    expect((await notifications().findAllByText("That project can't list prompts.")).length).toBeGreaterThan(0);
    expect(await screen.findByText("The prompts couldn't load")).toBeInTheDocument();
  });

  it("adds a prompt with its first version and opens it", async () => {
    signedIn();
    projectData();
    promptsApi([]);
    const created = prompt({ id: "prompt_new", name: "welcome", latest_version: 1 });
    let refuse = true;
    on("POST", PROMPTS, () => {
      if (refuse) {
        refuse = false;
        return apiError(400, "invalid_request", "A message needs some text.", { param: "version.messages[1].content" });
      }
      return created;
    });
    on("GET", `${PROMPTS}/prompt_new`, created);
    const { user, router } = await renderApp(projectPath("prompts?add=true"));
    const dialog = await screen.findByRole("dialog", { name: /Create prompt/ });
    const add = within(dialog).getByRole("button", { name: "Create prompt" });
    await hoverReason(user, add, /Give it a name/);
    await user.type(within(dialog).getByRole("textbox", { name: "Name" }), "welcome");
    await hoverReason(user, add, /Write every message/);
    await user.type(within(dialog).getByRole("textbox", { name: "Text of message 1" }), "Greet {{{{name}}.");
    expect(within(dialog).getByRole("textbox", { name: "{{name}}" })).toBeInTheDocument();
    await user.type(within(dialog).getByRole("textbox", { name: "{{name}}" }), "friend");
    await user.type(within(dialog).getByRole("textbox", { name: "Text of message 2" }), " ");
    await user.click(within(dialog).getByRole("button", { name: "Add message" }));
    await user.type(within(dialog).getByRole("textbox", { name: "Text of message 3" }), "Hi");
    await user.click(within(dialog).getByRole("button", { name: "Remove message 2" }));
    await user.click(within(dialog).getByRole("button", { name: "Model and settings As the request says" }));
    await user.type(within(dialog).getByRole("textbox", { name: "Model" }), "claude-haiku-4-5");
    await user.type(within(dialog).getByRole("spinbutton", { name: "Temperature" }), "0,5");
    await user.type(within(dialog).getByRole("spinbutton", { name: "Maximum output tokens" }), "200");
    await user.click(within(dialog).getByRole("combobox", { name: "Reasoning effort" }));
    await user.click(await screen.findByRole("option", { name: "low" }));
    await user.type(within(dialog).getByRole("textbox", { name: /^What changed/ }), "First");
    await user.click(add);
    expect(await within(dialog).findByText("A message needs some text.")).toBeInTheDocument();
    await user.click(within(dialog).getByRole("checkbox", { name: /Label it production/ }));
    await user.click(add);
    await waitFor(() => expect(router.state.location.search).toMatchObject({ prompt: "prompt_new" }));
    expect(body("POST", PROMPTS)).toEqual({
      name: "welcome",
      description: "",
      version: {
        messages: [
          { role: "system", content: "Greet {{name}}." },
          { role: "user", content: "Hi" },
        ],
        variables: [{ name: "name", default: "friend" }],
        settings: { model: "claude-haiku-4-5", temperature: 0.5, max_output_tokens: 200, reasoning_effort: "low" },
        note: "First",
        labels: [],
      },
    });
  });

  it("opens the closed settings once the gateway refuses one of them", async () => {
    signedIn();
    projectData();
    promptsApi();
    on("POST", PROMPTS, apiError(400, "invalid_request", "A temperature is from 0 to 2.", { param: "version.settings.temperature" }));
    const { user } = await renderApp(projectPath("prompts?add=true"));
    const dialog = await screen.findByRole("dialog", { name: "Create prompt" });
    await user.type(within(dialog).getByRole("textbox", { name: "Name" }), "welcome");
    for (const n of [1, 2]) await user.type(within(dialog).getByRole("textbox", { name: `Text of message ${n}` }), "Hi");
    await user.click(within(dialog).getByRole("button", { name: /^Model and settings/ }));
    await user.type(within(dialog).getByRole("spinbutton", { name: "Temperature" }), "7");
    await user.click(within(dialog).getByRole("button", { name: "Model and settings 1 setting" }));
    await waitFor(() => expect(within(dialog).queryByRole("spinbutton", { name: "Temperature" })).not.toBeInTheDocument());
    await user.click(within(dialog).getByRole("button", { name: "Create prompt" }));
    expect(await within(dialog).findByText("A temperature is from 0 to 2.")).toBeInTheDocument();
    expect(await within(dialog).findByRole("spinbutton", { name: "Temperature" })).toHaveValue("7");
  });

  it("offers no adding or changing a prompt without the right", async () => {
    signedIn({ projectRights: without("prompts.manage") });
    projectData();
    promptsApi();
    await renderApp(projectPath("prompts?prompt=prompt_support&add=true"));
    const sheet = await screen.findByRole("dialog", { name: "support-reply" });
    expect(screen.queryByRole("dialog", { name: /Create prompt/ })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Create prompt" })).not.toBeInTheDocument();
    await within(sheet).findByRole("heading", { name: "Versions" });
    expect(within(sheet).queryByRole("button", { name: "New version" })).not.toBeInTheDocument();
    expect(within(sheet).queryByRole("button", { name: "Archive prompt" })).not.toBeInTheDocument();
    expect(within(sheet).queryByRole("button", { name: /Remove the label/ })).not.toBeInTheDocument();
  });

  it("shows the version production points to, its usage and how to call it, and switches versions", async () => {
    signedIn();
    projectData();
    promptsApi();
    const { user } = await renderApp(projectPath("prompts?prompt=prompt_support"));
    const sheet = await screen.findByRole("dialog", { name: "support-reply" });
    expect(await within(sheet).findByText("You answer mail for {{company}}.")).toBeInTheDocument();
    expect(within(sheet).getByText("Every request gives a value")).toBeInTheDocument();
    expect(within(sheet).getByText("a late parcel")).toBeInTheDocument();
    expect(within(sheet).getByText("claude-haiku-4-5")).toBeInTheDocument();
    expect(within(sheet).getByText("First draft")).toBeInTheDocument();
    expect(within(sheet).getByText("A newer version exists: v2.")).toBeInTheDocument();
    expect(await within(sheet).findByText(/12 requests · 2 failed · \$0\.42 · 830 ms on average · helpful 0\.75 \(4\)/)).toBeInTheDocument();
    expect(within(sheet).getByText(/1 request · \$0\.01/)).toBeInTheDocument();
    expect(sheet).toHaveTextContent('kaeso-prompt-variables: {"company":"…","example":"a late parcel"}');

    await user.click(within(sheet).getByRole("combobox", { name: "Version" }));
    await user.click(await screen.findByRole("option", { name: "v2" }));
    expect(await within(sheet).findByText("Shorter, for {{company}}.")).toBeInTheDocument();
    expect(within(sheet).getByText(/a key/)).toBeInTheDocument();
    expect(within(sheet).queryByText("A newer version exists: v2.")).not.toBeInTheDocument();
  });

  it("adds a version from the one shown, moves and removes labels, and archives the prompt", async () => {
    signedIn();
    projectData();
    promptsApi();
    on("POST", `${PROMPT}/versions`, version({ id: "pver_3", version: 3 }));
    on("PUT", `${PROMPT}/labels/:label`, prompt());
    on("DELETE", `${PROMPT}/labels/:label`, prompt({ labels: [] }));
    on("DELETE", PROMPT, prompt({ archived_at: "2026-10-16T00:00:00Z" }));
    const { user } = await renderApp(projectPath("prompts?prompt=prompt_support"));
    const sheet = await screen.findByRole("dialog", { name: "support-reply" });
    await within(sheet).findByText("You answer mail for {{company}}.");

    await user.click(within(sheet).getByRole("button", { name: "New version" }));
    const dialog = await screen.findByRole("dialog", { name: "Add version" });
    expect(dialog).toHaveTextContent("Starts from v1");
    await user.clear(within(dialog).getByRole("textbox", { name: "Text of message 2" }));
    await user.type(within(dialog).getByRole("textbox", { name: "Text of message 2" }), "Shorter");
    await user.click(within(dialog).getByRole("button", { name: "Model and settings claude-haiku-4-5" }));
    await user.clear(within(dialog).getByRole("spinbutton", { name: "Temperature" }));
    on("GET", `${PROMPT}/versions`, page([version({ id: "pver_3", version: 3 }), two, version({ labels: [] })]));
    await user.click(within(dialog).getByRole("button", { name: "Add version" }));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Add version" })).not.toBeInTheDocument());
    expect(body("POST", `${PROMPT}/versions`)).toEqual({
      messages: [
        { role: "system", content: "You answer mail for {{company}}." },
        { role: "user", content: "Shorter" },
      ],
      variables: [],
      settings: { model: "claude-haiku-4-5", top_p: 0.9, max_output_tokens: 300, reasoning_effort: "low" },
      note: "",
      labels: ["production"],
    });

    await user.click(await within(sheet).findByRole("button", { name: "Label v3" }));
    const label = await screen.findByRole("dialog", { name: "Label v3" });
    const input = within(label).getByRole("textbox", { name: "Label" });
    await user.clear(input);
    await hoverReason(user, within(label).getByRole("button", { name: "Set label" }), /Name the label/);
    await user.type(input, "staging");
    await user.click(within(label).getByRole("button", { name: "Set label" }));
    await waitFor(() => expect(requests("PUT", `${PROMPT}/labels/staging`)).toHaveLength(1));

    await user.click(within(sheet).getByRole("button", { name: "Remove the label production" }));
    await waitFor(() => expect(requests("DELETE", `${PROMPT}/labels/production`)).toHaveLength(1));

    await user.click(within(sheet).getByRole("button", { name: "Archive prompt" }));
    const confirm = await screen.findByRole("alertdialog", { name: "Archive prompt?" });
    await user.click(within(confirm).getByRole("button", { name: "Archive prompt" }));
    await waitFor(() => expect(requests("DELETE", PROMPT)).toHaveLength(1));
  });

  it("shows an archived prompt read-only, one without versions, and one that is gone", async () => {
    signedIn();
    projectData();
    promptsApi([prompt({ archived_at: "2026-10-01T00:00:00Z" }), prompt({ id: "prompt_empty", name: "empty", latest_version: 0, labels: [] })], []);
    on("GET", `${PROMPTS}/prompt_empty/usage`, { ...usage, versions: [] });
    const { user, router } = await renderApp(projectPath("prompts?prompt=prompt_support&scope=all"));
    const sheet = await screen.findByRole("dialog", { name: "support-reply" });
    await waitFor(() => expect(sheet).toHaveTextContent(/Archived .*Requests that name it are refused/));
    const next = within(sheet).getByRole("button", { name: "New version" });
    await hoverReason(user, next, /Archived prompts can't change/);
    expect(within(sheet).queryByRole("button", { name: "Archive prompt" })).not.toBeInTheDocument();

    await router.navigate({ href: projectPath("prompts?prompt=prompt_empty") });
    const empty = await screen.findByRole("dialog", { name: "empty" });
    expect(await within(empty).findByText("No versions yet; add the first one.")).toBeInTheDocument();
    expect(await within(empty).findByText("No request used it in the last 30 days.")).toBeInTheDocument();
    expect(within(empty).getByText("No labels; requests must name a version")).toBeInTheDocument();

    await router.navigate({ href: projectPath("prompts?prompt=prompt_gone") });
    expect(await screen.findByText("This prompt doesn't exist or was removed.")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Back to prompts" }));
    await waitFor(() => expect(router.state.location.search).not.toHaveProperty("prompt"));
  });

  it("says why a prompt, its versions or its usage couldn't load", async () => {
    signedIn();
    projectData();
    promptsApi();
    on("GET", `${PROMPT}/versions`, apiError(500, "internal", "Something went wrong."));
    on("GET", `${PROMPT}/usage`, apiError(404, "not_found", "Request logs are off on this install."));
    const { router } = await renderApp(projectPath("prompts?prompt=prompt_support"));
    const sheet = await screen.findByRole("dialog", { name: "support-reply" });
    expect(await within(sheet).findByText("The versions couldn't load")).toBeInTheDocument();
    expect(await within(sheet).findByText("The usage couldn't load")).toBeInTheDocument();

    on("GET", PROMPT, apiError(500, "internal", "Something went wrong."));
    await router.navigate({ href: projectPath("prompts?prompt=prompt_other") });
    expect(await screen.findByText("Couldn't load this prompt.")).toBeInTheDocument();
  });

  it("opens, closes and submits its dialogs from the keyboard, and reads every page of prompts", async () => {
    signedIn();
    projectData();
    const empty = prompt({ id: "prompt_empty", name: "empty", description: "", latest_version: 0, labels: [{ label: "staging", version: 1 }] });
    on("GET", PROMPTS, ({ query }: { query: URLSearchParams }) => (query.get("after") ? page([empty]) : page([prompt()], "prompt_support")));
    on("GET", PROMPT, ({ params }: { params: Record<string, string> }) => (params.prompt === "prompt_empty" ? empty : prompt()));
    const answered = version({
      messages: [
        { role: "system", content: "You answer mail for {{company}}." },
        { role: "assistant", content: "Gladly." },
      ],
    });
    on("GET", `${PROMPT}/versions`, ({ query }: { query: URLSearchParams }) => (query.get("after") ? page([answered]) : page([two], "pver_2")));
    on("GET", `${PROMPT}/usage`, { ...usage, versions: [] });
    on("POST", PROMPTS, prompt({ id: "prompt_new", name: "welcome" }));
    on("GET", `${PROMPTS}/prompt_new`, prompt({ id: "prompt_new", name: "welcome" }));
    on("POST", `${PROMPT}/versions`, () => apiError(400, "invalid_request", "A version needs at least one message.", { param: "messages" }));
    on("PUT", `${PROMPT}/labels/:label`, prompt());
    const { user, router } = await renderApp(projectPath("prompts"));
    const grid = await screen.findByRole("grid", { name: "Prompts" });
    await waitFor(() => expect(within(grid).getAllByRole("gridcell")).toHaveLength(2));

    await user.keyboard("c");
    let dialog = await screen.findByRole("dialog", { name: /Create prompt/ });
    await user.type(within(dialog).getByRole("textbox", { name: "Name" }), "{Enter}");
    expect(requests("POST", PROMPTS)).toHaveLength(0);
    await user.click(within(dialog).getByRole("button", { name: "Cancel" }));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: /Create prompt/ })).not.toBeInTheDocument());

    await user.click(screen.getByRole("button", { name: "Create prompt" }));
    dialog = await screen.findByRole("dialog", { name: /Create prompt/ });
    await user.type(within(dialog).getByRole("textbox", { name: /^Description/ }), "Greets people.");
    await user.click(within(dialog).getByRole("combobox", { name: "Message 2" }));
    await user.click(await screen.findByRole("option", { name: "Assistant" }));
    await user.type(within(dialog).getByRole("textbox", { name: "Text of message 1" }), "Hi");
    await user.type(within(dialog).getByRole("textbox", { name: "Text of message 2" }), "Hello");
    await user.click(within(dialog).getByRole("button", { name: "Remove message 2" }));
    await hoverReason(user, within(dialog).getByRole("button", { name: "Remove message 1" }), /A version needs one message/);
    await user.type(within(dialog).getByRole("textbox", { name: "Name" }), "welcome{Enter}");
    await waitFor(() => expect(router.state.location.search).toMatchObject({ prompt: "prompt_new" }));
    expect(body("POST", PROMPTS)).toMatchObject({ description: "Greets people.", version: { messages: [{ role: "system", content: "Hi" }] } });

    await router.navigate({ href: projectPath("prompts?prompt=prompt_empty") });
    let sheet = await screen.findByRole("dialog", { name: "empty" });
    expect(await within(sheet).findByText("No description")).toBeInTheDocument();
    expect(within(sheet).getByText("staging · v1")).toBeInTheDocument();
    await user.click(within(sheet).getByRole("button", { name: "New version" }));
    dialog = await screen.findByRole("dialog", { name: "Add version" });
    expect(dialog).toHaveTextContent("A change to empty is its next version; versions never change.");
    await user.type(within(dialog).getByRole("textbox", { name: "Text of message 1" }), "Be brief.");
    await user.type(within(dialog).getByRole("textbox", { name: "Text of message 2" }), "Hi");
    await user.type(within(dialog).getByRole("textbox", { name: /^What changed/ }), "{Enter}");
    expect(await within(dialog).findByText("A version needs at least one message.")).toBeInTheDocument();
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Add version" })).not.toBeInTheDocument());

    await router.navigate({ href: projectPath("prompts?prompt=prompt_support") });
    sheet = await screen.findByRole("dialog", { name: "support-reply" });
    expect(await within(sheet).findByText("You answer mail for {{company}}.")).toBeInTheDocument();
    expect(within(sheet).getByText("Assistant · 2")).toBeInTheDocument();
    await user.click(within(sheet).getByRole("combobox", { name: "Version" }));
    await user.click(await screen.findByRole("option", { name: "v2" }));
    await user.click(await within(sheet).findByRole("button", { name: "New version" }));
    dialog = await screen.findByRole("dialog", { name: "Add version" });
    await user.click(within(dialog).getByRole("button", { name: /^Model and settings/ }));
    expect(within(dialog).getByRole("textbox", { name: "Model" })).toHaveValue("");
    expect(within(dialog).getByRole("spinbutton", { name: "Maximum output tokens" })).toHaveValue("");
    await user.click(within(dialog).getByRole("button", { name: "Cancel" }));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Add version" })).not.toBeInTheDocument());
    await user.click(within(sheet).getByRole("button", { name: "Label v2" }));
    dialog = await screen.findByRole("dialog", { name: "Label v2" });
    await user.type(within(dialog).getByRole("textbox", { name: "Label" }), "{Enter}");
    await waitFor(() => expect(requests("PUT", `${PROMPT}/labels/production`)).toHaveLength(1));
    await user.click(await within(sheet).findByRole("button", { name: "Label v2" }));
    dialog = await screen.findByRole("dialog", { name: "Label v2" });
    await user.clear(within(dialog).getByRole("textbox", { name: "Label" }));
    await user.type(within(dialog).getByRole("textbox", { name: "Label" }), "{Enter}");
    await user.keyboard("{Escape}");
    await user.click(await screen.findByRole("button", { name: "Close without saving" }));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Label v2" })).not.toBeInTheDocument());
    expect(requests("PUT", `${PROMPT}/labels/:label`)).toHaveLength(1);

    await user.keyboard("{Escape}");
    await waitFor(() => expect(router.state.location.search).not.toHaveProperty("prompt"));
    await user.click(screen.getByRole("tab", { name: "Archived" }));
    await user.click(screen.getByRole("tab", { name: "Active" }));
    await waitFor(() => expect(router.state.location.search).not.toHaveProperty("scope"));
    await user.click(await within(screen.getByRole("grid", { name: "Prompts" })).findByText("empty"));
    await waitFor(() => expect(router.state.location.search).toMatchObject({ prompt: "prompt_empty" }));
  });
});
