import { screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { signedIn, without } from "~/test/fixtures";
import { projectData, projectPath } from "~/test/fixtures/project";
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
  it("shows a request's scores in the list and in its sheet", async () => {
    signedIn();
    projectData();
    const feedback = [score({ comment: "Solved it", user: "ada" }), score({ name: "accuracy", score: 0.25, kind: "number", author_kind: "user" })];
    logsData({ rows: [logRow({ feedback })], entries: [logEntry({ feedback })] });
    await renderApp(projectPath("logs?log=req_0001"));

    const feedbackSection = section(await sheet());
    expect(feedbackSection).toHaveTextContent("helpful");
    expect(feedbackSection).toHaveTextContent("Yes");
    expect(feedbackSection).toHaveTextContent("Solved it");
    expect(feedbackSection).toHaveTextContent(/Sent by an app, .*, for ada/);
    expect(feedbackSection).toHaveTextContent("0.25");
    expect(feedbackSection).toHaveTextContent(/Set by a member/);
  });

  it("sends a good, a bad or a numbered score with its name and comment", async () => {
    signedIn();
    projectData();
    logsData({ rows: [logRow()], entries: [logEntry()] });
    on("POST", FEEDBACK, score());
    const { user } = await renderApp(projectPath("logs?log=req_0001"));

    const feedbackSection = section(await sheet());
    expect(feedbackSection).toHaveTextContent("No scores yet");
    await user.click(within(feedbackSection).getByRole("button", { name: "Score request" }));
    const dialog = await screen.findByRole("dialog", { name: "Score this request" });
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
  });

  it("removes a score", async () => {
    signedIn();
    projectData();
    const feedback = [score()];
    logsData({ rows: [logRow({ feedback })], entries: [logEntry({ feedback })] });
    on("DELETE", `${FEEDBACK}/:name`, {});
    const { user } = await renderApp(projectPath("logs?log=req_0001"));

    await user.click(within(section(await sheet())).getByRole("button", { name: "Remove the score helpful" }));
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
    logsData({ rows: [logRow({ feedback: [score()] })] });
    await renderApp(projectPath("logs?feedback=helpful&max_score=0.5"));

    await screen.findByText("helpful: Yes");
    await waitFor(() => {
      const query = requests("GET", "orgs/:org/projects/:project/logs").at(-1)?.query;
      expect(query?.get("feedback")).toBe("helpful");
      expect(query?.get("max_score")).toBe("0.5");
    });
  });
});
