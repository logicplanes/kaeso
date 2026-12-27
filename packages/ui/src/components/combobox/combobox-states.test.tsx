import { useState } from "react";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { SettingsGroup, SettingsRow } from "../settings/settings.js";
import { Combobox, type ComboboxOption } from "./combobox.js";
import { resultsOf } from "./results.js";

const face = (name: string) => <img alt="" data-testid={`face of ${name}`} />;
const PEOPLE: ComboboxOption[] = [
  { value: "u1", label: "Ada Okafor", description: "ada@example.com", leading: face("Ada") },
  { value: "u2", label: "Lin Park", description: "lin@example.com", leading: face("Lin") },
  { value: "u3", label: "Tomás Ruiz", description: "tomas@example.com", leading: face("Tomás") },
];
const ZONES: ComboboxOption[] = [
  { value: "UTC", label: "UTC", meta: "GMT+0" },
  { value: "America/New_York", label: "America/New_York", meta: "GMT-4" },
  { value: "Europe/Berlin", label: "Europe/Berlin", meta: "GMT+2" },
];
const input = () => screen.getByRole<HTMLInputElement>("combobox", { name: "Member" });
const frame = () => input().closest<HTMLElement>(".material-field")!;
const list = () => screen.queryByRole("listbox");
const rows = async () => (await screen.findAllByRole("option")).map((o) => o.textContent);

describe("typing over a chosen name", () => {
  it("marks the whole name when a press opens the list, so what is typed takes its place", async () => {
    render(<Combobox aria-label="Member" options={PEOPLE} defaultValue="u1" />);
    await userEvent.click(input());
    expect([input().selectionStart, input().selectionEnd]).toEqual([0, "Ada Okafor".length]);
    await userEvent.keyboard("lin");
    expect(input()).toHaveValue("lin");
    await waitFor(async () => expect(await rows()).toEqual(["Lin Parklin@example.com"]));
  });

  it("starts a new search when one types on after choosing, and not where one put the cursor inside the name", async () => {
    render(<Combobox aria-label="Member" options={PEOPLE} />);
    await userEvent.type(input(), "ada{Enter}");
    expect(input()).toHaveValue("Ada Okafor");
    await userEvent.keyboard("l");
    expect(input()).toHaveValue("l");
    await userEvent.keyboard("{Escape}");
    await waitFor(() => expect(input()).toHaveValue("Ada Okafor"));
    input().setSelectionRange(3, 3);
    await userEvent.keyboard("m");
    expect(input()).toHaveValue("Adam Okafor");
  });

  it("replaces the chosen name with what is pasted", async () => {
    render(<Combobox aria-label="Member" options={PEOPLE} defaultValue="u1" />);
    input().focus();
    input().setSelectionRange(10, 10);
    await userEvent.paste("lin@example.com");
    expect(input()).toHaveValue("lin@example.com");
  });

  it("says again what is chosen when one leaves it emptied and the choice was kept", async () => {
    const onChange = vi.fn();
    render(<Combobox aria-label="Member" options={PEOPLE} value="u1" onValueChange={onChange} />);
    await userEvent.tab();
    await userEvent.keyboard("{Backspace}");
    expect(onChange).toHaveBeenCalledWith(null);
    expect(input()).toHaveValue("");
    await userEvent.tab();
    await waitFor(() => expect(input()).toHaveValue("Ada Okafor"));
  });

  it("follows a value set from outside after it was emptied", async () => {
    function Filter() {
      const [value, setValue] = useState<string | null>("u1");
      return (
        <>
          <Combobox aria-label="Member" options={PEOPLE} value={value} onValueChange={(v: string | null) => setValue(v)} />
          <button onClick={() => setValue("u2")}>Lin</button>
        </>
      );
    }
    render(<Filter />);
    await userEvent.clear(input());
    expect(input()).toHaveValue("");
    fireEvent.click(screen.getByRole("button", { name: "Lin" }));
    expect(input()).toHaveValue("Lin Park");
  });
});

describe("what a search finds", () => {
  const found = (options: ComboboxOption[], query: string) => resultsOf(options, query, null).shown.map((o) => o.label);
  it("looks at everything a row says, without accents, whatever parts the words", () => {
    expect(found(PEOPLE, "ada@")).toEqual(["Ada Okafor"]);
    expect(found(PEOPLE, "tomas")).toEqual(["Tomás Ruiz"]);
    expect(found(ZONES, "new york")).toEqual(["America/New_York"]);
    expect(found(ZONES, "GMT+2")).toEqual(["Europe/Berlin"]);
  });
  it("puts the best match first, and goes by a value nobody sees only when no row says it", () => {
    const options = [
      { value: "a", label: "Internal checkout" },
      { value: "b", label: "Checkout" },
      { value: "usr_checkout9", label: "Lin Park" },
    ];
    expect(found(options, "checkout")).toEqual(["Checkout", "Internal checkout"]);
    expect(found(options, "checkout9")).toEqual(["Lin Park"]);
  });
  it("lists what is chosen first when it stands beyond what a list shows", () => {
    const many = Array.from({ length: 150 }, (_, i) => ({ value: `z${i}`, label: `Zone ${i}` }));
    const { shown, hidden } = resultsOf(many, "", many[120]!);
    expect(shown).toHaveLength(100);
    expect(shown.slice(0, 2).map((o) => o.label)).toEqual(["Zone 120", "Zone 0"]);
    expect(hidden).toBe(50);
    expect(resultsOf(many, "", many[5]!).shown[0]).toBe(many[0]);
  });
});

describe("what stands at its start", () => {
  it("is a magnifier while nothing is chosen, then the chosen one's picture, and the magnifier again while one searches", async () => {
    render(<Combobox aria-label="Member" options={PEOPLE} />);
    const start = () => frame().firstElementChild!;
    expect(start().tagName).toBe("svg");
    await userEvent.type(input(), "lin{Enter}");
    expect(within(frame()).getByTestId("face of Lin")).toBeInTheDocument();
    await userEvent.keyboard("a");
    expect(within(frame()).queryByTestId("face of Lin")).toBeNull();
    expect(frame().querySelectorAll("svg")).toHaveLength(2);
  });
  it("is nothing in a bar, where a magnifier would be one more search of the list", () => {
    render(<Combobox size="sm" aria-label="Member" options={PEOPLE} />);
    expect(frame().querySelectorAll("svg")).toHaveLength(1);
  });
  it("is nothing while the list only takes what one adds, such as email domains", () => {
    render(<Combobox multiple aria-label="Member" options={[]} onCreate={() => {}} />);
    expect(frame().querySelectorAll("svg")).toHaveLength(1);
  });
});

describe("taking a choice back", () => {
  it("has a cross in the arrow's place once something is chosen, and keeps the focus in the field", async () => {
    const onChange = vi.fn();
    const onSearch = vi.fn();
    render(<Combobox aria-label="Member" clearable options={PEOPLE} defaultValue="u1" onValueChange={onChange} onInputValueChange={onSearch} />);
    expect(screen.queryByRole("button", { name: "Show options" })).toBeNull();
    await userEvent.click(screen.getByRole("button", { name: "Clear" }));
    expect(onChange).toHaveBeenCalledExactlyOnceWith(null);
    expect(input()).toHaveValue("");
    expect(input()).toHaveFocus();
    expect(onSearch).not.toHaveBeenCalled();
    expect(screen.getByRole("button", { name: "Show options" })).toBeInTheDocument();
  });
  it("comes by itself in an optional field, and nowhere it wasn't asked for", () => {
    const { rerender } = render(<Combobox label="Member" optional options={PEOPLE} defaultValue="u1" />);
    expect(screen.getByRole("button", { name: "Clear" })).toBeInTheDocument();
    rerender(<Combobox label="Member" options={PEOPLE} defaultValue="u1" />);
    expect(screen.queryByRole("button", { name: "Clear" })).toBeNull();
  });
});

describe("a combobox that can't be changed right now", () => {
  it("keeps look, name and focus while its choice is saved, and works again afterwards", async () => {
    const onChange = vi.fn();
    const field = (busy: boolean) => <Combobox aria-label="Member" clearable options={PEOPLE} value="u1" busy={busy} onValueChange={onChange} />;
    const { rerender } = render(field(false));
    input().focus();
    rerender(field(true));
    expect(input()).toHaveFocus();
    expect(input()).toHaveAttribute("aria-busy", "true");
    expect(input()).toBeEnabled();
    await userEvent.keyboard("{ArrowDown}lin{Enter}");
    await userEvent.click(input());
    await userEvent.click(screen.getByRole("button", { name: "Clear" }));
    expect(list()).toBeNull();
    expect(input()).toHaveValue("Ada Okafor");
    expect(onChange).not.toHaveBeenCalled();
    await waitFor(() => expect(frame().querySelector(".k-spinner")).not.toBeNull());
    rerender(field(false));
    await userEvent.keyboard("{ArrowDown}");
    expect(await screen.findByRole("listbox")).toBeInTheDocument();
  });

  it("is read without an arrow, and its chips without crosses", async () => {
    const { rerender } = render(<Combobox aria-label="Member" options={PEOPLE} defaultValue="u1" readOnly />);
    expect(input()).toHaveAttribute("readonly");
    expect(within(frame()).queryByRole("button")).toBeNull();
    await userEvent.click(input());
    await userEvent.keyboard("{ArrowDown}");
    expect(list()).toBeNull();
    rerender(<Combobox key="several" multiple aria-label="Member" options={PEOPLE} defaultValue={["u1", "u2"]} readOnly />);
    expect(screen.getByLabelText("Lin Park")).toBeInTheDocument();
    expect(within(frame()).queryByRole("button")).toBeNull();
    await userEvent.click(input());
    await userEvent.keyboard("{Backspace}");
    expect(screen.getByLabelText("Lin Park")).toBeInTheDocument();
  });

  it("says why it is off: under its label, or as a tooltip where it has none", async () => {
    const why = "Set for the whole instance.";
    const { rerender } = render(<Combobox label="Member" options={PEOPLE} defaultValue="u1" disabled disabledReason={why} />);
    expect(screen.getByText(why)).toBeVisible();
    expect(input()).toHaveAccessibleDescription(why);
    rerender(<Combobox aria-label="Member" options={PEOPLE} defaultValue="u1" disabled disabledReason={why} />);
    expect(input()).toHaveAttribute("aria-disabled", "true");
    await userEvent.tab();
    expect(input()).toHaveFocus();
    expect(await screen.findByRole("tooltip")).toHaveTextContent(why);
    await userEvent.keyboard("{ArrowDown}lin");
    expect(list()).toBeNull();
    expect(input()).toHaveValue("Ada Okafor");
  });
});

describe("any text as the value", () => {
  const paths = ["/v1/responses", "/v1/messages"].map((p) => ({ value: p, label: p }));
  it("takes what is typed, sends it in a form and never puts a suggestion in its place by itself", async () => {
    const onChange = vi.fn();
    const { container } = render(<Combobox freeText aria-label="Member" name="path" options={paths} onValueChange={onChange} />);
    await userEvent.type(input(), "/v1/res{Enter}");
    expect(onChange).toHaveBeenLastCalledWith("/v1/res");
    expect(input()).toHaveValue("/v1/res");
    expect(container.querySelector('input[name="path"]')).toHaveValue("/v1/res");
  });
  it("lists every suggestion when opened, the fitting ones while typing, and writes the chosen one's value", async () => {
    const onChange = vi.fn();
    render(<Combobox freeText aria-label="Member" options={paths} defaultValue="/v1/messages" onValueChange={onChange} />);
    await userEvent.click(input());
    expect(await rows()).toEqual(["/v1/responses", "/v1/messages"]);
    await userEvent.clear(input());
    await userEvent.type(input(), "resp");
    await waitFor(async () => expect(await rows()).toEqual(["/v1/responses"]));
    await userEvent.click(screen.getByRole("option"));
    expect(onChange).toHaveBeenLastCalledWith("/v1/responses");
    expect(input()).toHaveValue("/v1/responses");
  });
  it("has no arrow where there is nothing to suggest", () => {
    render(<Combobox freeText aria-label="Member" options={[]} />);
    expect(within(frame()).queryByRole("button")).toBeNull();
  });
});

describe("where its list lies", () => {
  it("ends on the row's edge at the end of a settings row, and starts under the field elsewhere", async () => {
    const field = <Combobox aria-label="Member" options={PEOPLE} />;
    const side = async () => {
      await userEvent.click(input());
      return (await screen.findByRole("listbox")).closest("[data-align]")!.getAttribute("data-align");
    };
    const { unmount } = render(
      <SettingsGroup>
        <SettingsRow title="Owner" control={field} />
      </SettingsGroup>,
    );
    expect(await side()).toBe("end");
    unmount();
    render(field);
    expect(await side()).toBe("start");
  });
});
