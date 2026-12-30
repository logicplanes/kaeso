import type { ReactNode } from "react";
import { Skeleton } from "@logicplanes/kaeso-ui";
import { useRoom } from "./drawing";
import { useWordWidth } from "./word-width";

export interface TilesHeadProps {
  /** Left out while it loads. */
  figure?: string | undefined;
  says?: ReactNode | undefined;
  /** Wordings of one line, the longest first: the first that has room is said, and the last wraps where none has. */
  detail?: readonly string[] | undefined;
  controls?: ReactNode | undefined;
}

/** What stands over a board of `Tiles`: the sum in the largest figures, beside it a sentence on it, and what chooses the board. */
export function TilesHead({ figure, says, detail = [], controls }: TilesHeadProps) {
  const [words, { width }] = useRoom<HTMLDivElement>();
  const wide = useWordWidth();
  const said = detail.find((line) => wide(line) <= width) ?? detail.at(-1);
  return (
    <div className="@container min-w-0">
      <div className="flex flex-col gap-x-24 gap-y-16 abreast:flex-row abreast:items-end abreast:justify-between">
        <div className="flex min-w-0 flex-1 flex-wrap items-end gap-x-20 gap-y-6">
          <p className="shrink-0 text-figure font-medium text-fg tabular">{figure ?? <Skeleton shape="word" className="h-32 w-160" announce />}</p>
          <div ref={words} className="min-w-0 flex-1 basis-240 pb-2 text-body text-pretty" aria-live="polite">
            <p className="font-medium text-fg">{figure === undefined ? <Skeleton shape="word" className="w-200 max-w-full" /> : says}</p>
            {said && <p className="text-fg-secondary abreast:truncate">{said}</p>}
          </div>
        </div>
        {controls && <div className="flex shrink-0 flex-wrap items-center gap-8">{controls}</div>}
      </div>
    </div>
  );
}
