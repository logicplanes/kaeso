import { useMemo, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { Badge, Button, Empty, FilterRow, Input, List, icons } from "@logicplanes/kaeso-ui";
import { formatDate } from "@logicplanes/kaeso-ui/format";
import type { GroupView } from "~/api/generated/types";
import { groupsQuery } from "~/api/queries/groups";
import { useOrgRights } from "~/auth/session";
import { compareNames } from "~/format/collate";
import { t } from "~/i18n";
import { Reach } from "~/shell/on-press";
import { GroupBody, GroupSheet } from "./group-sheet";
import { LoadFailed } from "./load-failed";
import { CreateGroupDialog } from "./member-parts";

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
  const items = list.map((g) => ({
    id: g.id,
    textValue: g.name,
    title: g.name,
    subtitle: g.external_id && g.external_id !== g.name ? g.external_id : undefined,
    meta: (
      <>
        <Badge>{groupSourceLabel(g.source)}</Badge>
        <Badge tone="outline">{groupMembersLabel(g.members)}</Badge>
      </>
    ),
    date: synced(g),
  }));
  const canCreate = rights.has("members.rights.update");
  const opening = CreateGroupDialog.useWaiting();

  return (
    <>
      <FilterRow>
        <div className="min-w-0 flex-1 basis-160 sm:w-240 sm:flex-none">
          <Input
            type="search"
            size="sm"
            aria-label={t("org.groups.search", "Search groups")}
            placeholder={t("org.groups.nameOrId", "Name or identity provider id")}
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onClear={() => setQuery("")}
          />
        </div>
      </FilterRow>
      <Reach opens={[GroupBody]}>
        <List
          density="comfortable"
          aria-label={t("org.groups.title", "Groups")}
          items={items}
          wrapSubtitle
          loading={groups.isPending}
          ghost={!groups.isError && { meta: 2 }}
          onOpen={(item) => onGroup(item.id)}
          empty={
            groups.isError ? (
              <LoadFailed query={groups} title={t("org.groups.loadFailed", "The groups couldn't load")} size="md" />
            ) : words ? (
              <Empty
                title={t("org.groups.noneMatch", "No groups match “{query}”", { query: query.trim() })}
                description={t("org.groups.searchAnother", "Search by another name or identity provider id.")}
                actions={<Button onClick={() => setQuery("")}>{t("org.groups.clearSearch", "Clear search")}</Button>}
              />
            ) : (
              <Empty
                icon={icons.members}
                title={t("org.groups.none", "No groups yet")}
                description={t("org.groups.noneHint", "Groups arrive through SCIM or a sign-in's group claim, or you make one here.")}
                actions={
                  canCreate ? (
                    <Button variant="primary" leadingIcon={icons.add} loading={opening} onClick={() => onCreating(true)}>
                      {t("org.groups.create", "Create group")}
                    </Button>
                  ) : undefined
                }
              />
            )
          }
        />
      </Reach>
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
