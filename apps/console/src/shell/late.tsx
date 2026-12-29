import { Suspense, createContext, useContext, useMemo, useState, type ReactNode } from "react";
import { CatchBoundary } from "@tanstack/react-router";

// The notice and its texts come with the shell's listeners, so a first load doesn't carry what hardly anyone sees. Until
// they are there, a missing part is remembered.
let missed = false;
let notice = () => {
  missed = true;
};
let takeBack = () => {
  missed = false;
};

export const sayPartIsMissing = () => notice();

/** What was said about a missing part no longer holds: one came after all. */
export const sayPartIsThere = () => takeBack();

export function onPartMissing(say: () => void, unsay: () => void) {
  notice = say;
  takeBack = unsay;
  if (missed) say();
  missed = false;
}

interface LostPart {
  /** React's lazy() keeps a failure for good, so a part that failed once would stay away until the page is loaded anew. */
  renew: () => void;
  /** Whether people were told that it is missing, so that only this part takes it back. */
  said: boolean;
}

// Each failure of a part's file, and the part it belongs to.
const lost = new WeakMap<object, LostPart>();

export const partLost = (error: Error, part: LostPart) => void lost.set(error, part);

/** Whether a part's file couldn't be loaded, and not that something in it broke. */
export const isLostPart = (error: unknown): boolean => lost.has(error as object);

/** The part that failed with `error` is fetched again when it is drawn next. */
export const askAnew = (error: unknown): void => lost.get(error as object)?.renew();

interface ContainedProps {
  children: ReactNode;
  /** What stands in the part's place once it has failed; `again` draws the part anew, whose code is then asked for again. */
  failed?: ReactNode | ((again: () => void) => ReactNode);
  /** Says nothing: for a part nobody misses, or the notices themselves. */
  quiet?: boolean;
  onFail?: () => void;
  /** For a part that is the whole page: only code that couldn't be loaded stays here, and a fault of its own is the page's. */
  onlyMissing?: boolean | undefined;
  /** Whether the part is asked for, or how often: each time it is, one that is missing is tried again, and says so again. */
  asked?: boolean | number;
}

const InPlace = createContext<Pick<ContainedProps, "failed" | "onlyMissing">>({});

// One component for every part: written where it is used, it would be a new one with each redraw of the page, and what stands
// here would lose the focus and start over.
function Failed({ error, reset }: { error: unknown; reset: () => void }) {
  const { failed, onlyMissing } = useContext(InPlace);
  if (onlyMissing && !lost.has(error as object)) throw error;
  return typeof failed === "function" ? failed(reset) : failed;
}

/**
 * Keeps a part's failure in its own place. Without it, code that can't be loaded, as in a tab that was open during an update,
 * takes the page or the whole console with it.
 */
export function Contained({ children, failed, onlyMissing, quiet, onFail, asked }: ContainedProps) {
  const inPlace = useMemo(() => ({ failed, onlyMissing }), [failed, onlyMissing]);
  const [ask, setAsk] = useState({ asked, times: 0 });
  // Closing it, as a failure does too, asks for nothing.
  if (ask.asked !== asked) setAsk({ asked, times: ask.times + (asked ? 1 : 0) });
  return (
    <InPlace value={inPlace}>
      <CatchBoundary
        getResetKey={() => ask.times}
        errorComponent={Failed}
        onCatch={(error) => {
          askAnew(error);
          if (!quiet) {
            const part = lost.get(error as object);
            if (part) part.said = true;
            notice();
          }
          onFail?.();
        }}
      >
        {children}
      </CatchBoundary>
    </InPlace>
  );
}

/** A `Suspense` for a part whose code comes after its page's, which also keeps its failure to itself; `stays` keeps the fallback then. */
export function Late({ children, fallback, stays, failed = stays && fallback, ...contained }: ContainedProps & { fallback?: ReactNode; stays?: boolean }) {
  return (
    <Contained failed={failed} {...contained}>
      <Suspense fallback={fallback}>{children}</Suspense>
    </Contained>
  );
}
