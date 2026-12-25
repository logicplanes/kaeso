import { lazy, useEffect } from "react";
import { markToasterMounted } from "./toast";
import { Late } from "~/shell/late";

const LazyToaster = lazy(() =>
  import("@logicplanes/kaeso-ui/toast").then(({ Toaster }) => ({
    default: function MountedToaster() {
      useEffect(markToasterMounted, []);
      return <Toaster />;
    },
  })),
);

export function AppToaster() {
  return (
    <Late quiet>
      <LazyToaster />
    </Late>
  );
}
