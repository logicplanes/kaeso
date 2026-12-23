import { useState, type ReactNode } from "react";
import { AlertDialog } from "@logicplanes/kaeso-ui";
import { t } from "~/i18n";

export interface ShownOnce {
  onCopied: () => void;
  done: () => void;
  confirm: ReactNode;
}

/** Closing a secret that is shown once asks first until it was copied. Every way out of its dialog goes through `done`. */
export function useShownOnce(onDone: () => void, question: { title: string; description: string }): ShownOnce {
  const [copied, setCopied] = useState(false);
  const [asking, setAsking] = useState(false);
  return {
    onCopied: () => setCopied(true),
    done: () => (copied ? onDone() : setAsking(true)),
    confirm: (
      <AlertDialog
        open={asking}
        onOpenChange={setAsking}
        tone="warning"
        title={question.title}
        description={question.description}
        confirmLabel={t("kaeso.shownOnce.closeWithoutCopying", "Close without copying")}
        cancelLabel={t("kaeso.shownOnce.goBack", "Go back")}
        onConfirm={onDone}
      />
    ),
  };
}
