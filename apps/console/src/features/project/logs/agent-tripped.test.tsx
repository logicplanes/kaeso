import { screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { signedIn } from "~/test/fixtures";
import { hoverReason } from "~/test/fixtures/org";
import { projectData, projectPath } from "~/test/fixtures/project";
import { logEntry, logRow, logsData } from "~/test/fixtures/project-logs";
import { renderApp } from "~/test/render";
import { trippedText } from "./agent-tripped";

describe("tripped rules of agent protection", () => {
  it("say what the session did and what Kaeso did", () => {
    expect(trippedText({ rule: "repeats", count: 8, action: "stop" })).toBe("Repeated the same tool calls 8 times; Kaeso stopped the session.");
    expect(trippedText({ rule: "errors", count: 6, action: "slow" })).toBe("Got the same error 6 times in a row; Kaeso slowed the session down.");
    expect(trippedText({ rule: "stalls", count: 8, action: "alert" })).toBe("8 replies in a row added nothing; Kaeso sent an alert.");
    expect(trippedText({ rule: "bursts", count: 60, action: "slow" })).toBe("Sent 60 requests in a minute; Kaeso slowed the session down.");
  });

  it("mark the requests that tripped them in the list, the whole story on hover", async () => {
    signedIn();
    projectData();
    logsData({
      rows: [
        logRow({ id: "req_0001", agent_tripped: [{ rule: "repeats", count: 8, action: "stop" }] }),
        logRow({ id: "req_0002", agent_tripped: [{ rule: "bursts", count: 60, action: "slow" }] }),
        logRow({ id: "req_0003", agent_tripped: [{ rule: "stalls", count: 8, action: "alert" }] }),
        logRow({ id: "req_0004" }),
      ],
    });
    const { user } = await renderApp(projectPath("logs"));
    const stopped = await screen.findByText("Session stopped");
    expect(screen.getByText("Session slowed")).toBeInTheDocument();
    expect(screen.getByText("Session flagged")).toBeInTheDocument();
    await hoverReason(user, stopped, /Repeated the same tool calls 8 times; Kaeso stopped the session\./);
  });

  it("say in the inspector what tripped with the request", async () => {
    signedIn();
    projectData();
    logsData({
      rows: [logRow({ agent_tripped: [{ rule: "errors", count: 6, action: "stop" }] })],
      entries: [logEntry({ agent_tripped: [{ rule: "errors", count: 6, action: "stop" }] })],
    });
    await renderApp(projectPath("logs?log=req_0001"));
    const sheet = await screen.findByRole("dialog");
    expect(await within(sheet).findByText("Got the same error 6 times in a row; Kaeso stopped the session.")).toBeInTheDocument();
    expect(within(sheet).getByText("Agent protection")).toBeInTheDocument();
  });
});
