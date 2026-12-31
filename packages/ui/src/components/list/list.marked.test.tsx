import { useState } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { List, type ListProps } from "./list.js";
import { phone } from "../../../test/phone.js";

const width = (px: number) => vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockReturnValue(px);

const groups = (press?: () => void) => [
  {
    id: "web",
    title: "Web search",
    leading: <i data-testid="mark" />,
    state: <a href="#sign-in">Signed out</a>,
    date: 95,
    end: <button onClick={press}>1 of 2 on</button>,
    items: [
      { id: "a", title: "Read a page", column: "fetch_page", date: 34, end: <input type="checkbox" aria-label="Offer fetch_page" /> },
      { id: "b", title: "sync", column: "", date: 0, end: <input type="checkbox" aria-label="Offer sync" /> },
    ],
  },
  { id: "mail", title: "Mail", leading: <i />, items: [{ id: "c", title: "Send a letter", column: "send" }] },
];
const Tools = (props: Partial<ListProps>) => (
  <List aria-label="Tools" headings={{ title: "What it does", column: "Name", date: "Calls", end: "On" }} columnWidth={160} groups={groups()} {...props} />
);
const cell = (text: string) => screen.getByText(text).closest<HTMLElement>("[role=gridcell]")!;

afterEach(() => {
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

describe("a list whose groups carry a mark", () => {
  it("folds wherever the head is pressed, but for its state and its control", async () => {
    const press = vi.fn();
    render(<Tools groups={groups(press)} />);
    const head = screen.getByRole("button", { name: "Web search" });
    expect(head).toHaveAttribute("aria-expanded", "true");
    // The button lies under the whole line; what has a job of its own lies over it.
    expect(head).toHaveClass("absolute", "inset-0");
    expect(head).toBeEmptyDOMElement();
    expect(screen.getByRole("link", { name: "Signed out" }).closest(".pointer-events-auto")).not.toBeNull();
    await userEvent.click(screen.getByRole("button", { name: "1 of 2 on" }));
    expect(press).toHaveBeenCalledOnce();
    expect(screen.getByText("Read a page")).toBeInTheDocument();
    await userEvent.click(head);
    expect(screen.queryByText("Read a page")).not.toBeInTheDocument();
    expect(head).toHaveAttribute("aria-expanded", "false");
  });

  it("stands the fold before the mark and the figure over the rows' figures", () => {
    render(<Tools />);
    const head = cell("Web search");
    const mark = within(head).getByTestId("mark");
    expect(mark.parentElement?.firstElementChild?.tagName).toBe("svg");
    expect(head.querySelector("[data-list-date]")).toHaveTextContent("95");
    expect(cell("Read a page").querySelector("[data-list-date]")).toHaveTextContent("34");
    expect(screen.getAllByRole("columnheader").map((h) => h.textContent)).toEqual(["What it does", "Name", "Calls", "On"]);
  });

  it("tells whoever holds the folded groups, and folds nothing by itself then", async () => {
    const changed = vi.fn();
    function Held() {
      const [folded, setFolded] = useState<ReadonlySet<string>>(new Set(["mail"]));
      return (
        <Tools
          collapsed={folded}
          onCollapsedChange={(ids) => {
            changed([...ids]);
            if (!ids.has("web")) setFolded(ids);
          }}
        />
      );
    }
    render(<Held />);
    expect(screen.queryByText("Send a letter")).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Web search" }));
    expect(changed).toHaveBeenLastCalledWith(["mail", "web"]);
    expect(screen.getByText("Read a page")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Mail" }));
    expect(changed).toHaveBeenLastCalledWith([]);
    expect(screen.getByText("Send a letter")).toBeInTheDocument();
  });

  it("reaches the head's state and control with the arrow keys", async () => {
    render(<Tools />);
    await userEvent.tab();
    expect(screen.getByRole("button", { name: "Web search" })).toHaveFocus();
    await userEvent.keyboard("{ArrowRight}");
    expect(screen.getByRole("link", { name: "Signed out" })).toHaveFocus();
    await userEvent.keyboard("{ArrowRight}");
    expect(screen.getByRole("button", { name: "1 of 2 on" })).toHaveFocus();
    await userEvent.keyboard("{Escape}{ArrowDown}");
    expect(cell("Read a page")).toHaveFocus();
  });
});

describe("a value in a column of its own", () => {
  it("stands beside the title where there is room, as wide in every row", () => {
    width(1000);
    render(<Tools />);
    const value = screen.getByText("fetch_page");
    expect(value.parentElement).toHaveStyle({ width: "160px" });
    expect(cell("Read a page")).toHaveClass("h-44");
    expect(screen.getByRole("columnheader", { name: "Name" })).toHaveStyle({ width: "160px" });
  });

  it("stands under the title where there isn't, in rows of one height, also without a value", () => {
    width(800);
    render(<Tools />);
    expect(screen.queryByRole("columnheader", { name: "Name" })).not.toBeInTheDocument();
    expect(screen.getByText("fetch_page").parentElement).toContainElement(screen.getByText("Read a page"));
    for (const title of ["Read a page", "sync"]) expect(cell(title)).toHaveClass("min-h-56");
  });

  it("stands under the title on a phone, whose head has its state under the name", () => {
    phone();
    render(<Tools density="comfortable" />);
    expect(screen.queryByRole("columnheader")).not.toBeInTheDocument();
    expect(cell("Web search")).toHaveClass("h-64");
    expect(screen.getByText("Web search").parentElement).toHaveClass("flex-col");
    expect(screen.getByRole("checkbox", { name: "Offer fetch_page" })).toBeInTheDocument();
  });

  it("loads in the same shape", () => {
    render(<Tools groups={[]} loading ghost={{ marks: true, end: true }} />);
    expect(screen.getByRole("grid")).toHaveAttribute("aria-busy", "true");
    expect(screen.getByRole("grid").querySelectorAll(".size-24")).toHaveLength(1);
    expect(screen.getByRole("grid").querySelectorAll(".rounded-pill")).toHaveLength(6);
  });

  it("has no headings when there is nothing to list", () => {
    width(1000);
    render(<Tools groups={[]} ghost={{ marks: true, end: true }} empty="No tools match" />);
    expect(screen.getByRole("heading", { name: "No tools match" })).toBeInTheDocument();
    expect(screen.queryByRole("columnheader")).not.toBeInTheDocument();
  });

  it("has its badges beside the title, or on the line under it where columns have no room", () => {
    const badged = [{ id: "a", title: "Delete a page", column: "delete_page", badges: <b>Destructive</b> }];
    width(1000);
    const { unmount } = render(<Tools groups={undefined} items={badged} />);
    expect(screen.getByText("Destructive").parentElement!.parentElement).toContainElement(screen.getByText("Delete a page"));
    unmount();
    width(800);
    render(<Tools groups={undefined} items={[...badged, { id: "b", title: "sync", column: "", badges: <b>Waits</b> }]} />);
    const line = screen.getByText("Destructive").parentElement!.parentElement!;
    expect(line).toHaveTextContent("delete_pageDestructive");
    expect(line).not.toContainElement(screen.getByText("Delete a page"));
    expect(screen.getByText("Waits").parentElement!.parentElement).toHaveTextContent(/^Waits$/);
  });

  it("puts a head's state under its title where columns have no room", () => {
    width(800);
    render(<Tools />);
    expect(screen.getByText("Web search").parentElement).toHaveClass("flex-col");
  });

  it("lets a sentence take two lines on a phone where it is asked to, and only there", () => {
    const items = [{ id: "a", title: <span>A sentence people choose by</span> }];
    const title = () => screen.getByText("A sentence people choose by").parentElement!;
    const { unmount } = render(<Tools groups={undefined} items={items} wrapTitle />);
    expect(title()).toHaveClass("truncate");
    unmount();
    phone();
    render(<Tools groups={undefined} items={items} wrapTitle />);
    expect(title()).not.toHaveClass("truncate");
  });
});
