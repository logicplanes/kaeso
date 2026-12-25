import type { ReactNode } from "react";
import { AppFrame, PageHeader, Text } from "@logicplanes/kaeso-ui";
import { useMembership } from "~/auth/session";
import { usePageTitle } from "./title";
import { deletionCaption } from "./org-switcher";

/** What a small window's bar says of an organization on its way out, in place of where the page is: there the sidebar can't. */
export function useLeaving(org: string): string | undefined {
  const membership = useMembership(org);
  return membership?.org_state === "scheduled_for_deletion" ? `${membership.org_name} · ${deletionCaption(membership.org_deletion_due_at)}` : undefined;
}

export function OrgHeader({ org, page, tabs, actions }: { org: string; page: string; tabs?: ReactNode; actions?: ReactNode }) {
  const membership = useMembership(org);
  usePageTitle(page, membership?.org_name);
  const leaving = useLeaving(org);
  return (
    <PageHeader
      start={<AppFrame.MenuButton />}
      title={page}
      place={leaving ? <Text tone="danger">{leaving}</Text> : membership?.org_name}
      {...(tabs ? { tabs } : {})}
      {...(actions ? { actions } : {})}
    />
  );
}
