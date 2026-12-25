import { onTab } from "~/shell/on-press";

// The keys page's other half, reached from its menu. Kept out of the route's file, which every page loads.
export const ModelTokensPage = onTab(
  () => import("./model-tokens-page"),
  (m) => m.ModelTokensPage,
);
