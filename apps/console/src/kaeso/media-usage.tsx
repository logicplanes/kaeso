import { Text, Tooltip } from "@logicplanes/kaeso-ui";
import { formatDuration, formatNumber, formatPercent, formatTokens } from "@logicplanes/kaeso-ui/format";
import type { UsageMedia, UsageRow } from "~/api/generated/types";
import type { Money } from "~/format/currency";
import { t } from "~/i18n";

/** What a usage group's media requests made or heard, such as "4 images · 2 s of audio", or "" for none. */
export function mediaSummary(m: UsageMedia | undefined): string {
  if (!m) return "";
  const parts: string[] = [];
  if (m.images) parts.push(t("kaeso.usage.media.images", "{count, plural, one {# image} other {# images}}", { count: m.images }));
  if (m.characters) parts.push(t("kaeso.usage.media.characters", "{count} characters", { count: formatNumber(m.characters) }));
  if (m.audio_ms) parts.push(t("kaeso.usage.media.audio", "{duration} of audio", { duration: formatDuration(m.audio_ms) }));
  if (m.videos)
    parts.push(
      m.video_ms
        ? t("kaeso.usage.media.videosLong", "{count, plural, one {# video} other {# videos}}, {duration}", {
            count: m.videos,
            duration: formatDuration(m.video_ms),
          })
        : t("kaeso.usage.media.videos", "{count, plural, one {# video} other {# videos}}", { count: m.videos }),
    );
  return parts.join(" · ");
}

export const hasMedia = (rows: readonly UsageRow[]) => rows.some((r) => mediaSummary(r.media) !== "");

export const costUnknown = (row: Pick<UsageRow, "cost" | "unpriced" | "requests">) =>
  row.unpriced > 0 && row.unpriced >= row.requests && Number(row.cost) === 0;

const marksUnpriced = (row: UsageRow) => row.cost != null && row.unpriced > 0 && !costUnknown(row);

// A usage table's name column may shrink this far on a phone, so a 360px screen keeps the requests beside a cost with a second line.
export const PHONE_NAME_MIN_WIDTH = 96;

// Table cells don't wrap: 106px fits "unter 0,01 $" and "+1 unbekannt" beside a phone's requests column.
// A usage table's columns are as wide as the widest value they usually hold, whatever rows are in view: sized from the rows,
// a column widened when they arrived and moved every header beside it before anyone clicked one. Rows wider still widen it,
// so nothing is cut off. The cost column keeps the room of its second line ("+3 unknown", "<$0.01"); on a phone it stays at
// its width, so a 320px screen keeps the requests beside it, and a long second line is cut off with a tooltip.
export const costWidth = (width: number, phone: boolean) => (phone ? width : Math.max(width, 120));
export const widest = {
  count: () => formatNumber(9_999_999),
  tokens: () => formatTokens(999_900_000),
  percent: () => formatPercent(1, 0),
  money: (money: Money) => money.period("9999.99"),
};

/** A usage group's cost: unknown when no request of it had a known price, and how many lacked one otherwise. */
export function UsageCost({ row, money }: { row: UsageRow; money: Money }) {
  if (row.cost == null) return <Text tone="secondary">—</Text>;
  if (costUnknown(row)) return <Text tone="secondary">{t("kaeso.usage.costUnknown", "Unknown")}</Text>;
  if (!marksUnpriced(row)) return <Text tabular>{money.period(row.converted_cost)}</Text>;
  const full = t("kaeso.usage.unpriced", "{count, plural, one {# request} other {# requests}} unknown", { count: row.unpriced });
  return (
    <span className="flex min-w-0 max-w-full flex-col items-end">
      <Text tabular>{money.period(row.converted_cost)}</Text>
      <Tooltip content={t("kaeso.usage.unpricedHint", "{requests}; the amount leaves them out.", { requests: full })}>
        <Text variant="caption" tone="tertiary" tabular truncate tabIndex={0} aria-label={full} className="max-w-full focus-ring">
          {t("kaeso.usage.unpricedShort", "+{count} unknown", { count: formatNumber(row.unpriced) })}
        </Text>
      </Tooltip>
    </span>
  );
}
