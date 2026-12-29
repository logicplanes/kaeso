import type { ReactNode } from "react";
import { AppFrame } from "@logicplanes/kaeso-ui";

/** A page that is one board: it fills the window, as far from its foot as from its sides, and what is in it takes the room with `flex-1`. */
export function BoardFrame({ children }: { children: ReactNode }) {
  return (
    <AppFrame.Body>
      <div className="flex min-h-full flex-col gap-20 px-gutter pt-4 pb-24 card:pt-24 foot:pb-16">{children}</div>
    </AppFrame.Body>
  );
}
