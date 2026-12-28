import { describe, expect, it } from "vitest";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { LocaleProvider } from "../../i18n/index.js";
import de from "../../i18n/locales/de.js";
import { ParameterList } from "./parameter-list.js";

const rows = () => screen.getAllByRole("listitem").map((li) => li.textContent);

describe("ParameterList", () => {
  it("says of each entry its name, its type, whether it is needed and what it means", () => {
    render(
      <ParameterList
        aria-label="What it takes"
        items={[
          { name: "query", type: "text", required: true, fallback: "ignored", description: "What to look for." },
          { name: "results", type: "whole number", fallback: "8" },
          { name: "empty", fallback: "" },
          { name: "note" },
        ]}
      />,
    );
    expect(screen.getByRole("list", { name: "What it takes" })).toBeInTheDocument();
    expect(rows()).toEqual(["querytextRequiredWhat to look for.", "resultswhole numberDefault 8", "emptyDefault ", "noteOptional"]);
    expect(screen.queryByRole("button")).not.toBeInTheDocument();
  });

  it("shows the values of a choice, and how many more there are", () => {
    render(<ParameterList aria-label="x" items={[{ name: "size", values: Array.from({ length: 15 }, (_, i) => `v${i}`) }]} />);
    expect(screen.getByText("v11")).toBeInTheDocument();
    expect(screen.queryByText("v12")).not.toBeInTheDocument();
    expect(screen.getByText("and 3 more")).toBeInTheDocument();
  });

  it("opens the fields of an object in their place", async () => {
    render(
      <ParameterList
        aria-label="x"
        items={[
          {
            name: "sort",
            type: "object",
            fields: [
              { name: "by", required: true },
              { name: "then", fields: [{ name: "deep" }] },
            ],
          },
        ]}
      />,
    );
    const open = screen.getByRole("button", { name: "Fields of sort" });
    expect(open).toHaveTextContent("2 fields");
    expect(screen.queryByText("by")).not.toBeInTheDocument();
    await userEvent.click(open);
    expect(open).toHaveAttribute("aria-expanded", "true");
    const inner = screen.getByRole("list", { name: "Fields of sort" });
    expect(open).toHaveAttribute("aria-controls", inner.id);
    await userEvent.click(within(inner).getByRole("button", { name: "Fields of then" }));
    expect(screen.getByText("deep")).toBeInTheDocument();
    await userEvent.click(open);
    expect(screen.queryByText("by")).not.toBeInTheDocument();
  });

  it("shows the first of many, then all, and leaves the keyboard at the first that came", async () => {
    const items = Array.from({ length: 60 }, (_, i) => ({ name: `f${i}` }));
    render(<ParameterList aria-label="x" items={items} />);
    expect(rows()).toHaveLength(20);
    await userEvent.click(screen.getByRole("button", { name: "Show all 60" }));
    expect(rows()).toHaveLength(60);
    expect(screen.getAllByRole("listitem")[20]).toHaveFocus();
    expect(screen.queryByRole("button")).not.toBeInTheDocument();
  });

  it("hides nothing behind a button for one entry more", () => {
    render(<ParameterList aria-label="x" initial={2} items={[{ name: "a" }, { name: "b" }, { name: "c" }]} />);
    expect(rows()).toHaveLength(3);
  });

  it("speaks the language of its provider", () => {
    render(
      <LocaleProvider locale="de" messages={de}>
        <ParameterList aria-label="x" items={[{ name: "a", required: true, fields: [{ name: "b" }] }]} />
      </LocaleProvider>,
    );
    expect(rows()[0]).toContain("Erforderlich");
    expect(screen.getByRole("button", { name: "Felder von a" })).toHaveTextContent("1 Feld");
  });
});
