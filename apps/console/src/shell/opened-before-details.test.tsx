import { screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { signedIn } from "~/test/fixtures";
import { apiKey, projectData, projectMember, projectPath } from "~/test/fixtures/project";
import { logEntry, logRow, logsData } from "~/test/fixtures/project-logs";
import { on } from "~/test/network";
import { renderApp } from "~/test/render";
import { readRecent } from "./recent";

// The details' code never arrives here, as in a sheet that is closed before it does.
const never = vi.hoisted(() => () => new Promise<never>(() => {}));
vi.mock("~/features/project/keys/key-body", never);
vi.mock("~/features/project/members/member-body", never);
vi.mock("~/features/project/logs/log-body", never);

beforeEach(() => localStorage.clear());
afterEach(() => localStorage.clear());

it.each([
  { what: "a key", page: "keys", row: /checkout-web/, sheet: "checkout-web", recent: { kind: "key", label: "checkout-web" } },
  { what: "a member", page: "members", row: /Grace Hopper/, sheet: "Grace Hopper", recent: { kind: "member", label: "Grace Hopper" } },
  {
    what: "a request",
    page: "logs",
    row: /gpt-5\.4-mini/,
    sheet: /gpt-5\.4-mini/,
    recent: { kind: "request", label: expect.stringContaining("gpt-5.4-mini") as string },
  },
])("lists $what under Recent when its sheet is closed before the details' code is there", async ({ page, row, sheet, recent }) => {
  signedIn();
  projectData({ keys: [apiKey()], members: [projectMember()] });
  on("GET", "orgs/:org/projects/:project/keys/:key", apiKey());
  on("GET", "orgs/:org/projects/:project/members/:user", projectMember());
  logsData({ rows: [logRow()], entries: [logEntry()] });
  const { user } = await renderApp(projectPath(page));
  const [cell] = within(await screen.findByRole("row", { name: row })).getAllByRole("gridcell");
  await user.click(cell as HTMLElement);
  const opened = await screen.findByRole("dialog", { name: sheet });
  expect(within(opened).getByRole("status")).toBeInTheDocument();
  await waitFor(() => expect(readRecent()).toEqual([expect.objectContaining(recent)]));
  await user.keyboard("{Escape}");
  await waitFor(() => expect(screen.queryByRole("dialog", { name: sheet })).not.toBeInTheDocument());
  expect(readRecent()).toEqual([expect.objectContaining(recent)]);
});
