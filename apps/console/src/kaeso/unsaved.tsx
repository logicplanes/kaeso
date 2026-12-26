import { useRef, useState, type ReactNode } from "react";
import { useBlocker, useRouter, type ShouldBlockFn } from "@tanstack/react-router";
import { AlertDialog, type UnsavedQuestion } from "@logicplanes/kaeso-ui";
import { t } from "~/i18n";
import { useEntered } from "./entered";

const question = (): UnsavedQuestion => ({
  title: t("kaeso.unsaved.title", "Close without saving?"),
  description: t("kaeso.unsaved.hint", "What you entered here is lost."),
  confirmLabel: t("kaeso.unsaved.close", "Close without saving"),
  cancelLabel: t("kaeso.unsaved.goBack", "Go back"),
});

type Place = { pathname: string; search: unknown };

// The search parameters that name what a sheet shows, for a form several sheets have.
export const SHEET_PARAMS = ["member", "account", "key", "tokenEntry"] as const;

const shows = (place: Place, param: string) => (place.search as Record<string, unknown>)[param];

/**
 * Holds back whoever leaves while `holds` says so, until they answer: `asked` shows the question, `stay` and `leave` take the
 * answer. Back is refused at once and goes again after Leave: the browser has already moved when anyone is asked, so a
 * second Back while the question is open would otherwise skip a page.
 */
export function useLeaveQuestion(holds: (at: Parameters<ShouldBlockFn>[0]) => boolean, enableBeforeUnload: () => boolean) {
  const { history } = useRouter();
  const [back, setBack] = useState(false);
  const blocker = useBlocker({ shouldBlockFn: (at) => at.action !== "BACK" && holds(at), enableBeforeUnload, withResolver: true });
  useBlocker({
    shouldBlockFn: (at) => {
      const held = at.action === "BACK" && holds(at);
      if (held) setBack(true);
      return held;
    },
    enableBeforeUnload: false,
  });
  return {
    asked: back || blocker.status === "blocked",
    stay: () => {
      setBack(false);
      blocker.reset?.();
    },
    leave: () => {
      setBack(false);
      if (back) history.back({ ignoreBlocker: true });
      else blocker.proceed?.();
    },
  };
}

let answered = false;

/** Goes on without the question: what was changed is gone anyway, or the person has just answered. */
export function leaveUnsaved<T>(go: () => T): T {
  answered = true;
  setTimeout(() => (answered = false), 0);
  return go();
}

interface Asked {
  changed: boolean;
  params: readonly string[];
  then: (() => void) | null;
  onAnswered: () => void;
}

// The blocker lives beside the question it asks, so a page that doesn't show the question, such as a sheet whose data
// failed to load, never holds anyone back. An ended session leads to the sign-in page whatever was changed.
function AskUnsaved({ changed, params, then, onAnswered }: Asked) {
  const leaving = useLeaveQuestion(
    ({ current, next }) =>
      changed &&
      !answered &&
      next.pathname !== "/sign-in" &&
      (current.pathname !== next.pathname || params.some((param) => shows(current, param) !== shows(next, param))),
    () => changed,
  );
  return (
    <AlertDialog
      open={!!then || leaving.asked}
      onOpenChange={() => {
        onAnswered();
        leaving.stay();
      }}
      tone="warning"
      {...question()}
      onConfirm={() => leaveUnsaved(() => (then ? then() : leaving.leave()))}
    />
  );
}

/**
 * Asks before changes made in a sheet, or on a page, are lost: closing it, another row, another page, Back and a reload.
 * `param` names what the sheet shows in the address, so the page's other parameters change without a question. `ask` puts
 * the same question before anything else that would lose them; render `confirm` with the form.
 */
export function useUnsaved(changed: boolean, param: string | readonly string[] = []): { confirm: ReactNode; ask: (go: () => void) => void } {
  const [then, setThen] = useState<(() => void) | null>(null);
  return {
    ask: (go) => (changed ? setThen(() => go) : go()),
    confirm: <AskUnsaved changed={changed} params={typeof param === "string" ? [param] : param} then={then} onAnswered={() => setThen(null)} />,
  };
}

/** A dialog's `unsaved`: the question once something in it was changed, and `null` while nothing would be lost. */
export function useAskIf(changed: boolean): UnsavedQuestion | null {
  useEntered(changed);
  return changed ? question() : null;
}

/** `useAskIf` the fields differ from what the dialog opened with; the dialog mounts anew on every open. */
export function useEdited(fields: unknown): UnsavedQuestion | null {
  const now = JSON.stringify(fields);
  const [first] = useState(now);
  return useAskIf(now !== first);
}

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
  // Not a state: the button says "copied" a render before a state would arrive here, and Escape can come in between.
  const copied = useRef(false);
  const [asking, setAsking] = useState(false);
  const closing = useRef(false);
  const held = () => shown && !copied.current;
  const leaving = useLeaveQuestion(() => held() && !closing.current, held);
  const close = () => {
    closing.current = true;
    onDone();
  };
  return {
    onCopied: () => {
      copied.current = true;
    },
    done: () => (copied.current ? close() : setAsking(true)),
    confirm: (
      <AlertDialog
        open={asking || leaving.asked}
        onOpenChange={() => {
          setAsking(false);
          leaving.stay();
        }}
        tone="warning"
        title={question.title}
        description={question.description}
        confirmLabel={t("kaeso.shownOnce.close", "Close without copying")}
        cancelLabel={t("kaeso.shownOnce.goBack", "Go back")}
        onConfirm={() => (leaving.asked ? leaving.leave() : close())}
      />
    ),
  };
}
