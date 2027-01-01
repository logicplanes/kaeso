import { useMemo } from "react";
import { queryOptions, type QueryKey } from "@tanstack/react-query";
import { api, data } from "~/api/client";
import { ApiError } from "~/api/errors";
import { fresh } from "~/api/fresh";
import type { KeyView } from "~/api/generated/types";
import { allKeysQuery, type KeyFilter } from "~/api/queries/keys";
import { myKeysQuery } from "~/api/queries/me";
import { useProjectRights } from "~/auth/rights";
import { useSession } from "~/auth/session";
import { viewingAs } from "~/auth/view-as";
import { t } from "~/i18n";

const myProjectKeysQuery = (project: string, archived = false) =>
  queryOptions({
    ...myKeysQuery(true),
    staleTime: fresh.moving,
    select: (keys: KeyView[]) => keys.filter((k) => k.project_id === project && (archived || k.state !== "archived")),
  });

export function keyReads(org: string, project: string, rights: ReadonlySet<string>, user: string) {
  const everyones = rights.has("keys.all.view");
  // `me/keys` would answer with the keys of the administrator who views as somebody else.
  const mine = !everyones && !viewingAs();
  return {
    everyones,
    list: (filter: KeyFilter = {}) =>
      mine ? myProjectKeysQuery(project, filter.include_archived) : allKeysQuery(org, project, everyones ? filter : { ...filter, user }),
    one: (key: string) =>
      queryOptions({
        // Kept apart, so a key read with the right to see everyone's never shows where only a person's own may.
        queryKey: ["orgs", org, "projects", project, "keys", "one", key, ...(everyones ? [] : [{ user }])] as QueryKey,
        queryFn: async (): Promise<KeyView> => {
          const found = mine
            ? data(await api.GET("/platform/v1/me/keys/{key}", { params: { path: { key } } }))
            : data(await api.GET("/platform/v1/orgs/{org}/projects/{project}/keys/{key}", { params: { path: { org, project, key } } }));
          // `me/keys` answers for every project, and the project's own route for everyone's keys: to the administrator who views as somebody.
          if (found.project_id !== project || !(everyones || (found.principal.kind === "user" && found.principal.id === user)))
            throw new ApiError({ type: "not_found", status: 404, message: t("keys.notFound", "This key doesn't exist or was removed.") });
          return found;
        },
      }),
  };
}

export function useKeyReads(org: string, project: string) {
  const rights = useProjectRights(org, project);
  const user = useSession().user.id;
  return useMemo(() => keyReads(org, project, rights, user), [org, project, rights, user]);
}
