import { useEffect, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import type { KeyView, LimitView } from "~/api/generated/types";
import { orgCredentialsQuery } from "~/api/queries/credentials";
import { updatesQuery } from "~/api/queries/instance";
import { limitsQuery } from "~/api/queries/limits";
import { myKeysQuery } from "~/api/queries/me";
import { fresh } from "~/api/fresh";
import { useProjectRights } from "~/auth/rights";
import { useOrgRights, useSession } from "~/auth/session";
import { useViewAs } from "~/auth/view-as";
import { waitsForAdmin } from "~/features/instance/update-status";
import { t } from "~/i18n";
import type { MarkedPages } from "./app-sidebar";
import { useDesktopInstall } from "./desktop";
import { mayOpenKeys } from "./pages";

// Nobody asked for these, so one that fails says nothing. Asked once a page has loaded, never in a round of its own, and no more often than the pages themselves would ask.
const CALM = { staleTime: fresh.settled, refetchOnWindowFocus: false, refetchOnReconnect: false, meta: { quiet: true } } as const;
const AFTER_THE_PAGE = 1_000;
const SOON = 7 * 86_400_000;

/**
 * How far the budget nearest its end is used, from 0 to 1 and over. Rates start anew every minute and never count; nor does a
 * single key's budget that never starts anew, since a revoked key keeps it and would be marked for good.
 */
const mostUsed = (limits: LimitView[] | undefined): number =>
  Math.max(
    0,
    ...(limits ?? [])
      .filter((l) => l.kind.endsWith("_budget") && !(l.period === "total" && l.level === "key") && Number(l.amount) > 0)
      .map((l) => Number(l.used ?? 0) / Number(l.amount)),
  );

const expiresSoon = (keys: KeyView[] | undefined, project: string, now = Date.now()): boolean =>
  !!keys?.some((k) => k.project_id === project && k.state === "active" && !!k.expires_at && Date.parse(k.expires_at) - now < SOON);

/** Which pages need the person, and why. */
export function Marks({ org, project, onMarks }: { org: string; project: string | undefined; onMarks: (marks: MarkedPages) => void }) {
  const session = useSession();
  const app = useDesktopInstall();
  const orgRights = useOrgRights(org);
  const rights = useProjectRights(org, project ?? "");
  // `me/keys` would answer with the keys of the administrator who views as somebody else.
  const marksKeys = !useViewAs() && mayOpenKeys(rights);
  const [late, setLate] = useState(false);
  useEffect(() => {
    const timer = setTimeout(() => setLate(true), AFTER_THE_PAGE);
    return () => clearTimeout(timer);
  }, []);
  const limits = useQuery({ ...limitsQuery(org, project ?? ""), ...CALM, enabled: late && !!project && rights.has("limits.view") }).data;
  const keys = useQuery({ ...myKeysQuery(false), ...CALM, enabled: late && !!project && marksKeys }).data;
  const providers = useQuery({ ...orgCredentialsQuery(org), ...CALM, enabled: late && !project && orgRights.has("provider_credentials.view") }).data;
  const updates = useQuery({ ...updatesQuery, ...CALM, enabled: late && session.can_administer_instance }).data;
  const used = project && rights.has("limits.view") ? mostUsed(limits) : 0;
  const failing = providers?.find((c) => c.auth_error)?.auth_error ?? (providers?.some((c) => c.refused_at) ? "refused" : undefined);
  const found: MarkedPages = {
    ...(used >= 1
      ? { limits: t("shell.mark.usedUp", "a budget is used up") }
      : used >= 0.9
        ? { limits: t("shell.mark.nearlyUsed", "a budget is over 90% used") }
        : {}),
    ...(project && marksKeys && expiresSoon(keys, project) ? { keys: t("shell.mark.keyExpires", "one of your keys expires within 7 days") } : {}),
    ...(orgRights.has("provider_credentials.view") && failing
      ? {
          providers:
            failing === "signed_out"
              ? t("shell.mark.providerSignedOut", "a provider account is signed out")
              : failing === "refused"
                ? t("shell.mark.providerRefused", "a provider key is refused")
                : t("shell.mark.providerNoAccess", "a provider account has no API access"),
        }
      : {}),
    ...(updates && waitsForAdmin(updates, app) ? { updates: t("shell.mark.update", "a new version is ready") } : {}),
  };
  const said = JSON.stringify(found);
  useEffect(() => onMarks(JSON.parse(said) as MarkedPages), [said, onMarks]);
  return null;
}
