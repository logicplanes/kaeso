import { Suspense, type ReactNode } from "react";
import { CatchBoundary } from "@tanstack/react-router";
import { t } from "~/i18n";
import { toast } from "./toast";

export function sayPartIsMissing(): void {
  toast.warning(t("shell.late.title", "Part of the console couldn't load"), {
    id: "late-part",
    description: t("shell.late.description", "Kaeso may have been updated since you opened it."),
    timeout: 0,
    action: { label: t("shell.late.reload", "Reload"), onClick: () => window.location.reload() },
  });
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
