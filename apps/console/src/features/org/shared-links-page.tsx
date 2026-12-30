import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { DialogScope, Empty, Input, List, Text, icons, type ListGroup, type ListItemData } from "@logicplanes/kaeso-ui";
import type { SharedLinkView } from "~/api/generated/types";
import { securityQuery } from "~/api/queries/orgs";
import { orgProjectsQuery } from "~/api/queries/projects";
import { sharedLinksQuery } from "~/api/queries/shared-links";
import { useOrgRights, useSession } from "~/auth/session";
import { fullDayLabel } from "~/format/period";
import { t } from "~/i18n";
import { audienceLabel, endLabel, openedLabel, useLinkActions } from "~/kaeso/share-links";
import { Late } from "~/shell/late";
import { lazyReady } from "~/shell/lazy-ready";
import { PageEmpty, PageFilters, PageSection } from "~/shell/settings-page";
import { usePhone } from "~/shell/use-phone";
import { LoadFailed } from "./load-failed";
import { OrgPage } from "./org-page";
import { useOrgPartyName } from "./party";

const ChangeLink = lazyReady(() => import("~/shell/late-windows").then(async (late) => (await late.shareDialog()).ChangeLinkDialog));

// With fewer links than this one sees them all at once, and a search would only stand in the way.
const SEARCHED = 8;

export function kindLabel(kind: string): string {
  switch (kind) {
    case "member":
      return t("org.shared.kindMember", "Member stats");
    case "budget":
      return t("org.shared.kindBudget", "Budget status");
    case "project_card":
      return t("org.shared.kindCard", "Project summary");
    default:
      return t("org.shared.kindAnalytics", "Analytics");
  }
}

// Budgets show the present; the other links a window of days, live or as it was.
function periodLabel(l: SharedLinkView): string | null {
  if (l.kind === "budget") return null;
  if (l.live) return l.days ? t("org.shared.lastDays", "{count, plural, one {Last day} other {Last # days}}", { count: l.days }) : null;
  return l.from && l.to ? t("org.shared.snapshot", "{from} to {to}", { from: fullDayLabel(l.from), to: fullDayLabel(l.to) }) : null;
}

const has = (text: string, q: string) => text.toLocaleLowerCase().includes(q.trim().toLocaleLowerCase());

export function SharedLinksPage({ org }: { org: string }) {
  const { demo } = useSession();
  const rights = useOrgRights(org);
  const links = useQuery({ ...sharedLinksQuery(org), enabled: rights.has("usage.share") });
  const policy = useQuery({ ...securityQuery(org), enabled: rights.has("usage.share") }).data?.shared_links;
  const projects = useQuery(orgProjectsQuery(org, true));
  const party = useOrgPartyName(org);
  const [q, setQ] = useState("");
  const [changing, setChanging] = useState<SharedLinkView>();
  const actions = useLinkActions(org, setChanging);
  const phone = usePhone();
  const manages = rights.has("usage.share.manage");
  const all = links.data ?? [];
  const facts = (l: SharedLinkView) =>
    [
      kindLabel(l.kind),
      l.project ? (projects.data?.find((p) => p.id === l.project)?.name ?? "…") : null,
      periodLabel(l),
      manages ? party({ kind: "user", id: l.created_by }) : null,
    ].filter((f): f is string => !!f);
  const rows = q.trim() ? all.filter((l) => has([l.title, ...facts(l)].join(" "), q)) : all;
  const item = (l: SharedLinkView): ListItemData => ({
    id: l.id,
    textValue: l.title,
    title: l.title,
    ...(phone
      ? {
          subtitle: (
            <span className="flex min-w-0 flex-col">
              <span className="truncate">{facts(l).join("\u00a0· ")}</span>
              <span className="text-wrap">{[endLabel(l), openedLabel(l)].join("\u00a0· ")}</span>
            </span>
          ),
          actions: actions.of(l, true),
        }
      : {
          subtitle: facts(l).join("\u00a0· "),
          meta: (
            <span className="flex items-center gap-12">
              <span className="flex flex-col items-end">
                <Text variant="small">{openedLabel(l)}</Text>
                <Text variant="small" tone="secondary">
                  {endLabel(l)}
                </Text>
              </span>
              {actions.of(l, true)}
            </span>
          ),
        }),
  });
  // Who a link reaches is what one looks for first, so what anyone can open stands together and on top.
  const groups: ListGroup[] = ["anyone", "members"].flatMap((audience) => {
    const own = rows.filter((l) => l.audience === audience);
    return own.length ? [{ id: audience, title: audienceLabel({ audience }), count: own.length, items: own.map(item) }] : [];
  });
  return (
    <OrgPage org={org} title={t("org.shared.title", "Shared links")} hidden={t("org.shared.hidden", "You can't see shared links here")} right="usage.share">
      <PageSection title={manages ? t("org.shared.everyones", "Every member's links") : t("org.shared.yours", "Your links")}>
        {all.length > SEARCHED && (
          <PageFilters>
            <div className="min-w-0 flex-1 basis-160 sm:max-w-240">
              <Input
                type="search"
                size="sm"
                aria-label={t("org.shared.search", "Search shared links")}
                placeholder={t("org.shared.searchBy", "Title, project or person")}
                value={q}
                onChange={(e) => setQ(e.target.value)}
                onClear={() => setQ("")}
              />
            </div>
          </PageFilters>
        )}
        {links.isSuccess && all.length === 0 ? (
          <PageEmpty
            icon={icons.alias}
            title={t("org.shared.none", "No shared links")}
            description={t("org.shared.noneHint", "Press Share on Analytics, an overview, a project's limits or a member to make one.")}
          />
        ) : (
          <List
            density="comfortable"
            aria-label={t("org.shared.title", "Shared links")}
            {...(groups.length ? { groups } : { items: [] })}
            {...(demo ? {} : { onOpen: (row) => setChanging(all.find((l) => l.id === row.id)) })}
            loading={links.isPending}
            ghost={links.isPending && { meta: 1 }}
            empty={
              links.isError ? (
                <LoadFailed query={links} title={t("org.shared.loadFailed", "The shared links couldn't load")} size="md" />
              ) : (
                <Empty size="card" icon={icons.search} title={t("org.shared.noMatch", "No links match “{q}”", { q: q.trim() })} />
              )
            }
          />
        )}
      </PageSection>
      {actions.dialogs}
      <DialogScope open={!!changing}>
        {changing && policy && (
          <Late onFail={() => setChanging(undefined)}>
            <ChangeLink org={org} link={changing} anyone={policy.allow === "anyone"} maxDays={policy.max_days ?? null} onClose={() => setChanging(undefined)} />
          </Late>
        )}
      </DialogScope>
    </OrgPage>
  );
}
