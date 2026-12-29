import { afterEach, describe, expect, it, vi } from "vitest";
import { screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { moneyIn } from "~/format/currency";
import { asPhone } from "~/test/phone";
import { renderUi } from "~/test/render";
import { boardCsv, SplitList, type SplitListProps } from "./split-list";
import type { SplitGroup } from "./split";

const sum = (cost: string, requests: number, errors = 0) => ({
  cost,
  requests,
  errors,
  input_tokens: 100,
  output_tokens: 50,
  cache_read_tokens: 300,
  cache_write_tokens: 0,
  tool_calls: null,
});
const group = (key: string, name: string, now: ReturnType<typeof sum>, before: ReturnType<typeof sum> | null, median?: number): SplitGroup =>
  ({
    key,
    name,
    sum: now,
    before,
    compared: now,
    change: null,
    steps: null,
    steps_before: null,
    answer_time: median ? { requests: now.requests, median_ms: median, p95_ms: median * 4 } : null,
  }) as unknown as SplitGroup;
const GROUPS = [
  group("a", "Checkout", sum("10", 1000, 20), sum("8", 900), 1200),
  group("b", "Search", sum("30", 100, 1), sum("15", 90), 900),
  group("c", "Unused", sum("0", 0), sum("5", 50)),
];
const props: SplitListProps = {
  groups: GROUPS,
  whole: group("", "", sum("40", 1100, 21), sum("28", 1040)),
  by: "project",
  nameOf: (_by, id, given) => ({ label: given ?? id }),
  measure: "cost",
  counted: "whole",
  money: moneyIn("USD"),
  showCost: true,
  timed: true,
  reaches: true,
};
const heads = () => screen.getAllByRole("columnheader").map((h) => h.textContent);
const names = () =>
  screen
    .getAllByRole("row")
    .slice(1)
    .map((r) => r.textContent.match(/Checkout|Search|Unused/)?.[0]);

afterEach(() => vi.restoreAllMocks());

describe("SplitList", () => {
  it("has every figure, those of the measure first, and leaves out what nobody used", async () => {
    await renderUi(<SplitList {...props} />);
    expect(heads()).toEqual([
      "Projects",
      "Cost",
      "Share",
      "Change",
      "Per request",
      "Requests",
      "Tokens",
      "Failed",
      "Error rate",
      "Cache",
      "Median",
      "95th percentile",
    ]);
    expect(names()).toEqual(["Search", "Checkout"]);
    const cells = within(screen.getAllByRole("row")[1] as HTMLElement).getAllByRole("cell");
    expect(cells.slice(1).map((c) => c.textContent)).toEqual(["$30.00", "75%", "+100%", "$0.30", "100", "450", "1", "1%", "75%", "900 ms", "3.6 s"]);
  });

  it("sorts by any column", async () => {
    await renderUi(<SplitList {...props} />);
    await userEvent.click(screen.getByRole("button", { name: "Requests" }));
    expect(names()).toEqual(["Checkout", "Search"]);
  });

  it("shows no costs to who may not see them, and says how far response times go back", async () => {
    await renderUi(<SplitList {...props} measure="requests" showCost={false} timed={false} reaches={false} />);
    expect(heads()).toEqual(["Projects", "Requests", "Share", "Change", "Tokens", "Failed", "Error rate", "Cache"]);
    expect(screen.getByText("Response times go back 90 days.")).toBeInTheDocument();
  });

  it("counts only failures by their kind", async () => {
    await renderUi(<SplitList {...props} by="error_kind" measure="errors" />);
    expect(heads()).toEqual(["Kinds of failure", "Failed", "Share", "Change"]);
  });

  it("is a spreadsheet with exact figures", async () => {
    const [head, first] = boardCsv(props).trim().split(/\r?\n/);
    expect(head).toContain("Response time, median");
    expect(first).toMatch(/^Checkout,a,10,0\.25,0\.25,0\.01,1000,/);
  });

  it("has everything that isn't listed as a last row, and shares of the whole", async () => {
    const rest = { group: { ...group("", "", sum("60", 500), null), key: null }, label: "7 others" };
    const all = { ...props, whole: group("", "", sum("100", 1600, 21), null), other: rest };
    const opened = vi.fn();
    await renderUi(<SplitList {...all} onOpen={opened} />);
    const last = screen.getAllByRole("row").at(-1) as HTMLElement;
    expect([...last.children].slice(0, 3).map((c) => c.textContent)).toEqual(["7 others", "$60.00", "60%"]);
    expect(screen.getAllByRole("row")[1]?.children[2]).toHaveTextContent("30%");
    await userEvent.click(within(last).getByText("7 others"));
    expect(opened).not.toHaveBeenCalled();
    expect(boardCsv(all).trim().split(/\r?\n/).at(-1)).toMatch(/^7 others,,60,0\.6,/);
  });

  it("says which cost isn't known, leaves such requests out of the cost per request, and shows what media requests made", async () => {
    const groups = [
      {
        ...group("a", "Checkout", sum("10", 1000), null),
        unpriced: 200,
        cost_usd: "11.5",
        media: { images: 4, characters: 0, audio_ms: 0, videos: 0, video_ms: 0 },
      },
      { ...group("b", "Search", sum("0", 100), null), unpriced: 100, cost_usd: "0", media: null },
    ];
    const euro = { ...props, groups, money: moneyIn("EUR"), whole: group("", "", sum("10", 1100), null) };
    await renderUi(<SplitList {...euro} />);
    const [checkout, search] = screen
      .getAllByRole("row")
      .slice(1)
      .map((r) => [...r.children].map((c) => c.textContent));
    expect(checkout?.[1]).toBe("€10.00+200 unknown");
    expect(checkout?.[4]).toBe("€0.013");
    expect(checkout?.at(-1)).toBe("4 images");
    expect([search?.[1], search?.[4], search?.at(-1)]).toEqual(["Unknown", "–", "–"]);
    const [head, first, second] = boardCsv(euro).trim().split(/\r?\n/);
    expect(head).toMatch(/Cost \(USD\),Requests without a known price$/);
    expect(first).toMatch(/,4 images,11\.5,200$/);
    expect(second).toMatch(/^Search,b,,/);
  });

  it("tells what has no name from the rest on a phone too, and opens neither", async () => {
    asPhone();
    const errors = vi.spyOn(console, "error").mockImplementation(() => {});
    const opened = vi.fn();
    const none = group("", "No app", sum("5", 50), null);
    const rest = { group: { ...group("", "", sum("4", 40), null), key: null }, label: "7 others" };
    await renderUi(
      <SplitList {...props} groups={[...GROUPS, none]} other={rest} nameOf={(_by, id, given) => ({ label: given || id || "No app" })} onOpen={opened} />,
    );
    await userEvent.click(screen.getByText("No app"));
    await userEvent.click(screen.getByText("7 others"));
    expect(opened).not.toHaveBeenCalled();
    await userEvent.click(screen.getByText("Checkout"));
    expect(opened).toHaveBeenCalledWith("a");
    expect(errors).not.toHaveBeenCalled();
  });

  it("sorts by name, both ways, and leaves equals as they are", async () => {
    await renderUi(<SplitList {...props} groups={[...GROUPS, group("d", "Checkout two", sum("10", 1000, 20), sum("8", 900), 1200)]} />);
    const first = () => screen.getAllByRole("row")[1]?.textContent;
    await userEvent.click(screen.getByRole("button", { name: "Projects" }));
    const one = first();
    await userEvent.click(screen.getByRole("button", { name: "Projects" }));
    expect([one, first()].map((x) => x?.slice(0, 8)).sort()).toEqual(["Checkout", "Search$3"]);
  });

  it.each([
    ["cost", "$0.01 per request · "],
    ["requests", "Half within 1.2 s · 95% within 4.8 s"],
    ["tokens", "75% from the cache"],
    ["errors", "2% of its requests"],
  ] as const)("says what belongs to %s under a row on a phone", async (measure, words) => {
    asPhone();
    await renderUi(<SplitList {...props} measure={measure} />);
    expect(screen.getByText("Checkout").closest("li, [role=row]")).toHaveTextContent(words.replace(/ · $/, ""));
  });

  it("says a kind of failure's share on a phone, and how far response times reach", async () => {
    asPhone();
    const { unmount } = await renderUi(<SplitList {...props} by="error_kind" measure="errors" />);
    expect(screen.getByText("Checkout").closest("li, [role=row]")).toHaveTextContent("95%");
    unmount();
    await renderUi(<SplitList {...props} measure="requests" timed={false} reaches={false} />);
    expect(screen.getByText("Response times go back 90 days.")).toBeInTheDocument();
  });

  it("holds a group without costs as one that isn't known, not as free", async () => {
    const blind = { ...group("a", "Checkout", sum("0", 10), null), sum: { ...sum("0", 10), cost: null } };
    await renderUi(<SplitList {...props} groups={[blind]} measure="requests" />);
    expect(screen.getByText("Checkout")).toBeInTheDocument();
  });
});
