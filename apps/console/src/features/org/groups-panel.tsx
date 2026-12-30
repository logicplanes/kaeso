import { useMemo, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { Badge, Button, Empty, List, Text, Toolbar, icons } from "@logicplanes/kaeso-ui";
import { formatDate } from "@logicplanes/kaeso-ui/format";
import type { GroupView } from "~/api/generated/types";
import { groupsQuery } from "~/api/queries/groups";
import { useOrgRights } from "~/auth/session";
import { compareNames } from "~/format/collate";
import { t } from "~/i18n";
import { INSIDE_REACH, Reach } from "~/shell/on-press";
import { usePhone } from "~/shell/use-phone";
import { GroupBody, GroupSheet } from "./group-sheet";
import { LoadFailed } from "./load-failed";
import { CreateGroupDialog } from "./member-parts";
import { PageEmpty, PageFilters, PageWaits } from "~/shell/settings-page";

export function groupSourceLabel(source: string): string {
  switch (source) {
    case "scim":
      return t("org.groups.source.scim", "From SCIM");
    case "sso":
      return t("org.groups.source.sso", "From sign-ins");
    default:
      return t("org.groups.source.manual", "Made in Kaeso");
  }
}

export const groupMembersLabel = (count: number) => t("org.groups.memberCount", "{count, plural, one {# member} other {# members}}", { count });

function synced(g: GroupView): string {
  return g.synced_at
    ? t("org.groups.synced", "Synced {date}", { date: formatDate(g.synced_at) })
    : t("org.groups.created", "Made {date}", { date: formatDate(g.created_at) });
}

export function GroupsPanel({
  org,
  group,
  onGroup,
  creating,
  onCreating,
}: {
  org: string;
  group: string | undefined;
  onGroup: (group: string | undefined) => void;
  creating: boolean;
  onCreating: (creating: boolean) => void;
}) {
  const rights = useOrgRights(org);
  const groups = useQuery({ ...groupsQuery(org), enabled: rights.has("members.view") });
  const [query, setQuery] = useState("");
  const words = query.trim().toLocaleLowerCase();
  const list = useMemo(
    () =>
      [...(groups.data ?? [])]
        .filter((g) => !words || g.name.toLocaleLowerCase().includes(words) || !!g.external_id?.toLocaleLowerCase().includes(words))
        .sort((a, b) => compareNames(a.name, b.name)),
    [groups.data, words],
  );
  const phone = usePhone();
  const items = list.map((g) => ({
    id: g.id,
    textValue: g.name,
    title: g.name,
    subtitle: g.external_id && g.external_id !== g.name ? g.external_id : undefined,
    meta: (
      <>
        <Badge>{groupSourceLabel(g.source)}</Badge>
        {!phone && (
          <Text variant="small" tone="secondary" tabular>
            {groupMembersLabel(g.members)}
          </Text>
        )}
      </>
    ),
    date: phone ? `${groupMembersLabel(g.members)}\u00a0· ${synced(g)}` : synced(g),
  }));

  return (
    <>
      {groups.isPending && <PageWaits />}
      {groups.data?.length === 0 ? (
        <PageEmpty
          icon={icons.members}
          title={t("org.groups.none", "No groups yet")}
          description={t("org.groups.noneHint", "Groups come from SCIM or single sign-on, or you make one here.")}
        />
      ) : (
        <>
          <PageFilters>
            <Toolbar.Search
              aria-label={t("org.groups.search", "Search groups by name or identity provider id")}
              placeholder={t("org.groups.nameOrId", "Name or id")}
              value={query}
              onValueChange={setQuery}
            />
          </PageFilters>
          <Reach opens={[GroupBody]}>
            <List
              className={INSIDE_REACH}
              density="comfortable"
              aria-label={t("org.groups.title", "Groups")}
              items={items}
              wrapSubtitle
              loading={groups.isPending}
              ghost={groups.isPending && { meta: 2 }}
              activeRowId={group}
              onOpen={(item) => onGroup(item.id)}
              empty={
                groups.isError ? (
                  <LoadFailed query={groups} title={t("org.groups.loadFailed", "The groups couldn't load")} size="md" />
                ) : (
                  <Empty
                    size="card"
                    icon={icons.search}
                    title={t("org.groups.noneMatch", "No groups match “{query}”", { query: query.trim() })}
                    description={t("org.groups.searchAnother", "Search by another name or identity provider id.")}
                    actions={
                      <Button size="sm" onClick={() => setQuery("")}>
                        {t("org.groups.clearSearch", "Clear search")}
                      </Button>
                    }
                  />
                )
              }
            />
          </Reach>
        </>
      )}
      <GroupSheet org={org} groupId={group} onClose={() => onGroup(undefined)} />
      {creating && (
        <CreateGroupDialog
          org={org}
          onClose={() => onCreating(false)}
          onCreated={(id) => {
            onCreating(false);
            onGroup(id);
          }}
        />
      )}
    </>
  );
}
