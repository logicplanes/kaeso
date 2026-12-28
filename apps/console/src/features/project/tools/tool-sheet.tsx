import type { ComponentProps, ComponentType } from "react";
import { useQuery } from "@tanstack/react-query";
import { Empty, Sheet, Skeleton, icons } from "@logicplanes/kaeso-ui";
import { projectToolsQuery } from "~/api/queries/tools";
import { t } from "~/i18n";
import { CopyToolName, ToolName, ToolServer } from "~/kaeso/tool-facts";
import { onPress } from "~/shell/on-press";
import type { ToolBody as Body } from "./tool-body";

export const ToolBody = onPress(
  () => import("./later-parts"),
  // `onClose` is for this wrapper alone: it closes the sheet when the code can't be fetched.
  (m): ComponentType<ComponentProps<typeof Body> & { onClose: () => void }> => m.ToolBody,
  () => <Skeleton announce shape="fields" />,
);

export function ToolSheet({ org, project, toolId, onClose }: { org: string; project: string; toolId: string | undefined; onClose: () => void }) {
  const tools = useQuery(projectToolsQuery(org, project));
  const tool = tools.data?.find((x) => x.id === toolId);
  return (
    <Sheet
      open={!!toolId}
      onOpenChange={(o) => !o && onClose()}
      modal={false}
      size="md"
      title={tool ? <ToolName exposed={tool.exposed_name} handle={tool.server_handle} /> : t("project.tools.tool", "Tool")}
      {...(tool
        ? { subtitle: <ToolServer name={tool.server_name} annotations={tool.annotations} />, actions: <CopyToolName exposed={tool.exposed_name} /> }
        : {})}
    >
      {toolId &&
        (tools.isPending ? (
          <Skeleton announce shape="fields" />
        ) : tool ? (
          <ToolBody key={tool.id} org={org} project={project} tool={tool} onClose={onClose} />
        ) : (
          <Gone />
        ))}
    </Sheet>
  );
}

function Gone() {
  return <Empty size="md" icon={icons.tools} title={t("project.tools.gone", "This tool isn't in the project anymore.")} />;
}
