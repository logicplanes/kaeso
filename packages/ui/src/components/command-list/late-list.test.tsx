import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";
import { SearchMenu } from "../search-menu/search-menu.js";
import { Button } from "../button/button.js";

const server = vi.hoisted(() => ({ gone: true }));
vi.mock("./command-list.js", async (original) => {
  if (server.gone) throw new TypeError("Failed to fetch dynamically imported module");
  return original();
});

it("says when the code of a list couldn't load, and tries again", async () => {
  const user = userEvent.setup();
  render(
    <SearchMenu
      title="Add filter"
      trigger={<Button>Add filter</Button>}
      groups={[{ id: "all", items: [{ value: "key", label: "Key" }] }]}
      onSelect={() => {}}
    />,
  );
  await user.click(screen.getByRole("button", { name: "Add filter" }));
  expect(await screen.findByText("Couldn't load these rows")).toBeInTheDocument();
  server.gone = false;
  await user.click(screen.getByRole("button", { name: "Try again" }));
  expect(await screen.findByRole("option", { name: "Key" })).toBeInTheDocument();
});
