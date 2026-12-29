import { screen, waitFor, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { ORG, PROJECT, signedIn } from "~/test/fixtures";
import { notifications } from "~/test/fixtures/org";
import { eventStream, playgroundModel, sse } from "~/test/fixtures/project-logs";
import { on, page } from "~/test/network";
import { renderApp } from "~/test/render";

// The files of what the page loads after itself are gone at first, as in a tab that was open during an update. A file that is
// in once stays, so each comes back only in the test that is about it.
const back = vi.hoisted(() => new Set<string>());
const lost = vi.hoisted(() => (file: string) => async (original: () => Promise<object>) => {
  if (!back.has(file)) throw new TypeError("Failed to fetch dynamically imported module");
  return original();
});
vi.mock("./thread", (original) => lost("thread")(original));
vi.mock("./questions", (original) => lost("questions")(original));
vi.mock("./parameters", (original) => lost("parameters")(original));
vi.mock("./export", (original) => lost("export")(original));

const TITLE = "Part of the console couldn't load";
const decider = playgroundModel({
  mode: "decision",
  decisions: {
    question_types: ["predicate"],
    max_questions: null,
    max_options: 255,
    max_levels: 10,
    max_images: null,
    images: true,
    max_request_bytes: 67_108_864,
    needs_api_key: false,
  },
});

async function playground(model = playgroundModel()) {
  signedIn();
  on("GET", "orgs/:org/projects/:project/playground/models", page([model]));
  on("POST", "orgs/:org/projects/:project/playground/responses", () =>
    eventStream(
      sse([
        { type: "response.created" },
        { type: "response.output_text.delta", item_id: "m", delta: "Hello." },
        { type: "response.completed", response: { usage: { input_tokens: 3, output_tokens: 2 } } },
      ]),
    ),
  );
  const app = await renderApp(`/orgs/${ORG}/projects/${PROJECT}/playground`);
  await waitFor(() => expect(screen.getByRole("textbox", { name: "Prompt" })).toBeEnabled());
  return app;
}

describe("a part of the Playground whose file is gone", () => {
  beforeEach(() => {
    vi.spyOn(console, "error").mockImplementation(() => undefined);
  });

  it("says so for the parameters, and opens them with the next press once they can be had", async () => {
    const { user } = await playground();
    const parameters = () => screen.getByRole("button", { name: "Parameters" });
    await user.click(parameters());
    expect(await notifications().findByText(TITLE)).toBeInTheDocument();
    back.add("parameters");
    await waitFor(async () => {
      await user.click(parameters());
      expect(screen.getByRole("dialog", { name: "Parameters" })).toBeInTheDocument();
    });
  });

  it("says so in the place of the questions, with another try", async () => {
    const { user } = await playground(decider);
    await user.click(await screen.findByRole("button", { name: /^Questions/ }));
    const sheet = await screen.findByRole("dialog", { name: "Questions" });
    const again = await within(sheet).findByRole("button", { name: "Try again" });
    back.add("questions");
    await user.click(again);
    expect(await within(sheet).findByRole("button", { name: /Add/ })).toBeInTheDocument();
  });

  it("keeps the reply for when it can be shown, and says so when the export can't be written", async () => {
    const { user } = await playground();
    await user.type(screen.getByRole("textbox", { name: "Prompt" }), "Hi");
    await user.click(screen.getByRole("button", { name: "Send" }));
    const again = await within(screen.getByRole("main")).findByRole("button", { name: "Try again" });
    await user.click(screen.getByRole("button", { name: "Export" }));
    await user.click(await screen.findByRole("menuitem", { name: "JSON" }));
    expect(await notifications().findByText(TITLE)).toBeInTheDocument();
    back.add("thread");
    await user.click(again);
    expect(await screen.findByText("Hello.")).toBeInTheDocument();
  });
});
