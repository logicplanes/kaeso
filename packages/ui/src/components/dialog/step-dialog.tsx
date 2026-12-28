import { createContext, forwardRef, useContext, useEffect, useId, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { Button } from "../button/button.js";
import { Dialog, DialogPage, KAESO_DIALOG_VARIANTS, PageSlots, QuietTitle, type UnsavedQuestion } from "./dialog.js";
import { pageSlot, usePages } from "./pages.js";
import { focusDialogSection } from "./focus.js";
import { DIALOG_ANSWERS, refusal, useRefused } from "./foot.js";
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
  /** What this step asks. Without it, where the steps aren't counted, the dialog's own title stands over the step. */
  title?: ReactNode | undefined;
  description?: ReactNode | undefined;
  content: ReactNode;
  /** Controls that stay under the heading while the step scrolls, such as the search over a list. */
  toolbar?: ReactNode | undefined;
  /** A quiet action at the foot's start, such as another way of doing the same. */
  footerStart?: ReactNode | undefined;
  /** What else can be done with the step, before its main button: "Clear selection". On the first step it takes Cancel's place. */
  actions?: ReactNode | undefined;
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
  submitLabel?: string | undefined;
  onSubmit?: (() => void) | undefined;
  submitting?: boolean | undefined;
  tone?: keyof typeof KAESO_STEP_DIALOG_VARIANTS.tone | undefined;
  size?: keyof typeof KAESO_STEP_DIALOG_VARIANTS.size | undefined;
  inline?: boolean | undefined;
  defaultStep?: number | undefined;
  step?: string | undefined;
  onStepChange?: ((id: string) => void) | undefined;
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
    step: wanted,
    onStepChange,
    result,
    refusedStep,
    unsaved,
  },
  ref,
) {
  const [inner, setIndex] = useState(defaultStep);
  const index = Math.max(0, wanted === undefined ? Math.min(inner, steps.length - 1) : steps.findIndex((s) => s.id === wanted));
  const uid = useId();
  const phone = usePhoneSheet();
  const t = useUiText();
  const [announced, setAnnounced] = useState(false);
  const [continuing, setContinuing] = useState(false);
  const [opened, setOpened] = useState({ open, defaultStep });
  if (opened.open !== open || opened.defaultStep !== defaultStep) {
    setOpened({ open, defaultStep });
    if (open || opened.defaultStep !== defaultStep) {
      setIndex(defaultStep);
      setAnnounced(false);
    }
  }
  const { enter, sections, remember, forget } = usePages(index);
  const resultSection = useRef<HTMLElement | null>(null);
  const go = (to: number) => {
    setAnnounced(true);
    if (wanted === undefined) setIndex(to);
    const id = steps[to]?.id;
    if (id !== undefined) onStepChange?.(id);
  };
  const finished = !!result;
  const wasFinished = useRef(finished);
  useLayoutEffect(() => {
    const before = wasFinished.current;
    wasFinished.current = finished;
    if (!finished || before) return;
    const body = resultSection.current?.closest("[data-dialog-body]");
    if (body) body.scrollTop = 0;
    focusDialogSection(resultSection.current);
  }, [finished]);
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
  }, [index, sections]);
  const step = steps[index];
  const last = index >= steps.length - 1;
  const blocked = step?.blockedReason;
  const [refused, refuse] = useRefused(blocked);
  const next = () => {
    if (refuse()) return;
    if (submitting || continuing || arriving()) return;
    if (last) return onSubmit?.();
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
    // The field that says why takes the focus, also where people already are, as in a form of one step.
    backTo.current = (to) => {
      forget(to);
      if (to === index) focusDialogSection(sections.current[to]);
      else go(to);
    };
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
  const counts = counted && steps.length > 1;
  // Its first step may be the dialog itself, such as a list to choose from: the dialog's title names it, and its sentence
  // stands under that. Any other has a headline of its own, over which the dialog's title is a quiet line.
  const plain = (s: DialogStep | undefined) => !counts && !s?.title;
  const slot = (of: (s: DialogStep) => ReactNode) =>
    pageSlot(
      steps.map((s) => [s.id, of(s)]),
      index,
      remember,
    );
  const heading = (s: DialogStep) =>
    plain(s) ? null : (
      <div className="flex w-full flex-col gap-4">
        <h3 id={`${uid}-step-${s.id}`} tabIndex={-1} className="text-title-sm font-semibold text-fg text-balance outline-none">
          {s.title}
        </h3>
        {s.description && <p className="text-body text-fg-secondary text-pretty">{s.description}</p>}
      </div>
    );
  const stepList = (
    <div>
      {steps.map((s, i) => (
        <section
          key={s.id}
          ref={(el) => {
            sections.current[i] = el;
          }}
          {...(plain(s) ? {} : { "aria-labelledby": `${uid}-step-${s.id}` })}
          {...(i !== index ? { hidden: true } : enter ? { "data-enter": enter } : {})}
          className="flex min-w-0 animate-layer-in flex-col gap-16"
          onFocus={remember(i)}
        >
          {!s.toolbar && heading(s)}
          {s.content}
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
      <QuietTitle value={false}>
        <PageSlots value={{ toolbar: false, footerStart: false }}>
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
        </PageSlots>
      </QuietTitle>
    );
  const back = index > 0;
  // A phone's sheet has a close circle, so its foot has room for the other way instead of Cancel.
  const cancels = !back && !step?.actions && !(phone && step?.footerStart);
  const words = step?.title ?? title;
  return (
    <QuietTitle value={!plain(step)}>
      <PageSlots value={{ toolbar: !!step?.toolbar, footerStart: !!step?.footerStart }}>
        <DialogPage value={index}>
          <Dialog
            ref={ref}
            {...frame}
            busy={waiting}
            {...(unsaved ? { unsaved } : {})}
            size={size}
            title={title}
            description={counts ? t("stepDialog.stepOf", "Step {current} of {total}", progress) : plain(step) ? step?.description : undefined}
            onSubmit={next}
            toolbar={slot(
              (s) =>
                s.toolbar && (
                  <>
                    {heading(s)}
                    {s.toolbar}
                  </>
                ),
            )}
            footerStart={slot((s) => s.footerStart)}
            footer={
              <>
                {refusal(refused, !!(step?.footerStart || step?.actions))}
                {slot((s) => s.actions)}
                <div className={DIALOG_ANSWERS}>
                  {finishes ? (
                    <Button onClick={onSubmit} loading={submitting} disabled={continuing}>
                      {finishes}
                    </Button>
                  ) : back ? (
                    <Button onClick={() => go(index - 1)} disabled={waiting}>
                      {t("stepDialog.back", "Back")}
                    </Button>
                  ) : (
                    cancels && (
                      <Button onClick={() => onOpenChange?.(false)} disabled={waiting}>
                        {t("stepDialog.cancel", "Cancel")}
                      </Button>
                    )
                  )}
                  {(!last || submitLabel) && (
                    <Button
                      variant={last && tone === "danger" ? "danger" : "primary"}
                      loading={last ? submitting : continuing}
                      disabled={!!blocked}
                      {...(blocked ? { disabledReason: blocked } : {})}
                      onClick={next}
                    >
                      {last ? submitLabel : (step?.continueLabel ?? continueLabel)}
                    </Button>
                  )}
                </div>
              </>
            }
          >
            <p className="sr-only" aria-live="polite">
              {(announced || (wanted !== undefined && back)) &&
                (counts ? (
                  <>
                    {heardBefore}
                    {words}
                    {heardAfter}
                  </>
                ) : (
                  words
                ))}
            </p>
            <StepDialogContext.Provider value={controls}>{stepList}</StepDialogContext.Provider>
          </Dialog>
        </DialogPage>
      </PageSlots>
    </QuietTitle>
  );
});
StepDialog.displayName = "StepDialog";
