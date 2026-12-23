import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { root } from "~/test/copy";
import { signedIn, whoAmI } from "~/test/fixtures";
import { apiKey, projectData, projectPath } from "~/test/fixtures/project";
import { on, page } from "~/test/network";
import { renderApp } from "~/test/render";

const LLM = "https://llm.example.com";

describe("the model API's own address", () => {
  it("never replaces the install's, which people and agents sign in at", async () => {
    signedIn({ session: whoAmI({ api_url: LLM }) });
    projectData({ keys: [apiKey()] });
    on("GET", "me/agents", page([]));
    const { user, router } = await renderApp(projectPath("keys"));
    await user.click(await screen.findByRole("button", { name: "Connect a coding tool" }));
    const dialog = await screen.findByRole("dialog", { name: "Connect a coding tool" });
    expect(dialog).toHaveTextContent(`kaeso setup --instance ${window.location.origin} `);
    await user.click(within(dialog).getAllByRole("button", { name: "Close" }).at(-1) as HTMLElement);

    await router.navigate({ to: "/settings/account/agents" });
    expect(await screen.findByText(`${window.location.origin}/mcp`)).toBeInTheDocument();
    expect(screen.getByText(`kaeso login ${window.location.origin}`)).toBeInTheDocument();
    expect(document.body).not.toHaveTextContent(LLM);
  });

  it("is chosen in one place, so no page mixes the two up", () => {
    const files = readdirSync(join(root, "src"), { recursive: true })
      .map(String)
      // A window's tabs compare a link with the page they are on, which is neither.
      .filter((f) => /\.tsx?$/.test(f) && !/\.test\.tsx?$/.test(f) && !f.startsWith("test/") && !f.startsWith("shell/tabs/"));
    expect(files.length).toBeGreaterThan(200);
    expect(files.filter((f) => readFileSync(join(root, "src", f), "utf8").includes("location.origin"))).toEqual(["auth/addresses.ts"]);
  });
});
