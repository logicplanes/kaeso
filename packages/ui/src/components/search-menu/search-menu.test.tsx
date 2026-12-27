import { describe, expect, it, vi } from "vitest";
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { icons } from "../../icons/vocabulary.js";
import { SearchMenu } from "./search-menu.js";

const groups = [
  {
    id: "who",
    label: "Sent by",
    items: [
      { value: "key", label: "Key", icon: icons.key },
      { value: "member", label: "Member", keywords: ["person"] },
    ],
  },
  { id: "how", label: "Outcome and cost", items: [{ value: "status", label: "Status" }] },
];

function setup() {
  const onSelect = vi.fn();
  render(
    <SearchMenu
      trigger={<button>Add filter</button>}
      title="Add filter"
      placeholder="Find a filter"
      emptyText="No filter by that name"
      groups={groups}
      onSelect={onSelect}
    />,
  );
  return { user: userEvent.setup(), onSelect };
}

describe("SearchMenu", () => {
  it("opens on its search, narrows its groups as someone types and takes the first match on Enter", async () => {
    const { user, onSelect } = setup();
    await user.click(screen.getByRole("button", { name: "Add filter" }));
    const search = await screen.findByRole("combobox", { name: "Find a filter" });
    await waitFor(() => expect(search).toHaveFocus());
    const list = screen.getByRole("listbox", { name: "Add filter" });
    expect(within(within(list).getByRole("group", { name: "Sent by" })).getAllByRole("option")).toHaveLength(2);
    await user.type(search, "person");
    expect(
      within(list)
        .getAllByRole("option")
        .map((o) => o.textContent),
    ).toEqual(["Member"]);
    expect(within(list).queryByRole("group", { name: "Outcome and cost" })).toBeNull();
    await user.keyboard("{Enter}");
    expect(onSelect).toHaveBeenCalledExactlyOnceWith("member");
    await waitFor(() => expect(screen.queryByRole("listbox")).toBeNull());
    expect(screen.getByRole("button", { name: "Add filter" })).toHaveFocus();
  });

  it("says when nothing matches, and starts empty the next time", async () => {
    const { user } = setup();
    await user.click(screen.getByRole("button", { name: "Add filter" }));
    await user.type(await screen.findByRole("combobox", { name: "Find a filter" }), "zebra");
    expect(screen.getAllByText("No filter by that name").length).toBeGreaterThan(0);
    await user.keyboard("{Escape}");
    if (screen.queryByRole("listbox")) await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("listbox")).toBeNull());
    await user.click(screen.getByRole("button", { name: "Add filter" }));
    expect(await screen.findByRole("combobox", { name: "Find a filter" })).toHaveValue("");
    expect(screen.getAllByRole("option")).toHaveLength(3);
  });

  it("stands open in its place without taking the focus", () => {
    render(<SearchMenu inline trigger={<button>Add filter</button>} title="Add filter" groups={groups} onSelect={() => {}} />);
    expect(screen.getAllByRole("option")).toHaveLength(3);
    expect(document.body).toHaveFocus();
  });
});
