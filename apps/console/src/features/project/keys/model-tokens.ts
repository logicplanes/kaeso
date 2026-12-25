import { lazyModule } from "@logicplanes/kaeso-ui/utils";
import { onTab } from "~/shell/on-press";

// The keys page's other half, reached from its menu. Kept out of the route's file, which every page loads.
export const ModelTokensPage = onTab(
  lazyModule(() => import("./model-tokens-page"), { base: () => import.meta.url }),
  (m) => m.ModelTokensPage,
);
