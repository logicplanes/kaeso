import { Suspense, type ReactNode } from "react";
import { CatchBoundary } from "@tanstack/react-router";

let say: (() => void) | undefined;
let unsaid = false;

/** Tells the notice that a part is missing; one that isn't there yet hears of it once it is. */
export function sayPartIsMissing(): void {
  if (say) say();
  else unsaid = true;
}

// The notice and its texts come with the shell's listeners, so a first load doesn't carry what hardly anyone sees.
export function onPartMissing(notice: () => void): () => void {
  say = notice;
  if (unsaid) notice();
  unsaid = false;
  return () => (say = undefined);
}

interface ContainedProps {
  children: ReactNode;
  /** What stands in the part's place once it has failed. */
  failed?: ReactNode;
  /** Says nothing: for a part nobody misses, or the notices themselves. */
  quiet?: boolean;
  onFail?: () => void;
  /** Another value shows the part again, so that asking for one that is missing is answered every time. */
  resetKey?: string;
}

/**
 * Keeps a part's failure in its own place. Without it, code that can't be loaded, as in a tab that was open during an update,
 * takes the page or the whole console with it.
 */
export function Contained({ children, failed = null, quiet = false, onFail, resetKey = "" }: ContainedProps) {
  return (
    <CatchBoundary
      getResetKey={() => resetKey}
      errorComponent={() => failed}
      onCatch={() => {
        if (!quiet) sayPartIsMissing();
        onFail?.();
      }}
    >
      {children}
    </CatchBoundary>
  );
}

/** A `Suspense` for a part whose code comes after its page's, which also keeps its failure to itself. */
export function Late({ children, fallback = null, ...contained }: ContainedProps & { fallback?: ReactNode }) {
  return (
    <Contained {...contained}>
      <Suspense fallback={fallback}>{children}</Suspense>
    </Contained>
  );
}
