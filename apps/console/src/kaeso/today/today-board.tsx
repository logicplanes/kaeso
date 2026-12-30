import { useState, type ReactNode } from "react";
import { useQuery } from "@tanstack/react-query";
import { ProviderBadge, Skeleton } from "@logicplanes/kaeso-ui";
import type { Overview } from "~/api/generated/types";
import { orgCredentialsQuery } from "~/api/queries/credentials";
import { catalogueQuery } from "~/api/queries/models";
import { overviewQuery } from "~/api/queries/overview";
import { orgProjectsQuery } from "~/api/queries/projects";
import { usageSpanQuery } from "~/api/queries/usage";
import { useProjectRights } from "~/auth/rights";
import { useOrgRights, useRequestLogs } from "~/auth/session";
import { LoadFailed } from "~/features/org/load-failed";
import { dayIn } from "~/format/clock";
import { dayFormat } from "~/format/period";
import { t } from "~/i18n";
import { useOrgMoney } from "~/kaeso/org-money";
import { ProjectPicture } from "~/kaeso/project-picture";
import { useProviders } from "~/kaeso/providers";
import { orgPath, projectPath } from "~/shell/pages";
import { useRoom } from "~/kaeso/tiles/drawing";
import { useLate } from "~/shell/use-loading";
import { BigDial, figureToday, PHONE, SmallDials, writeIn } from "./dial-art";
import { clockOf, dialOf, polar, QUARTERS, type Figure } from "./dial";
import { useFirst, waiting } from "./first-tile";
import { tail } from "~/format/id-tail";
import { HoursTile, type HourRow } from "./hours-tile";
import { MonthTile } from "./month-tile";
import { monthOf } from "./month";
import { NeedsTile } from "./needs-tile";

const weekday = dayFormat({ weekday: "long" });
// How long the board waits for the words that decide its height, in milliseconds.
const TOO_LONG = 3000;
const DAY = 86_400_000;

interface Scope {
  org: string;
  project?: string | undefined;
  showCost: boolean;
}

/** The board's own shape while its figures are on their way: the dial's face, and lines where words will stand. */
function Waiting() {
  const plate = "min-w-0 rounded-panel bg-fill-1";
  return (
    <div className="today-board" aria-busy>
      <section className={`${plate} today-dial relative`} style={{ gridArea: "dial" }}>
        <svg viewBox="0 0 200 200" className="absolute inset-0 m-auto h-4/5 w-4/5" aria-hidden>
          {Array.from({ length: QUARTERS }, (_, i) => {
            const [cx, cy] = polar(100, 92, i);
            return <circle key={i} cx={cx} cy={cy} r={1} fill="var(--today-usual)" />;
          })}
        </svg>
      </section>
      {["need", "one", "two"].map((area) => (
        <section key={area} className={`${plate} p-20 ${area === "need" ? "" : "today-small"}`} style={{ gridArea: area }}>
          <Skeleton shape="line" className="w-3/5" />
        </section>
      ))}
      <div className="today-low">
        {["month", "hours"].map((area) => (
          <section key={area} className={`${plate} p-20`} style={{ gridArea: area }}>
            <Skeleton shape="line" className="w-2/5" />
          </section>
        ))}
      </div>
    </div>
  );
}

// Of a new scope, as many as a board has room for.
const UNUSED = 8;
const NOTHING = { requests: 0, errors: 0, tokens: 0, cost: null };
const NO_HOURS = { requests: [], errors: [], tokens: [], cost: [] };

/** Whose day the hours show: each project's, or where there is one alone, its models'. */
function useRows(
  { org, project }: Scope,
  overview: Overview,
  figure: Figure,
): { rows: HourRow[]; total: number; models: boolean; all: string; waits: boolean } {
  const projects = useQuery({ ...orgProjectsQuery(org, true), enabled: !project });
  const { today } = overview;
  const active = projects.data?.filter((p) => !p.archived_at);
  const only = !project && active?.length === 1 && (today?.projects_total ?? 0) <= 1 ? active[0]?.id : undefined;
  const one = useQuery({ ...overviewQuery(org, only), enabled: !!only });
  // Who may not see its usage by itself still sees its day among the organization's.
  const alone = project ?? (one.data && !one.data.today ? undefined : only);
  const measured = figure === "requests" ? "&metric=requests" : figure === "errors" ? "&metric=errors" : figure === "tokens" ? "&metric=tokens" : "";
  const seesAll = useOrgRights(org).has("projects.view.all");
  const logged = useRequestLogs();
  const logs = useProjectRights(org, alone ?? "").has("logs.metadata.view") && logged;
  const own = project ? today : one.data?.today;
  // Before anything was used today, what could be stands there already.
  const models = useQuery({ ...catalogueQuery(org, alone ?? ""), enabled: !!alone && own?.models.length === 0 });
  if (alone) {
    const listed = own?.models.length
      ? own.models
      : (models.data ?? [])
          .slice(0, UNUSED)
          .map((m) => ({ key: `${m.provider}/${m.model_id}`, name: m.effective.display_name ?? null, so_far: NOTHING, hours: NO_HOURS }));
    return {
      models: true,
      waits: one.isLoading || models.isLoading,
      total: own?.models.length ? own.models_total : listed.length,
      all: `${projectPath(org, alone)}/analytics?period=today&view=list${measured}`,
      rows: listed.map((m) => {
        const [provider = "", ...rest] = m.key.split("/");
        const model = rest.join("/");
        return {
          id: m.key,
          label: m.name ?? (model || t("project.overview.noModel", "No model")),
          mark: <ProviderBadge provider={provider} model={model} decorative />,
          href:
            own && logs
              ? `${projectPath(org, alone)}/logs?${new URLSearchParams({ from: own.day, to: own.day, model: m.key }).toString()}`
              : `${projectPath(org, alone)}/analytics?period=today${measured}`,
          so_far: m.so_far,
          hours: m.hours,
        };
      }),
    };
  }
  const listed = today?.projects.length
    ? today.projects
    : (projects.data ?? [])
        .filter((p) => !p.archived_at)
        .slice(0, UNUSED)
        .map((p) => ({ project_id: p.id, so_far: NOTHING, hours: NO_HOURS }));
  return {
    models: false,
    waits: projects.isLoading,
    total: today?.projects.length ? today.projects_total : listed.length,
    all: `${orgPath(org)}/analytics?period=today&view=list${measured}`,
    rows: listed.map((p) => {
      const found = projects.data?.find((x) => x.id === p.project_id);
      return {
        id: p.project_id,
        label:
          found?.name ??
          (projects.isPending
            ? "…"
            : projects.isSuccess && seesAll
              ? t("kaeso.analytics.deletedProject", "Deleted project")
              : t("kaeso.analytics.unseenProject", "Project {id}", { id: tail(p.project_id) })),
        mark: found && <ProjectPicture org={org} project={found} />,
        href: found ? projectPath(org, p.project_id) : `${orgPath(org)}/analytics?period=today${measured}`,
        so_far: p.so_far,
        hours: p.hours,
      };
    }),
  };
}

function Board({ scope, overview, never, step, hasKeys }: { scope: Scope; overview: Overview; never: boolean; step: ReactNode; hasKeys: boolean }) {
  const { org, project, showCost } = scope;
  const { today, month, at } = overview;
  const money = useOrgMoney(org);
  const providers = useProviders(org);
  const orgRights = useOrgRights(org);
  const projectRights = useProjectRights(org, project ?? "");
  const projects = useQuery({ ...orgProjectsQuery(org, true), enabled: !project });
  const [figure, setFigure] = useState<Figure>("requests");
  const { models, ...listed } = useRows(scope, overview, figure);
  // Who sees every project also sees what is logged of them; of a single one the page knows it.
  const logs = useRequestLogs() && (project ? projectRights.has("logs.metadata.view") : orgRights.has("projects.view.all"));
  const [hour, setHour] = useState<number | null>(null);
  const [room, { width }] = useRoom<HTMLDivElement>();
  const zone = overview.time_zone;
  const day = today?.day ?? dayIn(zone)(Date.parse(at));
  // The month's days are those of UTC.
  const dayOver = (Date.parse(at) % DAY) / DAY;
  const drawn = month && monthOf(month, showCost, dayOver, overview.currency);
  const needs = (
    <NeedsTile
      overview={overview}
      names={{ org, project, logs, day, zone, projectName: (id) => projects.data?.find((p) => p.id === id)?.name, providerName: providers.name }}
      hasKeys={hasKeys}
      budgetLasts={drawn?.budget !== undefined && drawn.end !== undefined ? drawn.end <= drawn.budget : undefined}
    />
  );
  // Without the right to see usage only what waits for somebody is left to say.
  if (!today || !month) return <div className="flex flex-1 flex-col">{needs}</div>;
  const figures: Figure[] = showCost ? ["requests", "cost", "errors"] : ["requests", "tokens", "errors"];
  const [a = "cost", b = "errors"] = figures.filter((f) => f !== figure);
  const base = project ? projectPath(org, project) : orgPath(org);
  const maySet = project ? projectRights.has("limits.manage") : orgRights.has("org.limits.manage");
  const big = dialOf(today, figure);
  const clock = clockOf(today, at, zone);
  const lastDay = month.days.at(-1)!.day;
  const small = (f: Figure, area: string) => ({ figure: f, area, x: dialOf(today, f), write: writeIn(f, money) });
  return (
    <div ref={room} className="today-board">
      <section
        className="today-dial tiles-blue relative min-w-0 overflow-hidden rounded-panel bg-fill-1"
        style={{ gridArea: "dial" }}
        aria-label={figureToday(figure)}
      >
        <BigDial
          x={big}
          figure={figure}
          write={writeIn(figure, money)}
          clock={clock}
          usualDay={t("kaeso.today.usualDay", "A usual {weekday}", { weekday: weekday(day) })}
          hour={hour}
          onHour={setHour}
        />
      </section>
      {step ?? needs}
      <SmallDials dials={[small(a, "one"), small(b, "two")]} now={clock.now} board={width} onPress={setFigure} />
      <div className="today-low">
        <MonthTile
          currency={overview.currency}
          month={month}
          money={money}
          showCost={showCost}
          dayOver={dayOver}
          href={`${base}/analytics?from=${lastDay.slice(0, 8)}01&to=${lastDay}${showCost ? "" : "&metric=requests"}`}
          setBudget={showCost && !never && maySet ? (project ? `${base}/limits` : `/settings/orgs/${org}/limits`) : undefined}
        />
        <HoursTile
          title={models ? t("kaeso.today.modelsByHour", "Models by the hour") : t("kaeso.today.projectsByHour", "Projects by the hour")}
          phone={width < PHONE}
          {...listed}
          figure={figure}
          write={writeIn(figure, money)}
          clock={clock}
          hour={hour}
          onHour={setHour}
        />
      </div>
    </div>
  );
}

/** How an organization or a project is doing right now, as one board. */
export function TodayBoard({ before, ...scope }: Scope & { before?: ReactNode }) {
  const { org, project } = scope;
  const overview = useQuery(overviewQuery(org, project));
  const rights = useOrgRights(org);
  const mayUsage = rights.has("usage.org.view") || !!project;
  const keys = useQuery({ ...orgCredentialsQuery(org), enabled: !project && rights.has("provider_credentials.view") });
  const idle = overview.data?.today?.so_far.requests === 0;
  // Only a day without a request can be one before the first.
  const span = useQuery({ ...usageSpanQuery(org, project), enabled: mayUsage && idle });
  const never = idle && !!span.data && !span.data.first_day;
  // Where nothing waits for somebody, its place says what is in order, or what is to do first.
  const calm = overview.data?.needs.data.length === 0;
  const first = useFirst(org, project, idle && calm, never);
  // Both are as tall as their words, so the board comes with them, unless an answer takes too long. One that stands already, as when
  // a new day begins, stays.
  const place = `${org} ${project ?? ""}`;
  const [stands, setStands] = useState("");
  const asks = first.waits || (idle && waiting(span)) || (calm && !project && waiting(keys));
  const waits = !useLate(asks, TOO_LONG) && asks;
  if (overview.data && !waits && stands !== place) setStands(place);
  return (
    <div className="today-page flex min-h-full flex-col gap-8 px-gutter pt-8 pb-24">
      {before}
      {overview.data && (!waits || stands === place) ? (
        <Board scope={scope} overview={overview.data} never={never} step={first.step} hasKeys={!!keys.data?.length} />
      ) : overview.isError ? (
        <section className="flex min-h-320 flex-1 flex-col justify-center rounded-panel bg-fill-1">
          <LoadFailed title={t("kaeso.today.failedToLoad", "These figures didn't load")} query={overview} />
        </section>
      ) : (
        <Waiting />
      )}
    </div>
  );
}
