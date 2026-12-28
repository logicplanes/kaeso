import type { ReactNode } from "react";
import { CellInset, Empty } from "@logicplanes/kaeso-ui";

/** What an empty cell lacks, in words: faint rows would read as still loading. The step that fills it stands on the cell's heading line. */
export function CellEmpty({ children }: { children: ReactNode }) {
  return (
    <CellInset>
      <Empty size="compact" title={children} />
    </CellInset>
  );
}
