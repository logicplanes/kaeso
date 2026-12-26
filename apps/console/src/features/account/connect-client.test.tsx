import { beforeEach, describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import { TooltipProvider } from "@logicplanes/kaeso-ui";
import { ConnectClients } from "./connect-client";

const logos = vi.hoisted(() => new Set<string>());
vi.mock("@logicplanes/kaeso-ui", async (original) => ({
  ...(await original<typeof import("@logicplanes/kaeso-ui")>()),
  useHasClientLogo: () => (client: string) => logos.has(client),
}));

const NAMES = ["Claude", "Grok Build", "GitHub Copilot"];
const row = () => {
  render(
    <TooltipProvider>
      <ConnectClients />
    </TooltipProvider>,
  );
  return NAMES.map((name) => screen.getByRole("button", { name: `Add to ${name}` }));
};

describe("the buttons that add Kaeso to a client", () => {
  beforeEach(() => logos.clear());

  it("show the logos alone once every client in the row has one", () => {
    for (const client of ["claude", "cursor", "github-copilot"]) logos.add(client);
    const buttons = row();
    expect(buttons.map((button) => button.textContent)).toEqual(["", "", ""]);
    expect(buttons.map((button) => button.querySelector("[data-client]")?.getAttribute("data-client"))).toEqual(["claude", "cursor", "github-copilot"]);
  });

  it("show every name in words while one client has no logo", () => {
    for (const client of ["claude", "github-copilot"]) logos.add(client);
    const buttons = row();
    expect(buttons.map((button) => button.textContent)).toEqual(NAMES);
    expect(buttons.some((button) => button.querySelector("[data-client]"))).toBe(false);
  });
});
