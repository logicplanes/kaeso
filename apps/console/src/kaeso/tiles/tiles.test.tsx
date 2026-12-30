import { useState } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { applyLanguage } from "~/test/language";
import { TILES_REST, Tiles, type TileGroup } from "./tiles";

const money = (v: number) => `$${v.toFixed(2)}`;
const field = (id: string, value: number, more = {}) => ({ id, label: id, value, course: [value / 2, value / 2], ...more });
const BOARD: TileGroup[] = [
  { ...field("Research agent", 94, { change: "+17%" }), fields: [field("Claude Opus 5.6", 70, { tone: "lead", change: "+40%" }), field("GPT-6.2 Sol", 24)] },
  { ...field("Checkout assistant", 66), fields: [field("Claude Sonnet 5.6", 38), field("GPT-6.1 Terra", 27.5), field("Text Embedding 3", 0.5)] },
  { ...field("Support triage", 1.5), fields: [field("GPT-6 Luna", 1.5)] },
  { ...field("Internal tools", 0.5), fields: [field("Claude Haiku 5.5", 0.5)] },
  { ...field("Empty project", 0), fields: [] },
];

let size = { width: 1080, height: 520 };
beforeEach(() => {
  size = { width: 1080, height: 520 };
  vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockImplementation(() => size.width);
  vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockImplementation(() => size.height);
});
afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

const tile = (name: string) => screen.getByRole("region", { name });
const areaOf = (el: HTMLElement) => parseFloat(el.style.width) * parseFloat(el.style.height);

function Board(props: Partial<Parameters<typeof Tiles>[0]>) {
  const [open, setOpen] = useState<string | null>(null);
  return <Tiles aria-label="Cost by project" tiles={BOARD} formatValue={money} open={open} onOpen={setOpen} {...props} />;
}

describe("Tiles", () => {
  it("says what each tile stands for, and leaves out one that stands for nothing", () => {
    render(<Board />);
    expect(screen.getByRole("group", { name: "Cost by project" })).toBeInTheDocument();
    expect(within(tile("Research agent")).getByRole("button", { name: "Research agent, $94.00, +17%" })).toBeInTheDocument();
    expect(screen.queryByText("Empty project")).not.toBeInTheDocument();
  });

  it("makes a field as large as its value, across tiles", () => {
    render(<Board />);
    const area = (name: string) => areaOf(screen.getByText(name).closest<HTMLElement>("[style*='left']")!);
    expect(area("Claude Opus 5.6") / area("Claude Sonnet 5.6")).toBeCloseTo(70 / 38, 0);
  });

  it("has the sum under a name that leaves it no room beside it, and the comparison after the sum, so two tiles stay beside each other", () => {
    size = { width: 560, height: 440 };
    render(<Board tiles={BOARD.map((x) => (x.id === "Checkout assistant" ? { ...x, change: "+24%" } : x))} />);
    const [one, two] = [tile("Research agent"), tile("Checkout assistant")];
    expect(two.style.top).toBe(one.style.top);
    expect(within(one).getByRole("heading")).toHaveTextContent(/^Research agent.*\$94\.00$/);
    expect(within(two).getByRole("heading")).toHaveTextContent(/^Checkout assistant\$66\.00\+24%$/);
  });

  it("draws a tile without room for its largest field's name whole, says how many it holds, and still opens it", async () => {
    size = { width: 640, height: 440 };
    const long = [field("Somebody with a very long name", 20), field("Ben", 5)];
    render(
      <Board
        tiles={[
          { ...field("Claude Sonnet", 75), fields: [field("Ada", 75)] },
          { ...field("GPT-6.2 Sol", 25), fields: long },
        ]}
      />,
    );
    const whole = tile("GPT-6.2 Sol");
    expect(whole).toHaveTextContent(/^GPT-6\.2 Sol\$25\.00Split into 2$/);
    expect(whole.querySelectorAll("[data-course]")).toHaveLength(1);
    await userEvent.click(within(whole).getByRole("button"));
    expect(screen.getByText("Somebody with a very long name")).toBeInTheDocument();
  });

  it("glides after what a person does, and stands at once in a new room", async () => {
    const watching = new Set<() => void>();
    vi.stubGlobal(
      "ResizeObserver",
      class {
        constructor(private readonly read: () => void) {}
        observe = () => void watching.add(this.read);
        unobserve = () => void watching.delete(this.read);
        disconnect = () => void watching.delete(this.read);
      },
    );
    const frames: (() => void)[] = [];
    vi.stubGlobal("requestAnimationFrame", (f: () => void) => frames.push(f));
    vi.stubGlobal("cancelAnimationFrame", () => void frames.splice(0));
    const pass = () => frames.splice(0).forEach((f) => f());
    const user = userEvent.setup();
    render(<Board />);
    const still = () => "still" in screen.getByRole("group", { name: "Cost by project" }).dataset;
    const room = (width: number, height: number) => {
      size = { width, height };
      act(() => watching.forEach((read) => read()));
    };
    [pass, pass].forEach((f) => f());
    expect(still()).toBe(false);
    room(900, 520);
    expect(still(), "a narrower window").toBe(true);
    [pass, pass].forEach((f) => f());
    expect(still()).toBe(false);
    room(900, 540);
    expect(still(), "a line more above it, that nobody asked for").toBe(true);
    [pass, pass].forEach((f) => f());
    await user.click(within(tile("Research agent")).getByRole("button", { name: /^Research agent/ }));
    room(900, 500);
    expect(still(), "the head of an open tile is another").toBe(false);
  });

  it("gathers what is too small in one line, which opens", async () => {
    const user = userEvent.setup();
    render(<Board />);
    const line = screen.getByRole("button", { name: /2 more.*Support triage, Internal tools.*\$2\.00/ });
    expect(screen.queryByRole("region", { name: "Support triage" })).not.toBeInTheDocument();
    await user.click(line);
    expect(tile("Support triage")).toBeVisible();
    expect(screen.queryByRole("region", { name: "Research agent" })).not.toBeInTheDocument();
  });

  it("names a single small one, also where a low tile has no foot to count it in", () => {
    const low: TileGroup[] = [
      { ...field("Research agent", 170), fields: [field("Claude Opus 5.6", 170)] },
      { ...field("Search ranking", 20), fields: [field("Text Embedding 3", 14), field("GPT-6.1 Terra", 6)] },
    ];
    render(<Board tiles={low} />);
    expect(within(tile("Search ranking")).getByText("GPT-6.1 Terra")).toBeInTheDocument();
    expect(screen.queryByText("1 more")).not.toBeInTheDocument();
  });

  it("tells which tiles are too small to stand beside the others", () => {
    const onFold = vi.fn();
    const { rerender } = render(<Board onFold={onFold} />);
    expect(onFold).toHaveBeenLastCalledWith(["Support triage", "Internal tools"]);
    rerender(<Board onFold={onFold} at={1} />);
    expect(onFold).toHaveBeenCalledTimes(1);
  });

  it("names all it gathers or none, and one alone always", () => {
    size = { width: 400, height: 0 };
    const { rerender } = render(<Board />);
    const line = screen.getByRole("button", { name: /2 more/ });
    expect(line).toHaveTextContent(/^2 more\$2\.00$/);
    rerender(<Board tiles={BOARD.filter((x) => x.id !== "Internal tools")} />);
    expect(screen.queryByRole("button", { name: /more/ })).not.toBeInTheDocument();
    expect(screen.getAllByText("Support triage").length).toBeGreaterThan(0);
  });

  it("draws the course and the tone of a tile without fields on the tile itself", () => {
    const flat = [
      { ...field("Research agent", 94, { tone: "lead", change: "+41%" }), fields: [] },
      { ...field("Checkout assistant", 66), fields: [] },
    ];
    const { container, rerender } = render(<Board tiles={flat} />);
    expect(container.querySelectorAll("[data-course]")).toHaveLength(2);
    expect(tile("Research agent").style.background).toContain("full");
    expect(tile("Checkout assistant").style.background).toBe("");
    // At a step only that step speaks, not what the whole period did.
    rerender(<Board tiles={flat} at={0} />);
    expect(tile("Research agent").style.background).toBe("");
    rerender(<Board tiles={flat.map((x) => ({ ...x, course: undefined }))} />);
    expect(container.querySelectorAll("[data-course]")).toHaveLength(0);
  });

  it("gives a pressed tile the whole board, and its fields lead on", async () => {
    const user = userEvent.setup();
    const onOpenField = vi.fn();
    render(<Board onOpenField={onOpenField} />);
    await user.click(screen.getByRole("button", { name: /^Checkout assistant/ }));
    expect(parseFloat(tile("Checkout assistant").style.width)).toBe(1080);
    await user.click(screen.getByRole("button", { name: "GPT-6.1 Terra, $27.50" }));
    expect(onOpenField).toHaveBeenCalledExactlyOnceWith("Checkout assistant", "GPT-6.1 Terra");
  });

  it("moves the tiles for one day without the changes, which speak of the period", () => {
    const day = BOARD.map((x) => ({
      ...x,
      now: x.id === "Research agent" ? 0 : x.value / 10,
      fields: x.fields.map((f) => ({ ...f, now: x.id === "Research agent" ? 0 : f.value / 10 })),
    }));
    const { rerender } = render(<Tiles aria-label="Cost" tiles={BOARD} formatValue={money} />);
    expect(screen.getByText("+17%")).toBeInTheDocument();
    rerender(<Tiles aria-label="Cost" tiles={day} formatValue={money} at={1} />);
    expect(screen.queryByText("+17%")).not.toBeInTheDocument();
    expect(screen.queryByRole("region", { name: "Research agent" })).not.toBeInTheDocument();
    expect(parseFloat(tile("Checkout assistant").style.width)).toBeCloseTo(1080, 0);
  });

  it("draws every course in one colour, in a light one on the field that stands out, and in red where more is worse", () => {
    const lines = () => new Set([...document.querySelectorAll("[data-course] path[stroke]")].map((p) => p.getAttribute("stroke")));
    const { rerender } = render(<Board />);
    expect(lines()).toEqual(new Set(["var(--tile-on-full)", "var(--tile-line)"]));
    expect(screen.getByRole("group")).toHaveClass("tiles-blue");
    rerender(<Board worse />);
    expect(screen.getByRole("group")).toHaveClass("tiles-red");
  });

  it("draws the step still running as a plate of its own, never as the line's fall", () => {
    const { rerender } = render(<Board />);
    expect(document.querySelectorAll("[data-course] rect")).toHaveLength(0);
    rerender(<Board running />);
    const courses = document.querySelectorAll("[data-course]");
    expect(courses.length).toBeGreaterThan(0);
    for (const c of courses) expect(c.querySelectorAll("rect")).toHaveLength(1);
  });

  it("is measured in all its room, so it stands at its height from the first frame", () => {
    vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockImplementation(function (this: HTMLElement) {
      return this.classList.contains("absolute") ? size.height : 0;
    });
    render(<Board />);
    expect(parseFloat(tile("Research agent").style.height)).toBeGreaterThan(400);
  });

  it("stands in one column on a phone", () => {
    size = { width: 358, height: 0 };
    render(<Board />);
    const [first, second] = [tile("Research agent"), tile("Checkout assistant")];
    expect([first.style.left, second.style.left]).toEqual(["0px", "0px"]);
    expect(parseFloat(second.style.top)).toBeCloseTo(parseFloat(first.style.top) + parseFloat(first.style.height) + 8, 0);
  });

  it("speaks German, and isn't pressable where nothing is to open", async () => {
    await applyLanguage("de");
    render(
      <>
        <Tiles aria-label="Kosten" tiles={BOARD} formatValue={money} open={TILES_REST} />
        <Tiles aria-label="Alle" tiles={BOARD} formatValue={money} />
      </>,
    );
    expect(await screen.findByText("2 weitere")).toBeInTheDocument();
    for (const b of screen.getAllByRole("button")) expect(b).toBeDisabled();
    await applyLanguage("en");
  });

  it("opens a single small one itself, and nothing where that leads nowhere", async () => {
    const user = userEvent.setup();
    const onOpen = vi.fn();
    const one = [BOARD[0]!, BOARD[1]!, BOARD[2]!];
    const { rerender } = render(<Board tiles={one} onOpen={onOpen} />);
    await user.click(screen.getByRole("button", { name: /Support triage/ }));
    expect(onOpen).toHaveBeenCalledWith("Support triage");
    rerender(<Board tiles={[BOARD[0]!, BOARD[1]!, { ...BOARD[2]!, still: true }]} onOpen={onOpen} />);
    expect(screen.getByRole("button", { name: /Support triage/ })).toBeDisabled();
  });

  it("leads to all of them where the small ones don't fit even among themselves", async () => {
    const user = userEvent.setup();
    const onAll = vi.fn();
    const many: TileGroup[] = [{ ...field("Large", 5000), fields: [] }, ...Array.from({ length: 30 }, (_, i) => ({ ...field(`Small ${i}`, 1), fields: [] }))];
    render(<Board tiles={many} open={TILES_REST} onAll={onAll} />);
    await user.click(screen.getByRole("button", { name: /more/ }));
    expect(onAll).toHaveBeenCalledOnce();
  });

  it("fills a tile with the running step where nothing was before it, however little that is, and underscores no empty step", () => {
    const one = (course: number[]) => {
      const { container, unmount } = render(<Board tiles={[{ ...field("Codex", 0.04), course, fields: [] }]} running />);
      const svg = container.querySelector("[data-course]")!;
      const plate = svg.querySelector("rect")!;
      const said = {
        room: Number(svg.getAttribute("height")),
        y: Number(plate.getAttribute("y")),
        line: svg.querySelector("path[stroke]")!.getAttribute("d")!,
      };
      unmount();
      return said;
    };
    const first = one([0, 0, 0.04]);
    expect(first.y).toBeLessThan(4);
    const heights = (d: string) => [...d.matchAll(/[ML]\d+ ([\d.]+)/g)].map((m) => Number(m[1]));
    for (const y of heights(first.line)) expect(y).toBeGreaterThan(first.room + 1);
    const [none, some] = heights(one([0, 0.02, 0.01]).line);
    expect(none).toBeGreaterThan(first.room + 1);
    expect(some).toBeLessThan(4);
  });

  it("draws a tile without fields by its own course, hollow where it fell far behind", () => {
    render(
      <Board
        tiles={[
          { ...field("Codex", 90, { tone: "behind", change: "−60%" }), fields: [] },
          { ...field("Claude Code", 80), course: [0, 0], fields: [] },
        ]}
      />,
    );
    expect(tile("Codex").querySelector("[data-course]")).toBeInTheDocument();
    expect(tile("Codex").style.boxShadow).toContain("inset");
  });

  it("joins the small fields of a tile as one where it has no foot, and counts them in its foot where it has", () => {
    const fields = [field("Claude Opus 5.6", 100), ...Array.from({ length: 6 }, (_, i) => field(`Model ${i}`, 0.4))];
    render(<Board tiles={[{ ...field("Research agent", 102.4), fields }]} />);
    expect(within(tile("Research agent")).getByText("6 more")).toBeInTheDocument();
  });

  it("keeps a long name beside a small sum, and shows a step before the changes", () => {
    size = { width: 420, height: 700 };
    render(
      <Board
        at={0}
        running
        tiles={[
          {
            ...field("A project whose name is much longer than its tile", 90, { change: "+5%" }),
            fields: [field("Claude Opus 5.6", 90, { change: "+5%", tone: "lead" })],
          },
        ]}
      />,
    );
    expect(screen.queryByText("+5%")).not.toBeInTheDocument();
  });

  it("joins several small fields as one of their own where a low tile has no foot", () => {
    const few = [field("Text Embedding 3", 24), ...Array.from({ length: 3 }, (_, i) => field(`Small ${i}`, 2.2))];
    render(
      <Board
        tiles={[
          { ...field("Research agent", 400), fields: [field("Claude Opus 5.6", 400)] },
          { ...field("Search ranking", 30.6), fields: few },
        ]}
      />,
    );
    expect(within(tile("Search ranking")).getByText("3 more")).toBeInTheDocument();
  });

  it("draws the only joined field that has something on one day as itself", () => {
    const low = (day?: readonly number[]): TileGroup[] => {
      const small = ["Nano", "Mini", "Lite"].map((name, i) => field(name, 2.2, day && { now: day[i] }));
      return [
        { ...field("Research agent", 400, day && { now: 400 }), fields: [field("Claude Opus 5.6", 400, day && { now: 400 })] },
        { ...field("Search ranking", 30.6, day && { now: 30.6 }), fields: [field("Text Embedding 3", 24, day && { now: 24 }), ...small] },
      ];
    };
    const { rerender } = render(<Board tiles={low()} />);
    expect(within(tile("Search ranking")).getByText("3 more")).toBeInTheDocument();
    rerender(<Board tiles={low([0, 6.6, 0])} at={1} />);
    expect(within(tile("Search ranking")).getByText("Mini")).toBeInTheDocument();
    expect(screen.queryByText(/more$/)).not.toBeInTheDocument();
  });

  it("cuts off what lies outside it, as a tile that stands aside keeps its place of a wider board", () => {
    render(<Board />);
    expect(tile("Research agent").parentElement).toHaveClass("overflow-clip");
  });

  it("takes tiles that stepped aside back with other fields than they had", () => {
    const parts = (name: string, sizes: readonly number[]) => sizes.map((v, i) => field(`${name} ${i}`, v));
    // One with a single field in its foot, one with several, and a low one that joins several as a field of their own.
    const board = (name: string): TileGroup[] => [
      { ...field("Research agent", 300), fields: parts(`${name} of research`, [300]) },
      { ...field("Checkout assistant", 200.5), fields: parts(`${name} of checkout`, [120, 80, 0.5]) },
      { ...field("Support triage", 151.2), fields: parts(`${name} of support`, [150, 0.4, 0.4, 0.4]) },
      { ...field("Search ranking", 60.6), fields: parts(`${name} of search`, [54, 2.2, 2.2, 2.2]) },
    ];
    const { rerender } = render(<Board tiles={board("Model")} open={null} />);
    expect(screen.getAllByText("3 more").length).toBeGreaterThan(0);
    rerender(<Board tiles={board("Model")} open="Research agent" />);
    rerender(<Board tiles={board("Member")} open="Research agent" />);
    expect(tile("Research agent")).toHaveTextContent("Member of research 0");
    rerender(<Board tiles={board("Member")} open={null} />);
    expect(tile("Checkout assistant")).toHaveTextContent("Member of checkout 0");
    expect(tile("Search ranking")).toHaveTextContent("Member of search 0");
    expect(document.body).not.toHaveTextContent("Model of");
  });
});
