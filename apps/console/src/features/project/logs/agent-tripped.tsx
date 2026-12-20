import { Badge, Tooltip } from "@logicplanes/kaeso-ui";
import type { AgentTrippedView } from "~/api/generated/types";
import { t } from "~/i18n";

/** What a session did to trip a rule of its project's agent protection, and what Kaeso did. */
export function trippedText(x: AgentTrippedView): string {
  const done =
    x.action === "stop"
      ? t("logs.tripped.stopped", "Kaeso stopped the session")
      : x.action === "slow"
        ? t("logs.tripped.slowed", "Kaeso slowed the session down")
        : t("logs.tripped.alerted", "Kaeso sent an alert");
  const count = x.count;
  switch (x.rule) {
    case "repeats":
      return t("logs.tripped.repeats", "Repeated the same tool calls {count} times; {done}.", { count, done });
    case "errors":
      return t("logs.tripped.errors", "Got the same error {count} times in a row; {done}.", { count, done });
    case "stalls":
      return t("logs.tripped.stalls", "{count} replies in a row added nothing; {done}.", { count, done });
    default:
      return t("logs.tripped.bursts", "Sent {count} requests in a minute; {done}.", { count, done });
  }
}

/** A short mark on a request whose session tripped a rule with it, the whole story on hover. */
export function TrippedBadge({ tripped }: { tripped: AgentTrippedView }) {
  const label =
    tripped.action === "stop"
      ? t("logs.tripped.stop", "Session stopped")
      : tripped.action === "slow"
        ? t("logs.tripped.slow", "Session slowed")
        : t("logs.tripped.alert", "Session flagged");
  return (
    <Tooltip content={trippedText(tripped)}>
      <Badge tone={tripped.action === "stop" ? "danger" : "warning"} tabIndex={0} className="shrink-0">
        {label}
      </Badge>
    </Tooltip>
  );
}
