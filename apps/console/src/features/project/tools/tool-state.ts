import type { ProjectToolView } from "~/api/generated/types";
import { t } from "~/i18n";

export type ToolState = "on" | "off" | "changed";

export const STATES: ToolState[] = ["on", "off", "changed"];

export function stateOf(tool: ProjectToolView): ToolState {
  if (tool.state === "changed") return "changed";
  return tool.enabled ? "on" : "off";
}

export function stateWord(state: ToolState): { tone: "warning" | "neutral"; label: string } {
  if (state === "changed") return { tone: "warning", label: t("project.tools.state.changed", "Changed") };
  if (state === "on") return { tone: "neutral", label: t("project.tools.state.on", "On") };
  return { tone: "neutral", label: t("project.tools.state.off", "Off") };
}
