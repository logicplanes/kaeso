import type { ProjectToolView } from "~/api/generated/types";
import { t } from "~/i18n";

export type ToolState = "on" | "off" | "changed";

export const STATES: ToolState[] = ["on", "off", "changed"];

export function stateOf(tool: ProjectToolView): ToolState {
  if (tool.state === "changed") return "changed";
  return tool.enabled ? "on" : "off";
}

export function stateWord(state: ToolState): { tone: "warning" | "neutral"; label: string } {
  if (state === "changed") return { tone: "warning", label: t("project.tools.waitsForReview", "Waits for review") };
  if (state === "on") return { tone: "neutral", label: t("project.tools.state.on", "On") };
  return { tone: "neutral", label: t("project.tools.state.off", "Off") };
}

/** Why a tool that waits for review can't be switched, and what its switch goes back to. */
export const heldReason = (tool: ProjectToolView): string =>
  tool.enabled
    ? t("project.tools.heldOn", "Waits for review; it goes back on once the change is approved")
    : t("project.tools.heldOff", "Waits for review; it stays off until you turn it on after that");
