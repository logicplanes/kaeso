import { toastApiError } from "~/api/toast-error";
import { USD } from "~/format/currency";
import { t } from "~/i18n";
import { csvText, saveCsv } from "~/kaeso/csv";
import { keyOf } from "./split";
import { columnsOf, figuresOf, headOf, mediaOf, unknown, type ColumnId, type SplitListProps } from "./split-list";
import { splitName } from "./words";

type Board = Omit<SplitListProps, "onOpen" | "opens" | "reaches">;

/** Saves the board as a spreadsheet, with `everyOne` in place of those it shows; its own file, as few who look at a board take it with them. */
export async function saveBoard(name: string, board: Board, everyOne?: Promise<Pick<Board, "groups" | "other">>): Promise<void> {
  try {
    saveCsv(name, boardCsv({ ...board, ...(await everyOne) }));
  } catch (error) {
    toastApiError(error);
  }
}

/** The board's groups with every column, for a spreadsheet, whose figures aren't rounded. */
export function boardCsv({ groups, other, whole, by, nameOf, measure, counted, money, showCost, timed }: Board): string {
  const { value } = figuresOf(whole, measure, counted, money);
  const all = [...groups, ...(other ? [other.group] : [])];
  const ids = columnsOf(
    measure,
    by,
    showCost,
    timed,
    all.some((g) => mediaOf(g)),
  );
  // For accounting the dollars stand beside the organization's own currency, and what the cost leaves out.
  const dollars = ids.includes("cost") && money.code !== USD && all.some((g) => g.cost_usd != null);
  const open = ids.includes("cost") && all.some((g) => g.unpriced);
  const named = (g: (typeof all)[number]) => (g === other?.group ? undefined : nameOf(by, keyOf(g), g.name));
  // Last, so that the columns before it stay where they are in every file.
  const addresses = all.some((g) => named(g)?.person);
  const plain = (v: number | null) => (v === null || !Number.isFinite(v) ? null : Number(v.toPrecision(8)));
  const head = (id: ColumnId) =>
    id === "cost" ? t("kaeso.usage.costIn", "Cost ({currency})", { currency: money.code }) : (headOf(id).full ?? headOf(id).head);
  return csvText([
    [
      splitName(by),
      t("project.overview.id", "Id"),
      ...ids.map(head),
      ...(dollars ? [t("kaeso.usage.costIn", "Cost ({currency})", { currency: USD })] : []),
      ...(open ? [t("kaeso.analytics.unpriced", "Requests without a known price")] : []),
      ...(addresses ? [t("common.email", "Email")] : []),
    ],
    ...all.map((g) => [
      named(g)?.person?.name ?? named(g)?.label ?? other?.label ?? null,
      g.key,
      ...ids.map((id) => (id === "cost" ? (unknown(g) ? null : g.sum.cost) : id === "media" ? mediaOf(g) : plain(value(g, id)))),
      ...(dollars ? [g.cost_usd] : []),
      ...(open ? [g.unpriced] : []),
      ...(addresses ? [named(g)?.person?.email ?? null] : []),
    ]),
  ]);
}
