import { useMemo, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import {
  AppFrame,
  Badge,
  Button,
  Checkbox,
  Empty,
  Input,
  Link,
  List,
  Radio,
  RadioGroup,
  SecretReveal,
  Select,
  SettingsGroup,
  SourceBadge,
  Sparkline,
  Status,
  StepDialog,
  icons,
  type StepDialogResult,
} from "@logicplanes/kaeso-ui";
import { docsPage } from "~/format/docs";
import { formatNumber, formatRelative } from "@logicplanes/kaeso-ui/format";
import { api, data } from "~/api/client";
import { fieldError } from "~/api/field-error";
import type { SourceCreated, SourceKindView } from "~/api/generated/types";
import { serviceAccountsQuery } from "~/api/queries/members";
import { sourcesQuery } from "~/api/queries/sources";
import { instanceOrigin } from "~/auth/addresses";
import { useApiMutation } from "~/auth/mutation";
import { useProjectRights } from "~/auth/rights";
import { LoadFailed } from "~/features/org/load-failed";
import { compareNames } from "~/format/collate";
import { dayLabel } from "~/format/period";
import { today } from "~/format/zone";
import { useEdited, useShownOnce } from "~/kaeso/unsaved";
import { t } from "~/i18n";
import { common } from "~/i18n/common";
import { ScopeTabs } from "~/kaeso/scope-tabs";
import { patchSearch, type SearchPatch } from "~/search";
import { usePageCreateAction } from "~/shell/create-action";
import { ProjectHeader } from "~/shell/project-header";
import { toast } from "~/shell/toast";
import { SOURCE_KINDS, eventsByDay, kindHint, kindName, statusLabel, statusTone, totals } from "./labels";
import { setupSnippets, sourceKeyQuestion } from "./setup";
import { SourceSheet } from "./source-sheet";
import { Connection } from "./connection";
import { usePhone } from "~/shell/use-phone";

export type SourcesSearch = { source?: string; scope?: "archived" | "all"; add?: boolean };

export function SourcesPage({ org, project, search }: { org: string; project: string; search: SourcesSearch }) {
  const navigate = useNavigate();
  const rights = useProjectRights(org, project);
  const scope = search.scope ?? "active";
  const sources = useQuery(sourcesQuery(org, project));
  const canAdd = rights.has("sources.manage");
  const [adding, setAdding] = useState(!!search.add && canAdd);
  usePageCreateAction(canAdd ? { label: t("project.sources.add", "Add source"), run: () => setAdding(true) } : null);

  const setSearch = (patch: SearchPatch<SourcesSearch>) => {
    void navigate({
      to: "/orgs/$org/projects/$project/sources",
      params: { org, project },
      search: patchSearch(search, patch, ["add"]),
      replace: true,
    });
  };

  const phone = usePhone();
  const list = useMemo(
    () =>
      [...(sources.data ?? [])]
        .filter((s) => (scope === "active" ? !s.archived_at : scope === "archived" ? !!s.archived_at : true))
        .sort((a, b) => compareNames(a.name, b.name)),
    [sources.data, scope],
  );
  const day = today();
  const items = list.map((s) => {
    const sum = totals(s);
    const days = eventsByDay(s, day);
    const refused =
      sum.refused > 0 ? (
        <Badge tone="warning">{t("project.sources.refusedCount", "{count, plural, one {# refused} other {# refused}}", { count: sum.refused })}</Badge>
      ) : null;
    const events = (
      <Sparkline
        aria-label={t("project.sources.eventsChart", "Events a day over the last 14 days")}
        values={days.map((d) => d.events)}
        labels={days.map((d) => dayLabel(d.day))}
        seriesLabel={t("project.sources.events", "Events")}
        formatValue={formatNumber}
        fromZero
        partial={{ ongoing: true }}
      />
    );
    const state = (
      <Status tone={statusTone(s.status)} size="sm">
        {statusLabel(s.status)}
      </Status>
    );
    return {
      id: s.id,
      textValue: s.name,
      title: s.name,
      leading: <SourceBadge kind={s.kind} size="md" decorative />,
      subtitle: s.last_event_at
        ? t("project.sources.lastEvent", "{kind} · last event {when}", { kind: kindName(s.kind), when: formatRelative(s.last_event_at) })
        : kindName(s.kind),
      // A phone's row has room for one of them over the state: what was refused, else the course of its events.
      meta: phone ? (
        (refused ?? events)
      ) : (
        <span className="flex items-center gap-12">
          {refused}
          {events}
          <span className="flex w-80 justify-end">{state}</span>
        </span>
      ),
      ...(phone ? { date: state } : {}),
    };
  });

  // Not even an archived one, so there is nothing to choose between.
  const nothing = sources.data?.length === 0;
  const bare = nothing || (sources.isSuccess && list.length === 0 && scope !== "archived");
  return (
    <>
      <ProjectHeader
        org={org}
        project={project}
        page={t("project.sources.title", "Sources")}
        path="sources"
        tabs={
          !nothing && (
            <ScopeTabs label={t("project.sources.title", "Sources")} value={scope} onChange={(v) => setSearch({ scope: v === "active" ? undefined : v })} />
          )
        }
        actions={
          bare ? undefined : canAdd ? (
            <Button size="sm" variant="primary" leadingIcon={icons.add} onClick={() => setAdding(true)}>
              {t("project.sources.add", "Add source")}
            </Button>
          ) : null
        }
      />
      <AppFrame.Body padding="list">
        {sources.isError ? (
          <LoadFailed query={sources} title={t("project.sources.listFailed", "The sources couldn't load")} size="md" />
        ) : (
          <List
            aria-label={t("project.sources.title", "Sources")}
            items={items}
            loading={sources.isPending}
            activeRowId={search.source}
            onOpen={(item) => setSearch({ source: item.id })}
            ghost={{ leading: true, meta: 1 }}
            empty={
              scope === "archived" && !nothing ? (
                <Empty
                  icon={icons.source}
                  title={t("project.sources.noneArchived", "No archived sources")}
                  description={t("project.sources.noneArchivedHint", "Archived sources stay here with their requests; their keys no longer work.")}
                />
              ) : (
                <Empty
                  icon={icons.source}
                  title={t("project.sources.none", "No sources yet")}
                  description={t("project.sources.noneHint", "Count the requests Claude Code, Codex or a gateway make without going through Kaeso.")}
                  actions={
                    <>
                      {canAdd && (
                        <Button size="sm" variant="primary" leadingIcon={icons.add} onClick={() => setAdding(true)}>
                          {t("project.sources.add", "Add source")}
                        </Button>
                      )}
                      <Link variant="action" href={docsPage("/sources")} external>
                        {t("project.sources.readAbout", "Read about sources")}
                      </Link>
                    </>
                  }
                />
              )
            }
          />
        )}
      </AppFrame.Body>
      <SourceSheet org={org} project={project} sourceId={search.source} onClose={() => setSearch({ source: undefined })} />
      {adding && (
        <AddSourceDialog
          org={org}
          project={project}
          onClose={() => {
            setAdding(false);
            if (search.add) setSearch({});
          }}
        />
      )}
    </>
  );
}

/** Who a new source's requests count for when an event names nobody Kaeso knows: the person adding it, or a service account. */
const ME = "me";

function AddSourceDialog({ org, project, onClose }: { org: string; project: string; onClose: () => void }) {
  const rights = useProjectRights(org, project);
  const accounts = useQuery({ ...serviceAccountsQuery(org, project), enabled: rights.has("service_accounts.view") });
  const [kind, setKind] = useState<SourceKindView>("claude_code");
  const [name, setName] = useState<string | null>(null);
  const [owner, setOwner] = useState(ME);
  const [matchMembers, setMatchMembers] = useState(false);
  const [content, setContent] = useState(false);
  const [created, setCreated] = useState<SourceCreated | null>(null);
  const shownName = name ?? kindName(kind);
  const once = useShownOnce(!!created, onClose, sourceKeyQuestion());
  const unsaved = useEdited([name, owner, matchMembers, content]);
  const create = useApiMutation({
    mutationFn: async () =>
      data(
        await api.POST("/platform/v1/orgs/{org}/projects/{project}/sources", {
          params: { path: { org, project } },
          body: {
            kind,
            name: shownName.trim(),
            match_members: matchMembers,
            content,
            ...(owner === ME ? {} : { service_account_id: owner }),
          },
        }),
      ),
    invalidates: [["orgs", org, "projects", project, "sources"]],
    onSuccess: (c) => {
      toast(t("project.sources.added", "Source {name} added", { name: c.source.name }));
      setCreated(c);
    },
  });
  const owners = [
    { value: ME, label: t("project.sources.countsForMe", "You") },
    ...[...(accounts.data ?? [])]
      .sort((a, b) => compareNames(a.name, b.name))
      .map((a) => ({ value: a.id, label: t("project.sources.countsForAccount", "{name} (service account)", { name: a.name }) })),
  ];
  const result: StepDialogResult | undefined = created
    ? {
        size: "lg",
        title: t("project.sources.connect", "Connect {name}", { name: created.source.name }),
        description: t("project.sources.connectHint", "Put these lines where they go; the key is already in them."),
        footer: <Button onClick={once.done}>{common.done()}</Button>,
        content: (
          <div className="flex flex-col gap-24">
            <Connection org={org} project={project} source={created.source} />
            <SecretReveal
              secret={created.key}
              name={created.source.name}
              baseUrl={instanceOrigin()}
              onCopied={once.onCopied}
              snippets={setupSnippets({
                kind: created.source.kind,
                ingestUrl: created.source.ingest_url,
                secret: created.key,
                content: created.source.content,
              })}
            />
          </div>
        ),
      }
    : undefined;
  return (
    <>
      <StepDialog
        open
        unsaved={unsaved}
        onOpenChange={(o) => !o && (created ? once.done() : onClose())}
        result={result}
        title={t("project.sources.add", "Add source")}
        submitLabel={t("project.sources.add", "Add source")}
        submitting={create.isPending}
        onSubmit={() => shownName.trim() && create.mutate()}
        refusedStep={create.error?.param === "name" ? "details" : undefined}
        size="md"
        steps={[
          {
            id: "kind",
            title: t("project.sources.whatReports", "What reports to Kaeso?"),
            description: t("project.sources.whatReportsHint", "Its requests still go straight to their provider; Kaeso only counts and logs them."),
            content: (
              <RadioGroup
                variant="cards"
                aria-label={t("project.sources.kindLabel", "Kind of source")}
                value={kind}
                onValueChange={(v) => setKind(v as SourceKindView)}
              >
                {SOURCE_KINDS.map((k) => (
                  <Radio key={k} value={k} label={<SourceBadge kind={k} withName className="align-top" />} description={kindHint(k)} />
                ))}
              </RadioGroup>
            ),
          },
          {
            id: "details",
            title: t("project.sources.whose", "Whose requests are they?"),
            description: t("project.sources.whoseHint", "An event's email address finds the member; the rest count for whom you choose here."),
            blockedReason: shownName.trim() ? undefined : t("project.sources.giveName", "Give it a name"),
            content: (
              <div className="flex flex-col gap-16">
                <Input
                  label={common.name()}
                  placeholder={t("project.sources.nameExample", "Claude Code, Ada's laptop")}
                  value={shownName}
                  onChange={(e) => {
                    setName(e.target.value);
                    if (create.isError) create.reset();
                  }}
                  error={fieldError(create.error, "name")}
                  autoFocus
                  maxLength={100}
                />
                <Select
                  label={t("project.sources.countsFor", "Counts for")}
                  description={t("project.sources.countsForHint", "Whom requests count for when an event names nobody Kaeso knows.")}
                  options={owners}
                  value={owner}
                  onValueChange={(v: string) => setOwner(v)}
                  fullWidth
                />
                <SettingsGroup aria-label={t("project.sources.options", "Options")}>
                  <Checkbox
                    variant="card"
                    label={t("project.sources.matchMembers", "Match members by email")}
                    description={t("project.sources.matchMembersHint", "An event with a member's email address counts for that member.")}
                    checked={matchMembers}
                    onCheckedChange={setMatchMembers}
                  />
                  <Checkbox
                    variant="card"
                    label={t("project.sources.content", "Keep prompts and replies")}
                    description={t("project.sources.contentHint", "Only what the client sends, and only where the project keeps content.")}
                    checked={content}
                    onCheckedChange={setContent}
                  />
                </SettingsGroup>
              </div>
            ),
          },
        ]}
      />
      {once.confirm}
    </>
  );
}
