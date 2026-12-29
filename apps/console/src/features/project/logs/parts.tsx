import { Skeleton } from "@logicplanes/kaeso-ui";
import { lazyReady } from "~/shell/lazy-ready";
import { onPress } from "~/shell/on-press";

// What the list of requests opens. Each comes after the list, once the page is still or a pointer comes near.

export const LogInspector = onPress(
  () => import("./log-inspector"),
  (m) => m.LogInspector,
);
export const LogBody = onPress(
  () => import("./log-body"),
  (m) => m.LogBody,
  () => <Skeleton announce shape="fields" lines={6} />,
);

export const ToolCallsPage = lazyReady(() => import("./tool-calls").then((m) => m.ToolCallsPage));

// What stands above the list for some filters. The route waits for it, so the rows don't come first and then move down.
export const CommonErrors = lazyReady(() => import("./common-errors").then((m) => m.CommonErrors));
export const SessionSummary = lazyReady(() => import("./session-summary").then((m) => m.SessionSummary));
