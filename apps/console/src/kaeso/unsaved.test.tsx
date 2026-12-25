import { act, screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { signedIn } from "~/test/fixtures";
import { externalSource, projectData, projectPath } from "~/test/fixtures/project";
import { on } from "~/test/network";
import { renderApp } from "~/test/render";

const SOURCES = "orgs/:org/projects/:project/sources";
const KEY = "sk-kso-src-NeWkEyNeWkEyNeWkEyNeWkEyNeWkEyNeWkEyNeWkEyNeWk";

async function withKeyShown() {
  signedIn();
  projectData();
  const source = externalSource({ id: "src_new", status: "waiting", activity: [] });
  on("POST", SOURCES, { source, key: KEY });
  on("GET", `${SOURCES}/:source`, source);
  const app = await renderApp(projectPath("sources?add=true"));
  const dialog = await screen.findByRole("dialog", { name: /Add source/ });
  await app.user.click(within(dialog).getByRole("button", { name: "Continue" }));
  await app.user.click(await within(dialog).findByRole("button", { name: "Add source" }));
  await screen.findByRole("textbox", { name: /^Key for/ });
  return app;
}

const question = () => screen.findByRole("alertdialog", { name: "Did you copy the key?" });
const path = (app: { router: { state: { location: { pathname: string } } } }) => app.router.state.location.pathname;

function reloadAsks(): boolean {
  const leaving = new Event("beforeunload", { cancelable: true });
  window.dispatchEvent(leaving);
  return leaving.defaultPrevented;
}

describe("a secret that is shown once", () => {
  it("asks before another page takes its place, and stays when the person goes back to it", async () => {
    const app = await withKeyShown();
    expect(reloadAsks()).toBe(true);
    act(() => void app.router.navigate({ href: projectPath("limits") }));
    await app.user.click(within(await question()).getByRole("button", { name: "Go back" }));
    await waitFor(() => expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument());
    expect(path(app)).toBe(projectPath("sources"));
    expect(screen.getByRole("textbox", { name: /^Key for/ })).toHaveTextContent(KEY);

    act(() => void app.router.navigate({ href: projectPath("limits") }));
    await app.user.click(within(await question()).getByRole("button", { name: "Close without copying" }));
    await waitFor(() => expect(path(app)).toBe(projectPath("limits")));
  });

  it("lets another page take its place once it was copied", async () => {
    const app = await withKeyShown();
    await app.user.click(screen.getByRole("button", { name: "Copy key" }));
    expect(reloadAsks()).toBe(false);
    act(() => void app.router.navigate({ href: projectPath("limits") }));
    await waitFor(() => expect(path(app)).toBe(projectPath("limits")));
    expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument();
  });

  // Safari renders "Key copied" on the button before the dialog around it, so a quick Escape comes in between.
  it("takes an Escape right after the copy, before anything has rendered, as copied", async () => {
    const app = await withKeyShown();
    const key = screen.getByRole("textbox", { name: /^Key for/ });
    await app.user.click(key);
    act(() => {
      key.dispatchEvent(new Event("copy", { bubbles: true }));
      key.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    });
    await waitFor(() => expect(key).not.toBeInTheDocument());
    expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument();
  });
});
