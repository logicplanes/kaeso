import { useRef, useState, type ReactNode } from "react";
import { useBlocker } from "@tanstack/react-router";
import { AlertDialog } from "@logicplanes/kaeso-ui";
import { t } from "~/i18n";

const search = (location: { search: unknown }, param: string) => (location.search as Record<string, unknown>)[param];

/**
 * Asks before changes made in a sheet, or on a page, are lost: closing it, another row, another page, Back and a reload.
 * `param` is the search parameter that names what the sheet shows, so the page's other parameters change without a question.
 */
export function useUnsaved(changed: boolean, param?: string): { confirm: ReactNode; leave: <T>(go: () => T) => T } {
  const leaving = useRef(false);
  const blocker = useBlocker({
    shouldBlockFn: ({ current, next }) =>
      changed && !leaving.current && (current.pathname !== next.pathname || (!!param && search(current, param) !== search(next, param))),
    enableBeforeUnload: () => changed,
    withResolver: true,
  });
  return {
    leave: (go) => {
      leaving.current = true;
      return go();
    },
    confirm: (
      <AlertDialog
        open={blocker.status === "blocked"}
        onOpenChange={(open) => !open && blocker.reset?.()}
        tone="warning"
        title={t("kaeso.unsaved.title", "Close without saving?")}
        description={t("kaeso.unsaved.hint", "What you entered here is lost.")}
        confirmLabel={t("kaeso.unsaved.close", "Close without saving")}
        cancelLabel={t("kaeso.unsaved.goBack", "Go back")}
        onConfirm={() => blocker.proceed?.()}
      />
    ),
  };
}

/** Whether a dialog's fields differ from what it opened with; the dialog mounts anew on every open. */
export function useEdited(fields: unknown): boolean {
  const now = JSON.stringify(fields);
  const [first] = useState(now);
  return now !== first;
}
