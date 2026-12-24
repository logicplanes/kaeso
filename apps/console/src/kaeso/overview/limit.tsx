import { Icon, LimitMeter, Link, icons } from "@logicplanes/kaeso-ui";
import { formatRelative } from "@logicplanes/kaeso-ui/format";
import type { LimitView } from "~/api/generated/types";
import { alertMarks } from "~/format/alert-marks";
import { limitUse } from "~/format/limit-use";
import { limitKindLabel, windowLabel } from "~/format/labels";
import { t } from "~/i18n";
import { usePhone } from "~/shell/use-phone";
import { LimitFigure } from "../limit-figure";

/** `href` leads a phone from a budget that runs out to where it is raised, without the way through the menu. */
export function Limit({ limit, href }: { limit: LimitView; href?: string | undefined }) {
  const phone = usePhone();
  const label = limitKindLabel(limit.kind, limit.measure);
  const money = limit.kind === "spend_budget";
  return (
    <LimitMeter
      kind={money ? "spend" : limit.kind === "request_rate" || limit.kind === "tool_call_rate" ? "requests" : "tokens"}
      scope={
        phone && href ? (
          <Link href={href} className="relative inline-flex min-w-0 items-center gap-4 text-body text-fg tap-target">
            {label}
            <Icon icon={icons.chevronRight} size="xs" className="text-fg-secondary" />
          </Link>
        ) : (
          label
        )
      }
      window={windowLabel(limit)}
      used={Number(limit.used ?? 0)}
      limit={Number(limit.amount)}
      valueLabel={<LimitFigure figure={limitUse(limit, ({ used, amount }) => t("project.overview.limitUse", "{used} of {limit}", { used, limit: amount }))} />}
      alerts={alertMarks(limit)}
      hard={limit.hard}
      resets={
        limit.period === "minute"
          ? t("project.overview.lastMinute", "Over the last minute")
          : limit.resets_at
            ? t("project.overview.resets", "Resets {when}", { when: formatRelative(limit.resets_at) })
            : t("project.overview.neverResets", "Never resets")
      }
    />
  );
}
