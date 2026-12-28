import { Meter, Text } from "@logicplanes/kaeso-ui";
import { formatPercent } from "@logicplanes/kaeso-ui/format";
import type { LimitView } from "~/api/generated/types";
import { alertMarks } from "~/format/alert-marks";
import { limitKindLabel } from "~/format/labels";
import type { LimitFigureText } from "~/format/limit-use";
import { t } from "~/i18n";
import { usePhone } from "~/shell/use-phone";
import { LimitFigure } from "./limit-figure";

type Limit = Pick<LimitView, "kind" | "measure" | "amount" | "used" | "period" | "hard" | "alert_thresholds">;

/** A limit row's use: the figure, its meter and the share used. In a narrow column the meter stands under the figure, so the limit keeps
    its name in every language; on a phone it takes the row's width. */
export function LimitUseCell({ limit, figure, wide }: { limit: Limit; figure: LimitFigureText; wide?: boolean }) {
  const phone = usePhone();
  const amount = Number(limit.amount);
  const value = amount > 0 ? Number(limit.used ?? 0) / amount : 0;
  const text = (
    <Text variant="small" tone={phone ? undefined : "secondary"} tabular className="md:text-right md:whitespace-nowrap">
      <LimitFigure figure={figure} />
    </Text>
  );
  if (limit.period === "session") return text;
  const share = (
    <Text variant="small" tone="secondary" tabular aria-hidden className={phone ? "ml-auto" : "hidden w-40 text-right xl:block"}>
      {amount > 0 && formatPercent(value, 0)}
    </Text>
  );
  const meter = (
    <Meter
      // Beside the rail of a small window the figure says enough, and the row keeps its name.
      className={phone ? "w-full" : wide ? "w-64 max-md:hidden xl:w-200" : "w-full max-md:hidden"}
      value={value}
      thresholds={alertMarks(limit)}
      hard={limit.hard}
      aria-label={t("limits.use", "{kind} use", { kind: limitKindLabel(limit.kind, limit.measure) })}
    />
  );
  return phone ? (
    <span className="mt-4 mb-4 flex w-480 min-w-0 flex-col gap-6">
      <span className="flex items-baseline gap-12">
        {text}
        {share}
      </span>
      {meter}
    </span>
  ) : wide ? (
    <span className="flex items-center gap-12">
      {text}
      {meter}
      {share}
    </span>
  ) : (
    <span className="flex w-min min-w-160 flex-col gap-6">
      {text}
      {meter}
    </span>
  );
}
