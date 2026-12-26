import { Suspense, type ReactNode } from "react";
import { useLeaveGoneOrg } from "./rights";
import { Contained } from "~/shell/late";
import { lazyReady } from "~/shell/lazy-ready";
import { useMembership } from "./session";

const NeedsTwoFactor = lazyReady(() => import("./org-access").then((m) => m.NeedsTwoFactor));
const NeedsSso = lazyReady(() => import("./org-access").then((m) => m.NeedsSso));
const NeedsOtherSignIn = lazyReady(() => import("./org-access").then((m) => m.NeedsOtherSignIn));
const ScheduledForDeletion = lazyReady(() => import("./org-access").then((m) => m.ScheduledForDeletion));

export function OrgGuard({ org, children }: { org: string; children: ReactNode }) {
  const membership = useMembership(org);
  const gone = useLeaveGoneOrg(org);
  if (gone) return null;
  if (membership?.access === "needs_2fa")
    return (
      <Suspense fallback={null}>
        <NeedsTwoFactor orgName={membership.org_name} />
      </Suspense>
    );
  if (membership?.access === "needs_sso")
    return (
      <Suspense fallback={null}>
        <NeedsSso org={org} orgName={membership.org_name} />
      </Suspense>
    );
  if (membership?.access === "needs_other_sign_in")
    return (
      <Suspense fallback={null}>
        <NeedsOtherSignIn orgName={membership.org_name} />
      </Suspense>
    );
  return (
    <Suspense fallback={null}>
      {membership?.org_state === "scheduled_for_deletion" && (
        <Contained>
          <ScheduledForDeletion org={org} />
        </Contained>
      )}
      {children}
    </Suspense>
  );
}
