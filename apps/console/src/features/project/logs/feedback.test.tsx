import { screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { USER, signedIn, without } from "~/test/fixtures";
import { apiKey, projectData, projectPath, serviceAccount } from "~/test/fixtures/project";
import { logEntry, logRow, logsData } from "~/test/fixtures/project-logs";
import { on, requests } from "~/test/network";
import { renderApp } from "~/test/render";
import type { FeedbackView } from "~/api/generated/types";

const sheet = () => screen.findByRole("dialog", { name: /^\d{3}/ });
const section = (container: HTMLElement) => within(container).getByRole("heading", { name: "Feedback" }).closest("section") as HTMLElement;
const FEEDBACK = "orgs/:org/projects/:project/logs/:log/feedback";

const score = (overrides: Partial<FeedbackView> = {}): FeedbackView => ({
  name: "helpful",
  score: 1,
  kind: "boolean",
  comment: null,
  user: null,
  author_kind: "key",
  author_id: "key_web",
  updated_at: "2026-10-15T11:00:00Z",
  ...overrides,
});

describe("request feedback", () => {
  it("shows each score with its comment, who set it and for whom", async () => {
    signedIn();
    projectData({ keys: [apiKey()], accounts: [serviceAccount()] });
    const feedback = [
      score({ comment: "Solved it", user: "customer-481" }),
      score({ name: "accuracy", score: 0.25, kind: "number", author_kind: "user", author_id: USER }),
      score({ name: "toxic", score: 0, kind: "boolean", author_kind: "service_account", author_id: "sa_deploy" }),
    ];
    logsData({ rows: [logRow({ feedback })], entries: [logEntry({ feedback })] });
    await renderApp(projectPath("logs?log=req_0001"));

    const feedbackSection = section(await sheet());
    await waitFor(() => expect(feedbackSection).toHaveTextContent(/helpful\s*Yes\s*Solved it\s*From customer-481 · Sent with the key checkout-web · /));
    expect(feedbackSection).toHaveTextContent(/accuracy\s*0\.25\s*Set by Ada Okafor \(you\)/);
    await waitFor(() => expect(feedbackSection).toHaveTextContent(/toxic\s*No\s*Set by ci-deploy \(service account\)/));
  });

  it("shows the scores as a column once it's turned on", async () => {
    signedIn();
    projectData();
    localStorage.setItem("kaeso:logs-columns", JSON.stringify(["time", "status", "feedback"]));
    logsData({ rows: [logRow({ feedback: [score(), score({ name: "accuracy", score: 0.25, kind: "number" })] })] });
    await renderApp(projectPath("logs"));

    expect(await screen.findByText("helpful: Yes, accuracy: 0.25")).toBeInTheDocument();
  });

  it("sends a yes, a no or a numbered score with its name and comment", async () => {
    signedIn();
    projectData();
    logsData({ rows: [logRow()], entries: [logEntry()] });
    on("POST", FEEDBACK, score());
    const { user } = await renderApp(projectPath("logs?log=req_0001"));

    const feedbackSection = section(await sheet());
    expect(feedbackSection).toHaveTextContent("No scores yet");
    await user.click(within(feedbackSection).getByRole("button", { name: "Score request" }));
    const dialog = await screen.findByRole("dialog", { name: "Score this request" });
    expect(within(dialog).getByRole("radio", { name: "Yes" })).toBeChecked();
    await user.click(within(dialog).getByRole("radio", { name: "Number" }));
    const save = within(dialog).getByRole("button", { name: "Save score" });
    expect(save).toHaveAttribute("aria-disabled", "true");
    await user.type(within(dialog).getByLabelText("Score from 0 to 1"), "2");
    expect(within(dialog).getByText("Enter a number from 0 to 1.")).toBeInTheDocument();
    await user.clear(within(dialog).getByLabelText("Score from 0 to 1"));
    await user.type(within(dialog).getByLabelText("Score from 0 to 1"), "0.4");
    await user.clear(within(dialog).getByLabelText("Name"));
    await user.type(within(dialog).getByLabelText("Name"), "accuracy");
    await user.type(within(dialog).getByLabelText("Comment"), "Half right");
    await user.click(save);

    await waitFor(() => expect(requests("POST", FEEDBACK)).toHaveLength(1));
    expect(requests("POST", FEEDBACK)[0]?.body).toEqual({ score: 0.4, name: "accuracy", comment: "Half right" });
    expect(await screen.findByText("Score saved")).toBeInTheDocument();
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Score this request" })).not.toBeInTheDocument());

    await user.click(within(feedbackSection).getByRole("button", { name: "Score request" }));
    const again = await screen.findByRole("dialog", { name: "Score this request" });
    await user.click(within(again).getByRole("radio", { name: "No" }));
    await user.clear(within(again).getByLabelText("Name"));
    expect(within(again).getByRole("button", { name: "Save score" })).toHaveAccessibleDescription(
      "Use 1 to 64 lowercase letters, digits, dots, underscores, colons or hyphens.",
    );
    await user.type(within(again).getByLabelText("Name"), "{Enter}");
    expect(requests("POST", FEEDBACK)).toHaveLength(1);
    await user.type(within(again).getByLabelText("Name"), "toxic{Enter}");
    await waitFor(() => expect(requests("POST", FEEDBACK)).toHaveLength(2));
    expect(requests("POST", FEEDBACK)[1]?.body).toEqual({ score: false, name: "toxic" });
  });

  it("removes a score, showing only that one as busy meanwhile", async () => {
    signedIn();
    projectData();
    const feedback = [score(), score({ name: "accuracy", score: 0.5, kind: "number" })];
    logsData({ rows: [logRow({ feedback })], entries: [logEntry({ feedback })] });
    let release = () => {};
    const removed = new Promise<object>((resolve) => (release = () => resolve({})));
    on("DELETE", `${FEEDBACK}/:name`, () => removed);
    const { user } = await renderApp(projectPath("logs?log=req_0001"));

    const feedbackSection = section(await sheet());
    await user.click(within(feedbackSection).getByRole("button", { name: "Remove the score helpful" }));
    await waitFor(() => expect(within(feedbackSection).getByRole("button", { name: "Remove the score helpful" })).toHaveAttribute("aria-busy", "true"));
    expect(within(feedbackSection).getByRole("button", { name: "Remove the score accuracy" })).not.toHaveAttribute("aria-busy");
    release();
    await waitFor(() => expect(requests("DELETE", `${FEEDBACK}/:name`)).toHaveLength(1));
    expect(requests("DELETE", `${FEEDBACK}/:name`)[0]?.params.name).toBe("helpful");
    expect(await screen.findByText("Score removed")).toBeInTheDocument();
  });

  it("lets someone without the right read scores but not change them", async () => {
    signedIn({ projectRights: without("logs.feedback.manage") });
    projectData();
    const feedback = [score()];
    logsData({ rows: [logRow({ feedback })], entries: [logEntry({ feedback })] });
    await renderApp(projectPath("logs?log=req_0001"));

    const feedbackSection = section(await sheet());
    expect(feedbackSection).toHaveTextContent("helpful");
    expect(within(feedbackSection).getByRole("button", { name: "Score request" })).toHaveAccessibleDescription("You need Score requests; ask Lin Wei for it.");
    expect(within(feedbackSection).queryByRole("button", { name: "Remove the score helpful" })).not.toBeInTheDocument();
  });

  it("filters the list by a score's name and range", async () => {
    signedIn();
    projectData();
    logsData({ rows: [logRow({ feedback: [score(), score({ name: "accuracy", score: 0.5, kind: "number" })] })] });
    const { user, router } = await renderApp(projectPath("logs?feedback=helpful&max_score=0.5&min_score=nope"));

    const toolbar = await screen.findByRole("toolbar", { name: "Filter requests" });
    await waitFor(() => expect(within(toolbar).getByRole("group", { name: "Filter: Score at most" })).toHaveTextContent("0.5"));
    expect(within(toolbar).getByRole("group", { name: "Filter: Feedback" })).toHaveTextContent("helpful");
    expect(within(toolbar).queryByRole("group", { name: "Filter: Score at least" })).not.toBeInTheDocument();
    await waitFor(() => {
      const query = requests("GET", "orgs/:org/projects/:project/logs").at(-1)?.query;
      expect(query?.get("feedback")).toBe("helpful");
      expect(query?.get("max_score")).toBe("0.5");
      expect(query?.has("min_score")).toBe(false);
    });

    await user.click(within(toolbar).getByRole("button", { name: "Remove the Feedback filter" }));
    await user.click(within(toolbar).getByRole("button", { name: "Remove the Score at most filter" }));
    await waitFor(() => expect(router.state.location.search).toEqual({}));
    await user.click(screen.getByRole("button", { name: "Add filter" }));
    await user.click(await screen.findByRole("menuitem", { name: "Feedback" }));
    expect((await screen.findAllByRole("menuitemradio")).map((o) => o.textContent)).toEqual(["accuracy", "helpful"]);
    await user.click(screen.getByRole("menuitemradio", { name: "accuracy" }));
    await waitFor(() => expect(router.state.location.search).toEqual({ feedback: "accuracy" }));
    await user.click(screen.getByRole("button", { name: "Add filter" }));
    await user.click(await screen.findByRole("menuitem", { name: "Score at least" }));
    expect((await screen.findAllByRole("menuitemradio")).map((o) => o.textContent)).toEqual(["0", "0.25", "0.5", "0.75", "1"]);
    await user.click(screen.getByRole("menuitemradio", { name: "0.75" }));
    await waitFor(() => expect(router.state.location.search).toEqual({ feedback: "accuracy", min_score: 0.75 }));
  });
});
