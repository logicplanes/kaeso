import type { ReactNode } from "react";
import { useQuery } from "@tanstack/react-query";
import { AppFrame, PageHeader, Text } from "@logicplanes/kaeso-ui";
import { projectQuery } from "~/api/queries/projects";
import { t } from "~/i18n";
import { useLeaving } from "./org-header";
import { usePageTitle } from "./title";

export function ProjectHeader({
  org,
  project,
  page,
  start,
  tabs,
  actions,
}: {
  org: string;
  project: string;
  page: string;
  path?: string;
  start?: ReactNode;
  tabs?: ReactNode;
  actions?: ReactNode;
}) {
  const leaving = useLeaving(org);
  const current = useQuery(projectQuery(org, project));
  usePageTitle(page, current.data?.name ?? t("common.project", "Project"));
  return (
    <PageHeader
      start={start ?? <AppFrame.MenuButton />}
      title={page}
      // Its line stands from the start, so the title doesn't move when the name arrives.
      place={leaving ? <Text tone="danger">{leaving}</Text> : (current.data?.name ?? "\u00a0")}
      {...(tabs ? { tabs } : {})}
      {...(actions ? { actions } : {})}
    />
  );
}
