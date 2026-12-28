import { useCallback, useSyncExternalStore } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { api, data } from "~/api/client";
import type { ProjectToolView } from "~/api/generated/types";
import { projectToolViews } from "~/api/queries/invalidation";
import { projectToolsQuery } from "~/api/queries/tools";
import { useApiMutation } from "~/auth/mutation";
import { t } from "~/i18n";
import { toast } from "~/shell/toast";

interface Change {
  tools: ProjectToolView[];
  enabled: boolean;
  /** The server's name, when they are switched as its tools. */
  server?: string;
  undo?: boolean;
}

const serversOf = ({ tools }: Pick<Change, "tools">): string[] => [...new Set(tools.map((x) => x.server))];

/** The servers whose tools are being switched, wherever on the page that began. React Query's own hook for it would load with every page. */
function useBusyServers(mutationKey: readonly string[]): readonly string[] {
  const cache = useQueryClient().getMutationCache();
  const key = mutationKey.join(":");
  // One text, so that nothing is drawn anew while it stays the same.
  const busy = useSyncExternalStore(
    useCallback((changed) => cache.subscribe(changed), [cache]),
    () =>
      cache
        .findAll({ mutationKey: key.split(":"), status: "pending" })
        .flatMap((m) => serversOf(m.state.variables as Change))
        .join(" "),
  );
  return busy.split(" ");
}

/** Turns tools of a project on or off: one with its switch, or all of a server's at once, which can be taken back to what it was. */
export function useToolSwitches(org: string, project: string) {
  const key = ["tool-switches", org, project];
  const change = useApiMutation({
    mutationKey: key,
    // One after the other: each answer is the whole list, and an older one arriving last would undo what the newer says.
    scope: { id: key.join(":") },
    mutationFn: async ({ tools, enabled }: Change) =>
      data(
        await api.PATCH("/platform/v1/orgs/{org}/projects/{project}/tools", {
          params: { path: { org, project } },
          body: { tools: tools.map((x) => ({ id: x.id, enabled })) },
        }),
      ).data,
    // The next press goes by what the server has now, not by the list as it was before.
    answers: projectToolsQuery(org, project),
    invalidates: [projectToolViews(org)],
    onSuccess: (_list, { tools, enabled, server, undo }) => {
      if (!server) {
        const tool = tools.map((x) => x.exposed_name).join(", ");
        toast(enabled ? t("project.tools.turnedOn", "{tool} is on", { tool }) : t("project.tools.turnedOff", "{tool} is off", { tool }));
        return;
      }
      const said = enabled
        ? t("project.tools.turnedAllOn", "{count, plural, one {# tool} other {# tools}} of {server} on", { count: tools.length, server })
        : t("project.tools.turnedAllOff", "{count, plural, one {# tool} other {# tools}} of {server} off", { count: tools.length, server });
      // Only tools that stood the other way were switched, so turning just these back is exactly what was there.
      toast(said, {
        id: `tools:${serversOf({ tools }).join(" ")}`,
        ...(undo ? {} : { action: { label: t("project.tools.undo", "Undo"), onClick: () => change.mutate({ tools, enabled: !enabled, server, undo: true }) } }),
      });
    },
  });
  const busy = useBusyServers(key);
  return { ...change, busyServers: busy };
}
