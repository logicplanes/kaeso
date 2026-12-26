import { createContext, forwardRef, useContext, useEffect, useId, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { Button } from "../button/button.js";
import { Dialog, DialogPage, KAESO_DIALOG_VARIANTS, StepCount, type UnsavedQuestion } from "./dialog.js";
import { useTurn } from "./turn.js";
import { focusDialogSection } from "./focus.js";
import { usePhoneSheet } from "../../hooks/use-phone.js";
import { useUiText } from "../../i18n/context.js";

export const KAESO_STEP_DIALOG_VARIANTS = {
  size: {
    sm: { classes: KAESO_DIALOG_VARIANTS.size.sm.classes, description: "440px: most tasks in a few steps (default)" },
    md: { classes: KAESO_DIALOG_VARIANTS.size.md.classes, description: "560px: steps with longer forms" },
    lg: { classes: KAESO_DIALOG_VARIANTS.size.lg.classes, description: "720px: steps with two columns or previews" },
  },
  tone: {
    default: { classes: "", description: "The last step's button is primary (default)" },
    danger: { classes: "", description: "The last step's button is a danger button, for a task that ends in deletion" },
  },
} as const;
export const KAESO_STEP_DIALOG_DEFAULT_VARIANTS = { size: "sm", tone: "default" } as const;

export interface DialogStep {
  id: string;
  title?: ReactNode | undefined;
  description?: ReactNode | undefined;
  content: ReactNode;
  blockedReason?: string | undefined;
  continueLabel?: string | undefined;
  onContinue?: (() => Promise<boolean> | boolean) | undefined;
  finishLabel?: string | undefined;
}

export interface StepDialogResult {
  title: ReactNode;
  description?: ReactNode | undefined;
  content: ReactNode;
  footer: ReactNode;
  size?: keyof typeof KAESO_DIALOG_VARIANTS.size | undefined;
}

export interface StepDialogProps {
  open?: boolean | undefined;
  onOpenChange?: ((open: boolean) => void) | undefined;
  title: ReactNode;
  steps: DialogStep[];
  counted?: boolean | undefined;
  submitLabel: string;
  onSubmit: () => void;
  submitting?: boolean | undefined;
  tone?: keyof typeof KAESO_STEP_DIALOG_VARIANTS.tone | undefined;
  size?: keyof typeof KAESO_STEP_DIALOG_VARIANTS.size | undefined;
  inline?: boolean | undefined;
  defaultStep?: number | undefined;
  result?: StepDialogResult | undefined;
  refusedStep?: string | undefined;
  unsaved?: UnsavedQuestion | null | undefined;
}

export interface StepDialogControls {
  advance: () => void;
}

const StepDialogContext = createContext<StepDialogControls | null>(null);

export function useStepDialog(): StepDialogControls | null {
  return useContext(StepDialogContext);
}

const bodyOf = (el: HTMLElement | null | undefined) => el?.closest<HTMLElement>("[data-dialog-body]") ?? null;

export const StepDialog = forwardRef<HTMLDivElement, StepDialogProps>(function StepDialog(
  {
    open,
    onOpenChange,
    title,
    steps,
    counted = true,
    submitLabel,
    onSubmit,
    submitting,
    tone = "default",
    size = "sm",
    inline,
    defaultStep = 0,
    result,
    refusedStep,
    unsaved,
  },
  ref,
) {
  const [index, setIndex] = useState(defaultStep);
  const uid = useId();
  const phone = usePhoneSheet();
  const t = useUiText();
  const [announced, setAnnounced] = useState(false);
  const [continuing, setContinuing] = useState(false);
  const [refused, setRefused] = useState<string | null>(null);
  const [opened, setOpened] = useState({ open, defaultStep });
  if (opened.open !== open || opened.defaultStep !== defaultStep) {
    setOpened({ open, defaultStep });
    if (open || opened.defaultStep !== defaultStep) {
      setIndex(defaultStep);
      setAnnounced(false);
    }
  }
  const sections = useRef<(HTMLElement | null)[]>([]);
  const enter = useTurn(index);
  const resultSection = useRef<HTMLElement | null>(null);
  const moved = useRef(false);
  const shown = useRef(index);
  const go = (to: number) => {
    moved.current = true;
    setRefused(null);
    setAnnounced(true);
    setIndex(to);
  };
  useLayoutEffect(() => {
    if (shown.current === index) return;
    shown.current = index;
    const body = bodyOf(sections.current[index]);
    if (body) body.scrollTop = 0;
  }, [index]);
  const finished = !!result;
  useLayoutEffect(() => {
    if (!finished) return;
    const body = bodyOf(resultSection.current);
    if (body) body.scrollTop = 0;
    focusDialogSection(resultSection.current);
  }, [finished]);
  useEffect(() => {
    if (!moved.current) return;
    moved.current = false;
    focusDialogSection(sections.current[index]);
  }, [index]);
  // Two quick presses are one: until a step has arrived, neither its main button nor Enter takes the second for an answer to it.
  const arriving = () => !!sections.current[index]?.getAnimations?.().some((a) => a.playState === "running");
  useLayoutEffect(() => {
    const section = sections.current[index];
    const arrival = section?.getAnimations?.()[0];
    const frame = section?.closest<HTMLElement>("[data-dialog-frame]");
    const foot = frame?.querySelector<HTMLElement>("[data-dialog-footer]");
    if (!arrival || !frame || !foot) return;
    // The press falls through to the frame then, which would take the focus from the step's first field.
    const keep = (e: globalThis.MouseEvent) => void (e.target === frame && e.preventDefault());
    const free = () => {
      foot.style.pointerEvents = "";
      frame.removeEventListener("mousedown", keep);
    };
    foot.style.pointerEvents = "none";
    frame.addEventListener("mousedown", keep);
    arrival.finished.then(free, free);
    return free;
  }, [index]);
  const step = steps[Math.min(index, steps.length - 1)];
  const last = index >= steps.length - 1;
  const blocked = step?.blockedReason;
  if (refused && refused !== blocked) setRefused(null);
  const next = () => {
    if (blocked) return setRefused(blocked);
    if (submitting || continuing || arriving()) return;
    if (last) return onSubmit();
    const check = step?.onContinue;
    if (!check) return go(index + 1);
    const to = index + 1;
    setContinuing(true);
    void Promise.resolve()
      .then(check)
      .then(
        (ok) => ok && go(to),
        () => {},
      )
      .finally(() => setContinuing(false));
  };
  const latestNext = useRef(next);
  const backTo = useRef((_to: number) => {});
  useLayoutEffect(() => {
    latestNext.current = next;
    // Refused where people already are, as in a form of one step: the field that says why takes the focus.
    backTo.current = (to) => (to === index ? focusDialogSection(sections.current[to]) : go(to));
  });
  const [advanced, setAdvanced] = useState(0);
  useEffect(() => {
    if (advanced) latestNext.current();
  }, [advanced]);
  const refusedAt = steps.findIndex((s) => s.id === refusedStep);
  useEffect(() => {
    if (refusedAt >= 0) backTo.current(refusedAt);
  }, [refusedAt]);
  const controls = useMemo<StepDialogControls>(() => ({ advance: () => setAdvanced((n) => n + 1) }), []);
  const waiting = !!submitting || continuing;
  // The head of a phone's sheet closes it, so its foot has room for the way past steps that are fine as they are.
  const finishes = phone && !last && !blocked && steps.slice(index).every((s) => !s.blockedReason && !s.onContinue) ? step?.finishLabel : undefined;
  const progress = { current: index + 1, total: steps.length };
  const continueLabel = t("stepDialog.continue", "Continue");
  const [heardBefore, heardAfter = ""] = t("stepDialog.stepAnnouncement", "Step {current} of {total}: {title}", progress).split("{title}");
  // One step without a title of its own is a plain form: the dialog's title names it, and its sentence stands under that.
  const plain = steps.length === 1 && !step?.title;
  const counts = counted && steps.length > 1;
  const stepList = (
    <div>
      {steps.map((s, i) => (
        <section
          key={s.id}
          ref={(el) => {
            sections.current[i] = el;
          }}
          {...(plain ? {} : { "aria-labelledby": `${uid}-step-${s.id}` })}
          {...(i !== index ? { hidden: true } : enter ? { "data-enter": enter } : {})}
          className="flex min-w-0 animate-layer-in flex-col gap-16"
        >
          {!plain && (
            <div className="flex flex-col gap-4">
              <h3 id={`${uid}-step-${s.id}`} tabIndex={-1} className="text-title-sm font-semibold text-fg text-balance outline-none">
                {s.title}
              </h3>
              {s.description && <p className="text-body text-fg-secondary text-pretty">{s.description}</p>}
            </div>
          )}
          {s.content}
          {i === index && refused && (
            <p data-step-refused="" className="text-small text-fg-secondary">
              {refused}
            </p>
          )}
        </section>
      ))}
    </div>
  );
  // One step is a form like any other and closes with a press outside, once it says what would be lost. Real steps, a
  // deletion and what was just made stay.
  const persistent = steps.length > 1 || tone === "danger" || unsaved === undefined || !!result;
  const frame = {
    ...(open !== undefined ? { open } : {}),
    ...(onOpenChange ? { onOpenChange } : {}),
    ...(inline ? { inline } : {}),
    persistent,
  };
  if (result)
    return (
      <StepCount value={false}>
        <DialogPage value={steps.length}>
          <Dialog ref={ref} {...frame} size={result.size ?? size} title={result.title} description={result.description} footer={result.footer}>
            <p className="sr-only" aria-live="polite">
              {result.title}
            </p>
            <section ref={resultSection} data-enter="forward" className="flex min-w-0 animate-layer-in flex-col">
              {result.content}
            </section>
          </Dialog>
        </DialogPage>
      </StepCount>
    );
  return (
    <StepCount value={counts}>
      <DialogPage value={index}>
        <Dialog
          ref={ref}
          {...frame}
          busy={waiting}
          {...(unsaved ? { unsaved } : {})}
          size={size}
          title={title}
          description={counts ? t("stepDialog.stepOf", "Step {current} of {total}", progress) : plain ? step?.description : undefined}
          onSubmit={next}
          footer={
            <>
              {finishes ? (
                <Button onClick={onSubmit} loading={submitting} disabled={continuing}>
                  {finishes}
                </Button>
              ) : index > 0 ? (
                <Button onClick={() => go(index - 1)} disabled={waiting}>
                  {t("stepDialog.back", "Back")}
                </Button>
              ) : (
                <Button onClick={() => onOpenChange?.(false)} disabled={waiting}>
                  {t("stepDialog.cancel", "Cancel")}
                </Button>
              )}
              <Button
                variant={last && tone === "danger" ? "danger" : "primary"}
                loading={last ? submitting : continuing}
                disabled={!!blocked}
                {...(blocked ? { disabledReason: blocked } : {})}
                onClick={next}
              >
                {last ? submitLabel : (step?.continueLabel ?? continueLabel)}
              </Button>
            </>
          }
        >
          <p className="sr-only" aria-live="polite">
            {refused ??
              (announced && step && (
                <>
                  {heardBefore}
                  {step.title}
                  {heardAfter}
                </>
              ))}
          </p>
          <StepDialogContext.Provider value={controls}>{stepList}</StepDialogContext.Provider>
        </Dialog>
      </DialogPage>
    </StepCount>
  );
});
StepDialog.displayName = "StepDialog";
