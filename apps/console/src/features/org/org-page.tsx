import { Suspense, type ReactNode } from "react";
import { Empty, icons } from "@logicplanes/kaeso-ui";
import { useLeaveGoneOrg } from "~/auth/rights";
import { useNeedsRight } from "~/auth/needs-right";
import { useMembership, useOrgRights } from "~/auth/session";
import { t } from "~/i18n";
import { SettingsPage } from "~/shell/settings-page";
import { Contained } from "~/shell/late";
import { lazyReady } from "~/shell/lazy-ready";

const ScheduledForDeletion = lazyReady(() => import("~/auth/org-access").then((m) => m.ScheduledForDeletion));

export function OrgPage({
  org,
  title,
  hidden,
  right,
  actions,
  children,
}: {
  org: string;
  title: string;
  hidden: string;
  right: string;
  actions?: ReactNode;
  children: ReactNode;
}) {
  const membership = useMembership(org);
  const rights = useOrgRights(org);
  const needs = useNeedsRight(org);
  const gone = useLeaveGoneOrg(org);
  const context = membership?.org_name ?? t("common.organization", "Organization");
  if (gone) return null;
  if (!rights.has(right)) {
    return (
      <SettingsPage title={title} context={context}>
        <Empty icon={icons.security} title={hidden} description={needs(right)} />
      </SettingsPage>
    );
  }
  return (
    <SettingsPage title={title} context={context} {...(actions ? { actions } : {})}>
      <Suspense fallback={null}>
        {membership?.org_state === "scheduled_for_deletion" && (
          <div className="mb-40">
            <Contained>
              <ScheduledForDeletion org={org} layout="inline" />
            </Contained>
          </div>
        )}
        {children}
      </Suspense>
    </SettingsPage>
  );
}
