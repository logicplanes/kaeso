import { forwardRef, useEffect, useLayoutEffect, useRef, useState, type AnimationEvent, type ReactNode, type Ref } from "react";
import { Toast as BaseToast } from "@base-ui/react/toast";
import { usePortalContainer } from "../../utils/portal-context.js";
import { observeResize } from "../../utils/observe-resize.js";
import { cn } from "../../utils/cn.js";
import { icons } from "../../icons/vocabulary.js";
import { Icon } from "../icon/icon.js";
import { Spinner } from "../loader/loader.js";
import { SwapText } from "../swap-text/swap-text.js";
import { useUiText } from "../../i18n/context.js";

export const KAESO_TOAST_VARIANTS = {
  tone: {
    neutral: { classes: "", description: "A plain message (default)" },
    success: { classes: "text-success", description: "Success: a green check before the words" },
    error: { classes: "text-danger", description: "Errors: a red mark; announced as an alert" },
    warning: { classes: "text-warning", description: "Warnings" },
    info: { classes: "text-info", description: "Information" },
    loading: { classes: "text-toast-fg-secondary", description: "Work underway: a spinner" },
  },
} as const;
export const KAESO_TOAST_DEFAULT_VARIANTS = { tone: "neutral" } as const;
type Tone = keyof typeof KAESO_TOAST_VARIANTS.tone;

const ICON = { success: icons.success, error: icons.error, warning: icons.warning, info: icons.info } as const;

export const toastManager = BaseToast.createToastManager();

export interface ToastOptions {
  description?: ReactNode | undefined;
  action?: { label: string; onClick: () => void } | undefined;
  timeout?: number | undefined;
  id?: string | undefined;
}

interface ToastData {
  reserve?: ReactNode[] | undefined;
}

const stays = (tone: Tone, o: ToastOptions) => tone === "error" || !!o.action;

let added = 0;

function add(tone: Tone, title: ReactNode, o: ToastOptions = {}) {
  const timeout = o.timeout ?? (stays(tone, o) ? 0 : undefined);
  const id = o.id ?? `k-toast-${++added}`;
  const action = o.action;
  return toastManager.add({
    id,
    title,
    type: tone,
    ...(o.description !== undefined ? { description: o.description } : {}),
    ...(timeout !== undefined ? { timeout } : {}),
    ...(tone === "error" ? { priority: "high" as const } : {}),
    // An action is the toast's answer: once taken, the toast has nothing left to offer, and it
    // would otherwise stay, as toasts with an action do, offering the same action again.
    ...(action
      ? {
          actionProps: {
            children: action.label,
            onClick: () => {
              toastManager.close(id);
              action.onClick();
            },
          },
        }
      : {}),
  });
}

export const toast = Object.assign((title: ReactNode, o?: ToastOptions) => add("neutral", title, o), {
  success: (title: ReactNode, o?: ToastOptions) => add("success", title, o),
  error: (title: ReactNode, o?: ToastOptions) => add("error", title, o),
  warning: (title: ReactNode, o?: ToastOptions) => add("warning", title, o),
  info: (title: ReactNode, o?: ToastOptions) => add("info", title, o),
  dismiss: (id?: string) => toastManager.close(id),
  promise: <T,>(p: Promise<T>, m: { loading: string; success: string | ((v: T) => string); error: string | ((e: unknown) => string) }) => {
    const reserve = [m.loading, ...(typeof m.success === "string" ? [m.success] : []), ...(typeof m.error === "string" ? [m.error] : [])];
    return toastManager.promise(p, {
      loading: { title: m.loading, type: "loading", timeout: 0, data: { reserve } },
      success: (v: T) => ({ title: typeof m.success === "function" ? m.success(v) : m.success, type: "success", data: { reserve } }),
      error: (e: unknown) => ({
        title: typeof m.error === "function" ? m.error(e) : m.error,
        type: "error",
        priority: "high",
        timeout: 0,
        data: { reserve },
      }),
    });
  },
});

function ToneIcon({ tone, multi }: { tone: Tone; multi: boolean }) {
  if (tone === "neutral") return null;
  return (
    <span className={cn("flex shrink-0", multi && "mt-2 self-start", KAESO_TOAST_VARIANTS.tone[tone].classes)}>
      {tone === "loading" ? <Spinner size="sm" /> : <Icon icon={ICON[tone]} size="sm" />}
    </span>
  );
}

// Dark in both themes, so what stands among its words, such as Code, takes the dark theme too.
const SURFACE = "relative flex min-h-44 max-w-560 items-center gap-10 bg-toast py-8 text-body font-medium text-toast-fg shadow-toast";
const ACTION =
  "inline-flex h-32 shrink-0 cursor-pointer items-center rounded-pill bg-toast-action px-12 text-body font-medium text-toast-fg transition-control hover:bg-toast-action-hover focus-ring focus-on-toast";
const CLOSE =
  "relative inline-flex size-24 shrink-0 cursor-pointer items-center justify-center rounded-pill text-toast-fg-secondary transition-control tap-target hover:bg-toast-action hover:text-toast-fg focus-ring focus-on-toast";
const padEnd = (action: boolean, close: boolean) => (close ? "pr-10" : action ? "pr-6" : "pr-16");

// Whether the words wrap, read from the words: an action's button makes a one-line toast 48px tall, and it stays a pill
// with its icon beside the line.
function useMultiline(title: ReactNode, description: ReactNode) {
  const ref = useRef<HTMLDivElement>(null);
  const text = useRef<HTMLSpanElement>(null);
  const [multi, setMulti] = useState(false);
  useLayoutEffect(() => {
    const el = text.current;
    if (el) setMulti(el.offsetHeight > (parseFloat(getComputedStyle(el).lineHeight) || 20) * 1.5);
  }, [title, description]);
  return [ref, text, multi] as const;
}

export interface ToastCapsuleProps {
  tone?: Tone | undefined;
  title: ReactNode;
  description?: ReactNode | undefined;
  action?: string | undefined;
  closable?: boolean | undefined;
  "data-force"?: string | undefined;
}

export const ToastCapsule = forwardRef<HTMLDivElement, ToastCapsuleProps>(function ToastCapsule(
  { tone = "neutral", title, description, action, closable, "data-force": force },
  ref,
) {
  const [surface, text, multi] = useMultiline(title, description);
  const t = useUiText();
  return (
    <div ref={ref} role="status" className="k-toast-static relative w-max" {...(tone === "error" || action ? { "data-stays": "" } : {})}>
      <div
        ref={surface}
        className={cn(SURFACE, multi ? "rounded-toast" : "rounded-pill", tone === "neutral" ? "pl-16" : "pl-14", padEnd(!!action, !!closable))}
      >
        <ToneIcon tone={tone} multi={multi} />
        <span ref={text} data-theme="dark" className="min-w-0 text-pretty wrap-break-word">
          {title}
          {description && <span className="font-regular text-toast-fg-secondary"> {description}</span>}
        </span>
        {action && (
          <button type="button" className={ACTION}>
            {action}
          </button>
        )}
        {closable && (
          <button type="button" aria-label={t("toast.dismiss", "Dismiss")} className={CLOSE} {...(force ? { "data-force": force } : {})}>
            <Icon icon={icons.close} size="xs" />
          </button>
        )}
      </div>
    </div>
  );
});
ToastCapsule.displayName = "ToastCapsule";

type ManagedToast = ReturnType<typeof BaseToast.useToastManager>["toasts"][number];

/** What those behind the first one take from it, so the pile is one card and its edges. */
interface Front {
  width: number;
  radius: string;
}

function ToastItem({ item, index, limit, onFront }: { item: ManagedToast; index: number; limit: number; onFront: (front: Front) => void }) {
  const t = useUiText();
  const tone = ((item.type as Tone) ?? "neutral") as Tone;
  const reserve = (item.data as ToastData | undefined)?.reserve;
  const [ref, text, multi] = useMultiline(item.title, item.description);
  const stays = item.timeout === 0 && tone !== "loading";
  useLayoutEffect(() => {
    const el = ref.current;
    if (index !== 0 || !el) return;
    const report = () => onFront({ width: Math.round(el.offsetWidth), radius: `var(--k-radius-${multi ? "toast" : "pill"})` });
    report();
    return observeResize([el], report);
  }, [index, multi, onFront, ref]);
  return (
    <BaseToast.Root
      toast={item}
      swipeDirection={["down", "left", "right"]}
      className="k-toast outline-none"
      {...(stays ? { "data-stays": "" } : {})}
      {...(index > 0 ? { "data-behind": "" } : {})}
      {...(index >= limit ? { "data-index-hidden": "" } : {})}
    >
      <div
        ref={ref}
        className={cn(
          "k-toast-surface",
          SURFACE,
          multi ? "rounded-toast" : "rounded-pill",
          tone === "neutral" ? "pl-16" : "pl-14",
          padEnd(!!item.actionProps, stays),
        )}
      >
        <div className="k-toast-content flex min-w-0 items-center gap-10">
          <ToneIcon tone={tone} multi={multi} />
          <span ref={text} data-theme="dark" className="min-w-0 text-pretty wrap-break-word">
            {reserve ? (
              <SwapText reserve={reserve} align="start">
                <BaseToast.Title render={<span />} />
              </SwapText>
            ) : (
              <BaseToast.Title render={<span />} />
            )}
            {item.description && (
              <>
                {" "}
                <BaseToast.Description render={<span />} className="font-regular text-toast-fg-secondary" />
              </>
            )}
          </span>
          {item.actionProps && <BaseToast.Action className={ACTION} />}
          {stays && (
            <BaseToast.Close aria-label={t("toast.dismiss", "Dismiss")} className={CLOSE}>
              <Icon icon={icons.close} size="xs" />
            </BaseToast.Close>
          )}
        </div>
      </div>
    </BaseToast.Root>
  );
}

function List({ limit, viewportRef }: { limit: number; viewportRef: Ref<HTMLDivElement> }) {
  const { toasts } = BaseToast.useToastManager();
  const live = toasts.filter((item) => item.transitionStatus !== "ending");
  const [front, setFront] = useState<Front | null>(null);
  const onAnimationStart = usePauseWhileWaiting(toasts.length);
  const t = useUiText();
  return (
    <BaseToast.Portal container={usePortalContainer()}>
      <BaseToast.Viewport
        ref={viewportRef}
        aria-label={t("toast.notifications", "Notifications")}
        onAnimationStart={onAnimationStart}
        className="k-toast-viewport fixed right-0 bottom-safe-24 left-0 z-60 mx-auto h-0 w-full toast-viewport-width outline-none print:hidden"
        style={{ ["--k-front-width" as string]: front ? `${front.width}px` : "auto", ["--k-front-radius" as string]: front?.radius }}
      >
        {toasts.map((item) => (
          <ToastItem key={item.id} item={item} index={Math.max(0, live.indexOf(item))} limit={limit} onFront={setFront} />
        ))}
      </BaseToast.Viewport>
    </BaseToast.Portal>
  );
}

export interface ToasterProps {
  limit?: number | undefined;
  timeout?: number | undefined;
}

// Base UI pauses toast timers while the window is blurred, and only then: tell it the same way the browser would.
const pauseTimers = () => window.dispatchEvent(new FocusEvent("blur"));
const resumeTimers = () => window.dispatchEvent(new FocusEvent("focus"));

/** Stops the time of notices that wait behind a phone's menu, those that come meanwhile too. The style sheet says when, by the animation it starts. */
function usePauseWhileWaiting(count: number) {
  const waits = useRef(false);
  // Base UI hears the window only while there are notices, so one that comes to none has to be stopped by itself.
  useEffect(() => {
    if (count > 0 && waits.current) pauseTimers();
  }, [count]);
  // A touch outside the notices, such as one that scrolls the menu, starts their time again, right after this hears it.
  useEffect(() => {
    const again = () => void setTimeout(() => waits.current && pauseTimers());
    window.addEventListener("pointerdown", again, true);
    return () => window.removeEventListener("pointerdown", again, true);
  }, []);
  return (e: AnimationEvent<HTMLElement>) => {
    if (e.animationName === "k-toasts-wait") {
      waits.current = true;
      pauseTimers();
    } else if (e.animationName === "k-toasts-return" && waits.current) {
      waits.current = false;
      if (document.hasFocus()) resumeTimers();
    }
  };
}

// A hidden tab, which a phone's app switcher or a minimised window makes without a blur, pauses them too.
function usePauseWhileHidden() {
  useEffect(() => {
    const onChange = () => {
      if (document.visibilityState === "hidden") pauseTimers();
      else if (document.hasFocus()) resumeTimers();
    };
    document.addEventListener("visibilitychange", onChange);
    return () => document.removeEventListener("visibilitychange", onChange);
  }, []);
}

export const Toaster = forwardRef<HTMLDivElement, ToasterProps>(function Toaster({ limit = 3, timeout = 5000 }, ref) {
  usePauseWhileHidden();
  return (
    <BaseToast.Provider toastManager={toastManager} limit={limit} timeout={timeout}>
      <List limit={limit} viewportRef={ref} />
    </BaseToast.Provider>
  );
});
Toaster.displayName = "Toaster";
