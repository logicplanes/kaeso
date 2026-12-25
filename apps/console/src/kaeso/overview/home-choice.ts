import { useEffect } from "react";
import { useNavigate } from "@tanstack/react-router";
import { useSession } from "~/auth/session";
import { readStoredJson, writeStored } from "~/storage";
import { homeSearch, type HomeSearch } from "./home-search";

const KEY = "kaeso:overview";

function everyone(): Record<string, unknown> {
  const stored = readStoredJson(KEY);
  return typeof stored === "object" && stored !== null ? { ...stored } : {};
}

function rememberedBy(user: string): HomeSearch {
  const own = everyone()[user];
  return typeof own === "object" && own !== null ? homeSearch(own as Record<string, unknown>) : {};
}

/**
 * The period and figure of both overviews: what the address says, else what this person chose last on this device. A choice
 * goes into the address, so going back, reloading and a link sent to someone keep it.
 */
export function useHomeChoice(search: HomeSearch) {
  const navigate = useNavigate();
  const user = useSession().user.id;
  const known = rememberedBy(user);
  const { period = known.period, metric = known.metric } = search;
  const put = (next: Required<HomeSearch>) => void navigate({ to: ".", search: next, replace: true });
  const chosen = { period: period ?? "14d", metric: metric ?? "requests" } as const satisfies Required<HomeSearch>;
  const unsaid = (!search.period && !!known.period) || (!search.metric && !!known.metric);
  useEffect(() => {
    if (unsaid) void navigate({ to: ".", search: { period: chosen.period, metric: chosen.metric }, replace: true });
  }, [unsaid, chosen.period, chosen.metric, navigate]);
  const choose = (patch: HomeSearch) => {
    const next = { ...chosen, ...patch };
    writeStored(KEY, JSON.stringify({ ...everyone(), [user]: next }));
    put(next);
  };
  return { ...chosen, choose };
}
