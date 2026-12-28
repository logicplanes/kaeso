import { startTransition, useCallback, useMemo, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { AppFrame, FilterChip, Select, Toolbar } from "@logicplanes/kaeso-ui";
import type { ProjectMcpServerView } from "~/api/generated/types";
import { projectServersQuery, projectToolsQuery } from "~/api/queries/tools";
import { LoadFailed } from "~/features/org/load-failed";
import { t } from "~/i18n";
import { HINTS, hintLabel } from "~/kaeso/mcp-servers";
import { PhoneFilters } from "~/kaeso/phone-filters";
import type { SearchPatch } from "~/search";
import { usePhone } from "~/shell/use-phone";
import { ToolRows, readTool } from "./tool-rows";
import { STATES, stateWord } from "./tool-state";
import type { ToolsSearch } from "./tools-page";

const NO_SERVERS: ProjectMcpServerView[] = [];

/** The field keeps what is typed for itself: the rows may follow a moment later, and no key ever waits for them. */
function ToolSearch({ onQuery }: { onQuery: (query: string) => void }) {
  const [typed, setTyped] = useState("");
  return (
    <Toolbar.Search
      aria-label={t("project.tools.search", "Search tools")}
      placeholder={t("project.tools.searchPlaceholder", "Tool or description")}
      value={typed}
      onValueChange={(next) => {
        setTyped(next);
        startTransition(() => onQuery(next));
      }}
    />
  );
}

export function ToolsTab({
  org,
  project,
  search,
  setSearch,
}: {
  org: string;
  project: string;
  search: ToolsSearch;
  setSearch: (patch: SearchPatch<ToolsSearch>) => void;
}) {
  const phone = usePhone();
  const tools = useQuery(projectToolsQuery(org, project));
  const servers = useQuery(projectServersQuery(org, project));
  const [query, setQuery] = useState("");
  // A new field, empty, each time the search is cleared from below it.
  const [cleared, setCleared] = useState(0);
  const clear = useCallback(() => {
    setQuery("");
    setCleared((n) => n + 1);
  }, []);
  const facts = useMemo(() => (tools.data ?? []).filter((x) => x.state !== "removed").map(readTool), [tools.data]);
  const serverName = (id: string) => servers.data?.find((s) => s.id === id)?.name ?? id;
  const none = tools.isSuccess && facts.length === 0;
  return (
    <>
      <AppFrame.Body
        padding="list"
        top={
          !none && (
            <Toolbar aria-label={t("project.tools.filter", "Filter tools")}>
              <ToolSearch key={cleared} onQuery={setQuery} />
              {phone ? (
                <PhoneFilters
                  set={[
                    ...(search.server
                      ? [
                          {
                            id: "server",
                            label: t("project.tools.server", "Server"),
                            value: serverName(search.server),
                            onRemove: () => setSearch({ server: undefined }),
                          },
                        ]
                      : []),
                    ...(search.state
                      ? [
                          {
                            id: "state",
                            label: t("project.tools.state", "State"),
                            value: stateWord(search.state).label,
                            onRemove: () => setSearch({ state: undefined }),
                          },
                        ]
                      : []),
                    ...(search.hint
                      ? [
                          {
                            id: "hint",
                            label: t("project.tools.hint", "Effect"),
                            value: hintLabel(search.hint),
                            onRemove: () => setSearch({ hint: undefined }),
                          },
                        ]
                      : []),
                  ]}
                >
                  <Select
                    fullWidth
                    aria-label={t("project.tools.server", "Server")}
                    value={search.server ?? "any"}
                    onValueChange={(v) => setSearch({ server: v === "any" ? undefined : v })}
                    options={[
                      { value: "any", label: t("project.tools.everyServer", "Every server") },
                      ...(servers.data ?? []).map((s) => ({ value: s.id, label: s.name })),
                    ]}
                  />
                  <Select
                    fullWidth
                    aria-label={t("project.tools.state", "State")}
                    value={search.state ?? "any"}
                    onValueChange={(v) => setSearch({ state: STATES.find((s) => s === v) })}
                    options={[
                      { value: "any", label: t("project.tools.anyState", "Any state") },
                      ...STATES.map((s) => ({ value: s, label: stateWord(s).label })),
                    ]}
                  />
                  <Select
                    fullWidth
                    aria-label={t("project.tools.hint", "Effect")}
                    value={search.hint ?? "any"}
                    onValueChange={(v) => setSearch({ hint: HINTS.find((h) => h === v) })}
                    options={[{ value: "any", label: t("project.tools.anyHint", "Any effect") }, ...HINTS.map((h) => ({ value: h, label: hintLabel(h) }))]}
                  />
                </PhoneFilters>
              ) : (
                <>
                  <FilterChip
                    property={t("project.tools.server", "Server")}
                    operator={t("logs.filter.is", "is")}
                    value={search.server ? serverName(search.server) : t("logs.filter.any", "any")}
                    values={(servers.data ?? []).map((s) => ({ value: s.id, label: s.name }))}
                    selected={search.server ? [search.server] : []}
                    onSelectedChange={(v) => setSearch({ server: v[0] })}
                    {...(search.server ? { onRemove: () => setSearch({ server: undefined }) } : {})}
                  />
                  <FilterChip
                    property={t("project.tools.state", "State")}
                    operator={t("logs.filter.is", "is")}
                    value={search.state ? stateWord(search.state).label : t("logs.filter.any", "any")}
                    values={STATES.map((s) => ({ value: s, label: stateWord(s).label }))}
                    selected={search.state ? [search.state] : []}
                    onSelectedChange={(v) => setSearch({ state: STATES.find((s) => s === v[0]) })}
                    {...(search.state ? { onRemove: () => setSearch({ state: undefined }) } : {})}
                  />
                  <FilterChip
                    property={t("project.tools.hint", "Effect")}
                    operator={t("logs.filter.is", "is")}
                    value={search.hint ? hintLabel(search.hint) : t("logs.filter.any", "any")}
                    values={HINTS.map((h) => ({ value: h, label: hintLabel(h) }))}
                    selected={search.hint ? [search.hint] : []}
                    onSelectedChange={(v) => setSearch({ hint: HINTS.find((h) => h === v[0]) })}
                    {...(search.hint ? { onRemove: () => setSearch({ hint: undefined }) } : {})}
                  />
                </>
              )}
            </Toolbar>
          )
        }
      >
        {tools.isError || servers.isError ? (
          <LoadFailed query={tools.isError ? tools : servers} title={t("project.tools.loadFailed", "The tools couldn't load")} />
        ) : (
          <ToolRows
            org={org}
            project={project}
            search={search}
            setSearch={setSearch}
            query={query}
            onClearQuery={clear}
            facts={facts}
            servers={servers.data ?? NO_SERVERS}
            loading={tools.isPending || servers.isPending}
          />
        )}
      </AppFrame.Body>
    </>
  );
}
