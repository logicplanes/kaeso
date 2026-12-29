import { formatNumber, formatPercent, formatTokens } from "@logicplanes/kaeso-ui/format";
import type { OverviewNeed } from "~/api/generated/types";
import { moneyIn } from "~/format/currency";
import { wholeMoney } from "./whole-money";
import { errorKindLabel } from "~/format/labels";
import { dayFormat } from "~/format/period";
import { t } from "~/i18n";
import { orgPath, projectPath } from "~/shell/pages";

export interface NeedSaid {
  title: string;
  detail: string;
  /** Where it is seen to. */
  href: string;
}

export interface NeedNames {
  org: string;
  /** The project whose page it is, where it is one's. */
  project: string | undefined;
  /** Whether the reader may open the requests behind it. */
  logs: boolean;
  /** Today, in UTC. */
  day: string;
  projectName: (id: string) => string | undefined;
  providerName: (id: string) => string;
}

const weekday = dayFormat({ weekday: "long" });
const dayAndMonth = dayFormat({ day: "numeric", month: "long" });
const daysFrom = (from: string, to: string) => (Date.parse(to) - Date.parse(from)) / 86_400_000;
export const clockOf = (at: string) => at.slice(11, 16);

/** A day to come, by its name within the week. */
const dayTo = (at: string, today: string) => (daysFrom(today, at.slice(0, 10)) < 7 ? weekday(at.slice(0, 10)) : dayAndMonth(at.slice(0, 10)));
/** A moment that was: its time where it was today. */
const momentOf = (at: string, today: string) => (at.slice(0, 10) === today ? clockOf(at) : dayAndMonth(at.slice(0, 10)));
const joined = (...parts: (string | undefined)[]) => parts.filter(Boolean).join(", ");

/** What one thing that waits for somebody is, how bad, and where it is seen to; each says only what the gateway knows. */
export function needSaid(need: OverviewNeed, names: NeedNames): NeedSaid {
  const { org, project, day, projectName, providerName } = names;
  const at = need.projects[0] ?? project;
  const base = at ? projectPath(org, at) : undefined;
  // On its own page a project isn't named again.
  const name = project ? undefined : at && projectName(at);
  const since = need.since ? t("kaeso.today.since", "since {time}", { time: momentOf(need.since, day) }) : undefined;
  const others = !project && need.projects_total > 1 ? t("kaeso.today.inProjects", "in {count} projects", { count: need.projects_total }) : undefined;
  switch (need.kind) {
    case "provider_key":
      return {
        title:
          need.auth_error === "signed_out"
            ? t("kaeso.today.key.signedOut", "{name} is signed out", { name: need.name })
            : need.auth_error === "no_api_access"
              ? t("kaeso.today.key.noAccess", "{name} has no API access", { name: need.name })
              : t("kaeso.today.key.refused", "{provider} refuses the key {name}", { provider: providerName(need.provider), name: need.name }),
        detail: need.failed_today
          ? joined(t("kaeso.today.failedToday", "{count, plural, one {# request} other {# requests}} failed today", { count: need.failed_today }), since)
          : (since ?? providerName(need.provider)),
        href: `${orgPath(org)}/providers${need.can_act ? `?replace=${need.credential_id}` : ""}`,
      };
    case "failures": {
      const hours = need.since && need.until ? Math.max(1, Math.round((Date.parse(need.until) - Date.parse(need.since)) / 3_600_000)) : undefined;
      return {
        title: hours
          ? name
            ? t("kaeso.today.failures.were", "{name} failed for {hours, plural, one {an hour} other {# hours}}", { name, hours })
            : t("kaeso.today.failures.wereHere", "Requests failed for {hours, plural, one {an hour} other {# hours}}", { hours })
          : name
            ? t("kaeso.today.failures.are", "{name} is failing", { name })
            : t("kaeso.today.failures.areHere", "Requests are failing"),
        detail: joined(
          t("kaeso.today.failures.count", "{failed} of {count} requests", { failed: formatNumber(need.errors), count: formatNumber(need.requests) }),
          need.until ? t("kaeso.today.failures.well", "well again since {time}", { time: momentOf(need.until, day) }) : since,
          need.reason && !need.until ? errorKindLabel(need.reason.error_kind) : undefined,
        ),
        href: `${base ?? orgPath(org)}${base && names.logs ? `/logs?from=${day}&to=${day}&utc=true&failed=true` : "/analytics?metric=errors&period=today"}`,
      };
    }
    case "budget": {
      const used = need.percent >= 100;
      const whose = { level: need.level, name: name ?? "", here: name ? "no" : "yes" };
      const of =
        need.currency != null
          ? wholeMoney(moneyIn(need.currency), need.amount)
          : need.measures === "token_budget"
            ? t("kaeso.today.budget.tokens", "{amount} tokens", { amount: formatTokens(Number(need.amount)) })
            : t("kaeso.today.budget.requests", "{amount} requests", { amount: formatNumber(Number(need.amount)) });
      return {
        title: used
          ? t(
              "kaeso.today.budget.gone",
              "{level, select, org {The organization} group {A group} member {A member} key {An API key} other {{here, select, yes {This project} other {{name}}}}} has used up a budget",
              whose,
            )
          : t(
              "kaeso.today.budget.runsOut",
              "{level, select, org {The organization} group {A group} member {A member} key {An API key} other {{here, select, yes {This project} other {{name}}}}} runs out of budget",
              whose,
            ),
        detail: joined(
          t("kaeso.today.budget.used", "{percent} of {amount} used", { percent: formatPercent(need.percent / 100, 0), amount: of }),
          used
            ? need.hard
              ? t("kaeso.today.budget.refuses", "requests are refused")
              : undefined
            : need.due
              ? t("kaeso.today.budget.until", "enough until {day}", { day: dayTo(need.due, day) })
              : undefined,
        ),
        href: need.level === "project" && base ? `${base}/limits` : `/settings/orgs/${org}/limits`,
      };
    }
    case "model_retiring": {
      const model = need.name ?? need.model_id;
      const gone = need.shutdown_on != null && need.shutdown_on <= day;
      return {
        title:
          need.shutdown_on == null || gone
            ? t("kaeso.today.model.gone", "{model} has been shut down", { model })
            : t("kaeso.today.model.goes", "{model} shuts down on {day}", { model, day: dayAndMonth(need.shutdown_on) }),
        detail: joined(
          others ?? (name ? t("kaeso.today.usedBy", "used by {name}", { name }) : undefined),
          need.replacement ? t("kaeso.today.model.instead", "{replacement} takes its place", { replacement: need.replacement }) : undefined,
        ),
        href: base ? `${base}/models?tab=retiring` : `${orgPath(org)}/projects`,
      };
    }
    case "model_line":
      return {
        title: t("kaeso.today.line.title", "{line} has a new model", { line: need.line }),
        detail: joined(t("kaeso.today.line.move", "{to} in place of {from}", { to: need.to, from: need.from }), name),
        href: base ? `${base}/models?model=${need.catalogue_model_id}` : `${orgPath(org)}/projects`,
      };
    case "tool_change":
      return {
        title: t("kaeso.today.tools.title", "{name} changed {count, plural, one {# tool} other {# tools}}", { name: need.name, count: need.tools }),
        detail: t("kaeso.today.tools.wait", "Nobody can call {count, plural, one {it} other {them}} until you approve", { count: need.tools }),
        href: `${orgPath(org)}/mcp-servers?server=${need.server_id}`,
      };
    case "mcp_sign_in":
      return {
        title: t("kaeso.today.mcp.title", "{name} is signed out", { name: need.name }),
        detail: joined(t("kaeso.today.mcp.detail", "Its tools need the sign-in again"), since),
        href: `${orgPath(org)}/mcp-servers?server=${need.server_id}`,
      };
    case "key_expiring":
      return {
        title: t("kaeso.today.expiring.title", "The API key {name} expires", { name: need.name }),
        detail: joined(need.due ? t("kaeso.today.expiring.on", "on {day}", { day: dayTo(need.due, day) }) : undefined, name),
        href: base ? `${base}/keys?key=${need.api_key_id}` : `${orgPath(org)}/projects`,
      };
    case "webhook_off":
      return {
        title: t("kaeso.today.webhook.title", "The webhook {name} is off", { name: need.name }),
        detail:
          need.last_status == null
            ? t("kaeso.today.webhook.unreachable", "Its receiver couldn't be reached 20 times in a row")
            : t("kaeso.today.webhook.status", "Its receiver answered {status} at the last of 20 tries", { status: need.last_status }),
        href: `/settings/orgs/${org}/webhooks`,
      };
  }
}

const COUNTED = {
  1: () => t("kaeso.today.needs.one", "One thing needs you"),
  2: () => t("kaeso.today.needs.two", "Two things need you"),
  3: () => t("kaeso.today.needs.three", "Three things need you"),
} as const;

/** How much waits for somebody, in words while there are few. */
export const needsTitle = (count: number): string =>
  count === 0
    ? t("kaeso.today.needs.none", "Nothing needs you")
    : (COUNTED[count as 1 | 2 | 3]?.() ?? t("kaeso.today.needs.many", "{count} things need you", { count: formatNumber(count) }));
