import { useMemo } from "react";
import { queryOptions } from "@tanstack/react-query";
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
        queryKey: ["orgs", org, "projects", project, "keys", "one", key],
        queryFn: async (): Promise<KeyView> => {
          if (!mine) return data(await api.GET("/platform/v1/orgs/{org}/projects/{project}/keys/{key}", { params: { path: { org, project, key } } }));
          const own = data(await api.GET("/platform/v1/me/keys/{key}", { params: { path: { key } } }));
          // `me/keys` answers for every project, where the project's own route knows only its keys.
          if (own.project_id !== project)
            throw new ApiError({ type: "not_found", status: 404, message: t("keys.notFound", "This key doesn't exist or was removed.") });
          return own;
        },
      }),
  };
}

export function useKeyReads(org: string, project: string) {
  const rights = useProjectRights(org, project);
  const user = useSession().user.id;
  return useMemo(() => keyReads(org, project, rights, user), [org, project, rights, user]);
}
