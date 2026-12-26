import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { DialogScope } from "@logicplanes/kaeso-ui";
import { securityQuery } from "~/api/queries/orgs";
import { useMembership, useOrgRights } from "~/auth/session";
import { projectQuery } from "~/api/queries/projects";
import { t } from "~/i18n";
import { ShareTrigger } from "./share";
import { Late } from "~/shell/late";
import { lazyReady } from "~/shell/lazy-ready";

const ShareDialog = lazyReady(() => import("./share-dialog").then((m) => m.default));

export type ShareKind = "analytics" | "member" | "budget" | "project_card";

export interface ShareTarget {
  kind: ShareKind;
  /** The project shared; the whole organization without one. */
  project?: string | undefined;
  /** The member whose stats are shared. */
  member?: string | undefined;
  /** The member the default title names; a project's or the organization's name otherwise. */
  scope?: string | undefined;
  from: string;
  to: string;
  /** Whether the person sees the costs here, so the link may show them. */
  costs: boolean;
}

export const EXPIRIES = [1, 7, 30, 90] as const;
export const NEVER = "never" as const;

export function expiryLabel(d: number | typeof NEVER): string {
  return d === NEVER ? t("kaeso.share.never", "Never") : t("kaeso.share.afterDays", "After {count, plural, one {# day} other {# days}}", { count: d });
}

/** Opens the dialog that shares what the page shows as a read-only link; `compact` leaves only its icon on a phone, for a crowded header, and `quiet` everywhere, without a ring. */
export function ShareButton({
  org,
  target,
  compact = false,
  quiet,
}: {
  org: string;
  target: ShareTarget;
  compact?: boolean | undefined;
  quiet?: boolean | undefined;
}) {
  const [open, setOpen] = useState(false);
  const rights = useOrgRights(org);
  const policy = useQuery({ ...securityQuery(org), enabled: rights.has("usage.share") }).data?.shared_links;
  const project = useQuery({ ...projectQuery(org, target.project ?? ""), enabled: target.scope === undefined && !!target.project }).data;
  const orgName = useMembership(org)?.org_name;
  const scope = target.scope ?? (target.project ? project?.name : orgName) ?? "";
  const reason = policy?.allow === "off" ? t("kaeso.share.off", "This organization doesn't allow shared links; ask one of its admins") : undefined;
  if (!rights.has("usage.share")) return null;
  return (
    <>
      <ShareTrigger compact={compact} quiet={quiet} disabled={!!reason || !policy} disabledReason={reason} onClick={() => setOpen(true)} />
      <DialogScope open={open}>
        {open && policy && (
          <Late onFail={() => setOpen(false)}>
            <ShareDialog
              org={org}
              target={{ ...target, scope }}
              anyone={policy.allow === "anyone"}
              maxDays={policy.max_days ?? null}
              onClose={() => setOpen(false)}
            />
          </Late>
        )}
      </DialogScope>
    </>
  );
}
