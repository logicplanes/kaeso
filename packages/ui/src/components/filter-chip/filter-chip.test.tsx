import { afterEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { FilterChip } from "./filter-chip.js";
import { Menu } from "@logicplanes/taso/menu";
import { Toolbar } from "@logicplanes/taso/toolbar";
import { phone } from "../../../test/phone.js";

afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
});

const MODELS = [
  "gpt-5.4-mini",
  "gpt-5.4-nano",
  "gpt-5.6",
  "gpt-6-luna",
  "gpt-6-sol",
  "claude-haiku-5-5",
  "claude-opus-5-5",
  "claude-sonnet-5-5",
  "text-embedding-3-small",
  "gpt-image-2",
  "gpt-transcribe",
];

describe("FilterChip", () => {
  it("goes with a tap anywhere on a phone, elsewhere only by its button, and never because its values still load", () => {
    const flag = <FilterChip property="Agents" operator="is" value="yes" onRemove={() => {}} />;
    const { rerender } = render(flag);
    const remove = () => screen.getByRole("button", { name: "Remove the Agents filter" });
    expect(remove()).toHaveClass("relative");
    expect(screen.getAllByRole("button")).toHaveLength(1);
    phone();
    rerender(<FilterChip key="phone" property="Agents" operator="is" value="yes" onRemove={() => {}} />);
    expect(remove()).not.toHaveClass("relative");
    // Its values are on their way, so a tap on it means to choose one.
    rerender(<FilterChip key="loading" property="Agents" operator="is" loading onRemove={() => {}} />);
    expect(remove()).toHaveClass("relative");
    expect(screen.getByRole("group", { name: "Filter: Agents" })).toHaveAttribute("aria-busy", "true");
    expect(screen.getByRole("group", { name: "Filter: Agents" })).toHaveTextContent("Agents is …");
    vi.restoreAllMocks();
  });

  it("marks what the list is filtered by for paper, not the button that takes the filter away", () => {
    render(
      <FilterChip property="Status" operator="is" operators={["is", "is not"]} value="2xx" values={[{ value: "2xx", label: "2xx" }]} onRemove={() => {}} />,
    );
    expect(screen.getAllByRole("button").map((b) => b.hasAttribute("data-prints"))).toEqual([true, true, false]);
  });

  it("opens its values when a filter is just added, and searches a long list", async () => {
    render(<FilterChip property="Model" operator="is" value="any" values={MODELS.map((m) => ({ value: m, label: m }))} defaultValuesOpen />);
    const search = await screen.findByRole("combobox", { name: "Search model values" });
    fireEvent.change(search, { target: { value: "claude" } });
    expect(screen.getAllByRole("option").map((i) => i.textContent)).toEqual(["claude-haiku-5-5", "claude-opus-5-5", "claude-sonnet-5-5"]);
    fireEvent.change(search, { target: { value: "nothing" } });
    expect(screen.queryAllByRole("option")).toHaveLength(0);
    expect(screen.getByText("No values match")).toBeInTheDocument();
  });
  it("opens its values once they have loaded, unless that isn't wanted any more", async () => {
    const values = [{ value: "200", label: "200" }];
    const { rerender, unmount } = render(<FilterChip property="Status" values={[]} loading defaultValuesOpen />);
    rerender(<FilterChip property="Status" values={values} defaultValuesOpen />);
    expect(await screen.findByRole("menuitemradio", { name: "200" })).toBeInTheDocument();
    unmount();
    const other = render(<FilterChip property="Status" values={[]} loading defaultValuesOpen />);
    other.rerender(<FilterChip property="Status" values={values} />);
    expect(screen.queryByRole("menuitemradio")).toBeNull();
  });
  it("matches a rich label by its text value", async () => {
    const values = MODELS.map((m) => ({ value: m, label: <b>{m.toUpperCase()}</b>, textValue: `Display ${m}` }));
    render(<FilterChip property="Model" operator="is" value="any" values={values} defaultValuesOpen />);
    fireEvent.change(await screen.findByRole("combobox"), { target: { value: "display gpt-6" } });
    expect(
      screen
        .getAllByRole("option")
        .slice(0, 2)
        .map((o) => o.textContent),
    ).toEqual(["GPT-6-LUNA", "GPT-6-SOL"]);
  });
  it("keeps a short list without a search", async () => {
    render(
      <FilterChip
        property="Status"
        operator="is"
        value="any"
        values={[
          { value: "200", label: "200" },
          { value: "429", label: "429" },
        ]}
        defaultValuesOpen
      />,
    );
    await screen.findAllByRole("menuitemradio");
    expect(screen.queryByRole("combobox")).toBeNull();
  });
  it("takes the first value found with Enter, from the search it opens with", async () => {
    const onSelectedChange = vi.fn();
    render(
      <FilterChip
        property="Model"
        operator="is"
        values={MODELS.map((m) => ({ value: m, label: m }))}
        onSelectedChange={onSelectedChange}
        onRemove={() => {}}
      />,
    );
    await userEvent.click(screen.getByRole("button", { name: "Model is any" }));
    const search = await screen.findByRole("combobox", { name: "Search model values" });
    await waitFor(() => expect(search).toHaveFocus());
    await userEvent.keyboard("opus{Backspace}{Enter}");
    expect(onSelectedChange).toHaveBeenCalledWith(["claude-opus-5-5"]);
    await waitFor(() => expect(screen.getByRole("button", { name: "Model is any" })).toHaveFocus());
  });
  it("puts focus on its value when the values it opened with close, not on the page", async () => {
    function Adding() {
      const [added, setAdded] = useState(false);
      return added ? (
        <FilterChip property="Model" operator="is" value="any" values={MODELS.map((m) => ({ value: m, label: m }))} defaultValuesOpen />
      ) : (
        <button type="button" onClick={() => setAdded(true)}>
          Model
        </button>
      );
    }
    render(<Adding />);
    const add = screen.getByRole("button", { name: "Model" });
    add.focus();
    fireEvent.click(add);
    const search = await screen.findByRole("combobox", { name: "Search model values" });
    fireEvent.keyDown(search, { key: "Escape" });
    await waitFor(() => expect(screen.queryByRole("menu")).toBeNull());
    await waitFor(() => expect(document.activeElement).toBe(screen.getByRole("button", { name: "Model is any" })));
  });
  it("keeps the focus in its search when it's added from a menu that then closes", async () => {
    function Adding() {
      const [added, setAdded] = useState(false);
      return (
        <>
          <Menu>
            <Menu.Trigger>
              <button type="button">Add filter</button>
            </Menu.Trigger>
            <Menu.Content>
              <Menu.Item onClick={() => setAdded(true)}>Model</Menu.Item>
            </Menu.Content>
          </Menu>
          {added && <FilterChip property="Model" operator="is" value="any" values={MODELS.map((m) => ({ value: m, label: m }))} defaultValuesOpen />}
        </>
      );
    }
    vi.useFakeTimers();
    render(<Adding />);
    fireEvent.click(screen.getByRole("button", { name: "Add filter" }));
    await act(() => vi.runAllTimersAsync());
    fireEvent.click(screen.getByRole("menuitem", { name: "Model" }));
    await act(() => vi.runAllTimersAsync());
    expect(document.activeElement).toBe(screen.getByRole("combobox", { name: "Search model values" }));
    expect(screen.queryByRole("menu")).toBeNull();
  });
  it("toggles several values with rich labels in a long list", async () => {
    const onSelectedChange = vi.fn();
    const values = Array.from({ length: 60 }, (_, i) => ({ value: `m${i}`, label: <b>{`model-${i}`}</b>, textValue: `model-${i}` }));
    render(
      <FilterChip
        property="Model"
        operator="is"
        value="any"
        values={values}
        selected={["m1"]}
        multiple
        onSelectedChange={onSelectedChange}
        defaultValuesOpen
      />,
    );
    await screen.findByRole("listbox", { name: "Model" });
    fireEvent.click(screen.getByRole("option", { name: "model-2" }));
    expect(onSelectedChange).toHaveBeenLastCalledWith(["m1", "m2"]);
    fireEvent.click(screen.getByRole("option", { name: "model-1" }));
    expect(onSelectedChange).toHaveBeenLastCalledWith([]);
    expect(screen.getByRole("listbox", { name: "Model" })).toBeInTheDocument();
  });

  it("captions groups in a short list too", async () => {
    const values = [
      { value: "anthropic", label: "Anthropic", group: "Connected" },
      { value: "deepseek", label: "DeepSeek", group: "Other providers" },
      { value: "groq", label: "Groq", group: "Other providers" },
    ];
    render(<FilterChip property="Provider" operator="is" value="any" values={values} defaultValuesOpen />);
    const other = await screen.findByRole("group", { name: "Other providers" });
    expect(other).toContainElement(screen.getByRole("menuitemradio", { name: "Groq" }));
    expect(screen.getByRole("group", { name: "Connected" })).toContainElement(screen.getByRole("menuitemradio", { name: "Anthropic" }));
  });

  it("opens a long list as a grouped, searchable list that renders only what is in view", async () => {
    const onSelectedChange = vi.fn();
    const values = Array.from({ length: 600 }, (_, i) => ({ value: `m${i}`, label: `model-${i}`, group: i % 2 ? "Anthropic" : "OpenAI" }));
    render(<FilterChip property="Model" operator="is" value="any" values={values} selected={["m3"]} onSelectedChange={onSelectedChange} defaultValuesOpen />);
    const list = await screen.findByRole("listbox", { name: "Model" });
    expect(screen.getAllByRole("option").length).toBeLessThan(80);
    expect(screen.getByRole("group", { name: "OpenAI" })).toBeInTheDocument();
    expect(screen.getByRole("option", { name: "model-3" })).toHaveAttribute("aria-selected", "true");
    fireEvent.change(screen.getByRole("combobox", { name: "Search model values" }), { target: { value: "model-599" } });
    expect(screen.getAllByRole("option").map((o) => o.textContent)).toEqual(["model-599"]);
    fireEvent.click(screen.getByRole("option", { name: "model-599" }));
    expect(onSelectedChange).toHaveBeenCalledWith(["m599"]);
    await waitFor(() => expect(list).not.toBeInTheDocument());
  });
  it("opens ready-made groups with their marks as a searchable list as wide as asked", async () => {
    const onSelectedChange = vi.fn();
    const onOpen = vi.fn();
    const groups = [
      { id: "mistral", label: "Mistral", leading: <span>M</span>, items: [{ value: "mistral-small-latest", label: "Mistral Small" }] },
      { id: "groq", label: "Groq", items: [{ value: "llama-3.1-8b-instant", label: "Llama 3.1 8B" }] },
    ];
    render(
      <FilterChip
        property="Model"
        operator="is"
        value="any"
        groups={groups}
        width="lg"
        defaultValuesOpen
        onSelectedChange={onSelectedChange}
        onValuesOpenChange={onOpen}
      />,
    );
    const list = await screen.findByRole("listbox", { name: "Model" });
    expect(list.closest("[role=dialog]")).toHaveClass("w-560");
    expect(screen.getByRole("group", { name: "Mistral" })).toHaveTextContent("M");
    fireEvent.change(screen.getByRole("combobox", { name: "Search model values" }), { target: { value: "llama" } });
    fireEvent.click(screen.getByRole("option", { name: "Llama 3.1 8B" }));
    expect(onSelectedChange).toHaveBeenCalledWith(["llama-3.1-8b-instant"]);
    expect(onOpen).toHaveBeenLastCalledWith(false);
  });
  it("searches a short list when asked to", async () => {
    render(<FilterChip property="Key" operator="is" value="any" values={[{ value: "k1", label: "ci-runner" }]} searchable defaultValuesOpen />);
    const search = await screen.findByRole("combobox", { name: "Search key values" });
    await waitFor(() => expect(search).toHaveFocus());
  });
  it("shows a phone a long list before the keyboard, and a short one as a small sheet without a search", async () => {
    phone();
    const { rerender } = render(<FilterChip property="Model" operator="is" values={MODELS.map((m) => ({ value: m, label: m }))} defaultValuesOpen />);
    const search = await screen.findByRole("combobox", { name: "Search model values" });
    await act(() => new Promise((r) => setTimeout(r, 30)));
    expect(search).not.toHaveFocus();
    rerender(<FilterChip key="short" property="Key" operator="is" values={[{ value: "k1", label: "ci-runner" }]} searchable defaultValuesOpen />);
    expect(await screen.findByRole("menuitemradio", { name: "ci-runner" })).toBeInTheDocument();
    expect(screen.queryByRole("combobox")).toBeNull();
  });
  it("says when its values close without a choice", async () => {
    const onOpen = vi.fn();
    render(
      <FilterChip property="Key" operator="is" value="any" values={[{ value: "k1", label: "ci-runner" }]} defaultValuesOpen onValuesOpenChange={onOpen} />,
    );
    fireEvent.keyDown(await screen.findByRole("menu"), { key: "Escape" });
    await waitFor(() => expect(onOpen).toHaveBeenLastCalledWith(false));
  });
  it("says that there is nothing to choose from, and opens only once its values are in", async () => {
    const { rerender } = render(<FilterChip property="Tag" operator="is" loading defaultValuesOpen />);
    expect(screen.queryByRole("menu")).toBeNull();
    expect(screen.queryByRole("button")).toBeNull();
    rerender(<FilterChip key="in" property="Tag" operator="is" values={[]} searchable defaultValuesOpen />);
    expect(await screen.findByText("Nothing to choose from yet")).toBeInTheDocument();
    expect(screen.queryByRole("combobox")).toBeNull();
  });
  it("reads as one sentence, without an operator where its name says it, and as its name alone without a value", () => {
    render(
      <>
        <FilterChip property="Error message" operator="contains" value="quota" />
        <FilterChip property="Slower than" value="5 s" />
        <FilterChip property="Fell back" onRemove={() => {}} />
      </>,
    );
    expect(screen.getAllByRole("group").map((g) => g.textContent?.trim())).toEqual(["Error message contains quota", "Slower than 5 s", "Fell back"]);
  });
  it("goes with Backspace or Delete, and leaves the focus on the chip after it, or before it", async () => {
    function Bar() {
      const [on, setOn] = useState(["Status", "Model", "Key"]);
      return (
        <div>
          {on.map((p) => (
            <FilterChip
              key={p}
              property={p}
              operator="is"
              value="a"
              values={[{ value: "a", label: "a" }]}
              onRemove={() => setOn((was) => was.filter((x) => x !== p))}
            />
          ))}
        </div>
      );
    }
    render(<Bar />);
    screen.getByRole("button", { name: "Remove the Model filter" }).focus();
    await userEvent.keyboard("{Enter}");
    expect(screen.getByRole("button", { name: "Key is a" })).toHaveFocus();
    await userEvent.keyboard("{Delete}");
    expect(screen.queryByRole("group", { name: "Filter: Key" })).toBeNull();
    expect(screen.getByRole("button", { name: "Remove the Status filter" })).toHaveFocus();
    await userEvent.keyboard("{Backspace}");
    expect(screen.queryByRole("group")).toBeNull();
  });

  it("the last one of a toolbar leaves the focus on the bar's own controls, not on the page", async () => {
    function Bar() {
      const [on, setOn] = useState(true);
      return (
        <Toolbar
          aria-label="Requests"
          end={<button type="button">Display options</button>}
          filters={on && <FilterChip property="Status" operator="is" value="a" values={[{ value: "a", label: "a" }]} onRemove={() => setOn(false)} />}
        >
          <button type="button">Period</button>
          <button type="button">Add filter</button>
        </Toolbar>
      );
    }
    render(<Bar />);
    screen.getByRole("button", { name: "Status is a" }).focus();
    await userEvent.keyboard("{Backspace}");
    expect(screen.queryByRole("group")).toBeNull();
    expect(screen.getByRole("button", { name: "Add filter" })).toHaveFocus();
  });

  it("takes the typed text as the value, from its item or with Enter, beside the values it matches", async () => {
    const onSelectedChange = vi.fn();
    render(
      <FilterChip
        property="Message"
        operator="contains"
        value="any"
        values={[{ value: "quota exceeded", label: "quota exceeded" }]}
        freeText={(text) => `Contains “${text}”`}
        onSelectedChange={onSelectedChange}
        defaultValuesOpen
      />,
    );
    const search = await screen.findByRole("combobox", { name: "Search message values" });
    fireEvent.change(search, { target: { value: " quota " } });
    expect(screen.getAllByRole("option").map((o) => o.textContent)).toEqual(["Contains “quota”", "quota exceeded"]);
    fireEvent.click(screen.getByRole("option", { name: "Contains “quota”" }));
    expect(onSelectedChange).toHaveBeenLastCalledWith(["quota"]);
  });

  it("opens for typed text with no values to choose from, and takes it with Enter", async () => {
    const onSelectedChange = vi.fn();
    render(
      <FilterChip
        property="Message"
        operator="contains"
        value="any"
        values={[]}
        freeText={(text) => `Contains “${text}”`}
        onSelectedChange={onSelectedChange}
      />,
    );
    fireEvent.click(screen.getByRole("button", { name: "Message contains any" }));
    const search = await screen.findByRole("combobox", { name: "Search message values" });
    expect(screen.getByText("Nothing to choose from yet")).toBeInTheDocument();
    fireEvent.change(search, { target: { value: "timeout" } });
    expect(screen.queryByText("Nothing to choose from yet")).not.toBeInTheDocument();
    fireEvent.keyDown(search, { key: "Enter" });
    expect(onSelectedChange).toHaveBeenLastCalledWith(["timeout"]);
  });
});
