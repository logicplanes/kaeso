import { useRef, useState, type ReactNode } from "react";
import { useBlocker } from "@tanstack/react-router";
import { AlertDialog } from "@logicplanes/kaeso-ui";
import { t } from "~/i18n";

export interface ShownOnce {
  onCopied: () => void;
  done: () => void;
  confirm: ReactNode;
}

/**
 * Asks before a secret that is shown once leaves the screen without having been copied: its dialog closes through `done`,
 * and while the secret is `shown`, going to another page asks too.
 */
export function useShownOnce(shown: boolean, onDone: () => void, question: { title: string; description: string }): ShownOnce {
  const [copied, setCopied] = useState(false);
  const [asking, setAsking] = useState(false);
  const closing = useRef(false);
  const held = shown && !copied;
  const blocker = useBlocker({ shouldBlockFn: () => held && !closing.current, enableBeforeUnload: () => held, withResolver: true });
  const close = () => {
    closing.current = true;
    onDone();
  };
  return {
    onCopied: () => setCopied(true),
    done: () => (copied ? close() : setAsking(true)),
    confirm: (
      <AlertDialog
        open={asking || blocker.status === "blocked"}
        onOpenChange={(open) => {
          setAsking(open);
          if (!open) blocker.reset?.();
        }}
        tone="warning"
        title={question.title}
        description={question.description}
        confirmLabel={t("kaeso.shownOnce.closeWithoutCopying", "Close without copying")}
        cancelLabel={t("kaeso.shownOnce.goBack", "Go back")}
        onConfirm={() => (blocker.status === "blocked" ? blocker.proceed() : close())}
      />
    ),
  };
}
