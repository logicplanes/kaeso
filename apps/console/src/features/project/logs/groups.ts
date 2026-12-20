import { useCallback, useMemo } from "react";
import { useQuery } from "@tanstack/react-query";
import type { FilterChipChoice } from "@logicplanes/kaeso-ui";
import { groupsQuery } from "~/api/queries/groups";
import { useOrgRights } from "~/auth/session";
import { compareNames } from "~/format/collate";

/**
 * The organization's groups by name, for those who may see its members; others see the ids the log records.
 */
export function useGroupNames(org: string): {
  name: (id: string) => string;
  choices: (rows: readonly { groups: string[] }[], current: string | undefined) => FilterChipChoice[];
} {
  const sees = useOrgRights(org).has("members.view");
  const groups = useQuery({ ...groupsQuery(org), enabled: sees });
  const names = useMemo(() => new Map((groups.data ?? []).map((g) => [g.id, g.name])), [groups.data]);
  const name = useCallback((id: string) => names.get(id) ?? id, [names]);
  const choices = useCallback(
    (rows: readonly { groups: string[] }[], current: string | undefined) => {
      const ids = new Set([...names.keys(), ...rows.flatMap((r) => r.groups)]);
      if (current) ids.add(current);
      return [...ids].map((id) => ({ value: id, label: name(id) })).sort((a, b) => compareNames(a.label, b.label));
    },
    [names, name],
  );
  return { name, choices };
}
