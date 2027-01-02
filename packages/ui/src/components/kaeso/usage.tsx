import { forwardRef, type ReactNode } from "react";
import { cn } from "@logicplanes/taso/utils";
import { icons } from "../../icons/vocabulary.js";
import { Icon, type IconData } from "@logicplanes/taso/icon";
import { Badge } from "@logicplanes/taso/badge";
import { Meter } from "@logicplanes/taso/meter";
import { meterState } from "@logicplanes/taso/parts";
import { useUiText } from "@logicplanes/taso/i18n";

export const KAESO_USAGE_VARIANTS = {
  limit: {
    hard: { classes: "", description: "Requests over the limit are refused" },
    soft: { classes: "", description: "Over the limit only alerts" },
  },
} as const;
export const KAESO_USAGE_DEFAULT_VARIANTS = { limit: "hard" } as const;

export type LimitKind = "requests" | "tokens" | "spend";
const KIND_ICON: Record<LimitKind, IconData> = { requests: icons.requestLog, tokens: icons.stack, spend: icons.budget };

export interface LimitMeterProps {
  kind: LimitKind;
  scope: ReactNode;
  window: ReactNode;
  used: number;
  limit: number;
  valueLabel: ReactNode;
  hard?: boolean | undefined;
  alerts?: number[] | undefined;
  resets?: ReactNode | undefined;
  className?: string | undefined;
}

export const LimitMeter = forwardRef<HTMLDivElement, LimitMeterProps>(function LimitMeter(
  { kind, scope, window: win, used, limit, valueLabel, hard = true, alerts = [0.8], resets, className },
  ref,
) {
  const t = useUiText();
  // A use as large as its limit has reached it: the next request is refused.
  const value = limit > 0 ? used / limit : 0;
  const state = meterState(value);
  const name = t("limitMeter.label", "{kind, select, requests {requests limit} tokens {tokens limit} other {spend limit}}", { kind });
  return (
    <Meter
      ref={ref}
      className={className}
      value={value}
      thresholds={alerts}
      hard={hard}
      leading={<Icon icon={KIND_ICON[kind]} size="sm" className="text-fg-secondary" />}
      label={scope}
      trailing={
        <Badge
          hint={hard ? t("limitMeter.hardHint", "Refuses requests once it is used up.") : t("limitMeter.softHint", "Alerts only; requests continue past it.")}
        >
          {hard ? t("limitMeter.hard", "Hard") : t("limitMeter.soft", "Soft")}
        </Badge>
      }
      caption={
        <span className="block text-fg-secondary">
          {state === "reached" && (
            <span className={cn("block", hard ? "text-danger-text" : "text-warning-text")}>
              {hard ? t("limitMeter.overHard", "Limit reached, requests refused") : t("limitMeter.overSoft", "Limit reached, alerts only")}
            </span>
          )}
          <span className="flex flex-wrap items-baseline justify-between gap-x-12 gap-y-2">
            <span>
              <span className={cn("tabular", state !== "under" && "text-fg")}>{valueLabel}</span>
              {win && (
                <>
                  {"\u00a0· "}
                  {win}
                </>
              )}
            </span>
            {resets && <span>{resets}</span>}
          </span>
        </span>
      }
      aria-label={typeof scope === "string" ? t("limitMeter.scopedLabel", "{scope}, {limit}", { scope, limit: name }) : name}
    />
  );
});
LimitMeter.displayName = "LimitMeter";
