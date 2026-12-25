import { createContext, forwardRef, useContext, useEffect, useId, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { Button } from "../button/button.js";
import { Dialog, KAESO_DIALOG_VARIANTS, type UnsavedQuestion } from "./dialog.js";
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
  title: ReactNode;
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
  submitLabel: string;
  onSubmit: () => void;
  submitting?: boolean | undefined;
  tone?: keyof typeof KAESO_STEP_DIALOG_VARIANTS.tone | undefined;
  size?: keyof typeof KAESO_STEP_DIALOG_VARIANTS.size | undefined;
  inline?: boolean | undefined;
  defaultStep?: number | undefined;
  result?: StepDialogResult | undefined;
  refusedStep?: string | undefined;
  unsaved?: UnsavedQuestion | undefined;
}

export interface StepDialogControls {
  advance: () => void;
}

const StepDialogContext = createContext<StepDialogControls | null>(null);

export function useStepDialog(): StepDialogControls | null {
  return useContext(StepDialogContext);
}

function reducedMotion() {
  return typeof window !== "undefined" && !!window.matchMedia?.("(prefers-reduced-motion: reduce)").matches;
}

const bodyOf = (el: HTMLElement | null | undefined) => el?.closest<HTMLElement>("[data-dialog-body]") ?? null;

export const StepDialog = forwardRef<HTMLDivElement, StepDialogProps>(function StepDialog(
  { open, onOpenChange, title, steps, submitLabel, onSubmit, submitting, tone = "default", size = "sm", inline, defaultStep = 0, result, refusedStep, unsaved },
  ref,
) {
  const [index, setIndex] = useState(defaultStep);
  const uid = useId();
  const phone = usePhoneSheet();
  const t = useUiText();
  const [announced, setAnnounced] = useState(false);
  const [continuing, setContinuing] = useState(false);
  const [enter, setEnter] = useState<"forward" | "back" | null>(null);
  const [refused, setRefused] = useState<string | null>(null);
  const [opened, setOpened] = useState({ open, defaultStep });
  if (opened.open !== open || opened.defaultStep !== defaultStep) {
    setOpened({ open, defaultStep });
    if (open || opened.defaultStep !== defaultStep) {
      setIndex(defaultStep);
      setAnnounced(false);
      setEnter(null);
    }
  }
  const sections = useRef<(HTMLElement | null)[]>([]);
  const resultSection = useRef<HTMLElement | null>(null);
  const moved = useRef(false);
  const shown = useRef(index);
  const go = (to: number) => {
    moved.current = true;
    setRefused(null);
    setAnnounced(true);
    setEnter(reducedMotion() ? null : to > index ? "forward" : "back");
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
  const step = steps[Math.min(index, steps.length - 1)];
  const last = index >= steps.length - 1;
  const blocked = step?.blockedReason;
  if (refused && refused !== blocked) setRefused(null);
  const next = () => {
    if (blocked) return setRefused(blocked);
    if (submitting || continuing) return;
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
  const backTo = useRef((to: number) => to !== index && go(to));
  useLayoutEffect(() => {
    latestNext.current = next;
    backTo.current = (to) => to !== index && go(to);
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
  const stepList = (
    <div className="-m-8 overflow-clip p-8">
      {steps.map((s, i) => (
        <section
          key={s.id}
          ref={(el) => {
            sections.current[i] = el;
          }}
          aria-labelledby={`${uid}-step-${s.id}`}
          {...(i !== index ? { hidden: true } : enter ? { "data-enter": enter } : {})}
          className="flex min-w-0 flex-col gap-16 step-motion"
        >
          <div className="flex flex-col gap-4">
            <h3 id={`${uid}-step-${s.id}`} tabIndex={-1} className="text-body-lg font-medium text-fg outline-none">
              {s.title}
            </h3>
            {s.description && <p className="text-small text-fg-secondary">{s.description}</p>}
          </div>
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
  const frame = {
    ...(open !== undefined ? { open } : {}),
    ...(onOpenChange ? { onOpenChange } : {}),
    ...(inline ? { inline } : {}),
    persistent: true,
  };
  if (result)
    return (
      <Dialog ref={ref} {...frame} anchor="top" size={result.size ?? size} title={result.title} description={result.description} footer={result.footer}>
        <p className="sr-only" aria-live="polite">
          {result.title}
        </p>
        <div className="-m-8 overflow-clip p-8">
          <section ref={resultSection} {...(reducedMotion() ? {} : { "data-enter": "forward" })} className="flex min-w-0 flex-col step-motion">
            {result.content}
          </section>
        </div>
      </Dialog>
    );
  return (
    <Dialog
      ref={ref}
      {...frame}
      anchor="top"
      busy={waiting}
      {...(unsaved ? { unsaved } : {})}
      size={size}
      title={title}
      description={steps.length > 1 ? t("stepDialog.stepOf", "Step {current} of {total}", progress) : undefined}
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
  );
});
StepDialog.displayName = "StepDialog";
