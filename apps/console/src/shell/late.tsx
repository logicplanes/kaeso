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
  /** Whether the part is asked for: each time it is, one that is missing says so again. */
  asked?: boolean;
}

/**
 * Keeps a part's failure in its own place. Without it, code that can't be loaded, as in a tab that was open during an update,
 * takes the page or the whole console with it.
 */
export function Contained({ children, failed, quiet, onFail, asked }: ContainedProps) {
  return (
    <CatchBoundary
      getResetKey={() => String(asked)}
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

/** A `Suspense` for a part whose code comes after its page's, which also keeps its failure to itself; `stays` keeps the fallback then. */
export function Late({ children, fallback, stays, ...contained }: ContainedProps & { fallback?: ReactNode; stays?: boolean }) {
  return (
    <Contained {...(stays ? { failed: fallback } : {})} {...contained}>
      <Suspense fallback={fallback}>{children}</Suspense>
    </Contained>
  );
}
