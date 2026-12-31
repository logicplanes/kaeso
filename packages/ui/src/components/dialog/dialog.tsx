import { useScrolledUnder } from "../../hooks/use-scrolled-under.js";
import { GutterContent, InsetContent, RaisedContent } from "../../utils/inset.js";
import { usePortalContainer } from "../../utils/portal-context.js";
import {
  cloneElement,
  createContext,
  forwardRef,
  use,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type KeyboardEvent,
  type MouseEvent,
  type ReactElement,
  type ReactNode,
  type Ref,
  type SyntheticEvent,
} from "react";
import { Dialog as BaseDialog } from "@base-ui/react/dialog";
import { AlertDialog as BaseAlertDialog } from "@base-ui/react/alert-dialog";
import { cn } from "../../utils/cn.js";
import { useRestoreFocus } from "../../utils/restore-focus.js";
import { useScopedDialog } from "../../utils/dialog-scope.js";
import { OverNonModalSheet } from "../../utils/over-sheet.js";
import { icons } from "../../icons/vocabulary.js";
import { useUiText } from "../../i18n/context.js";
import { Button } from "../button/button.js";
import { Input } from "../input/input.js";
import { initialDialogControl } from "./focus.js";
import { DIALOG_ANSWERS, refusal, useRefused } from "./foot.js";
import { isTouch, useNoKeyboardYet } from "../../utils/keyboard-field.js";
import { useResizeMotion } from "../../utils/resize-motion.js";
import { typedMatches } from "../../utils/typed-matches.js";
import { mergeRefs } from "../../utils/merge-refs.js";
import { moveFocus } from "../../utils/move-focus.js";
import { useArrives } from "../../hooks/use-arrives.js";
import { useLastLook } from "../../utils/last-look.js";
import { usePhoneLayer } from "../../utils/phone-layer.js";

// By name, as a table that reads another table's classes keeps both in every bundle, used or not.
export const DIALOG_SM = "w-440";
export const DIALOG_MD = "w-560";
export const DIALOG_LG = "w-720";

export const KAESO_DIALOG_VARIANTS = {
  size: {
    sm: { classes: DIALOG_SM, description: "440px: confirmations, short forms" },
    md: { classes: DIALOG_MD, description: "560px: forms (default)" },
    lg: { classes: DIALOG_LG, description: "720px: two columns, previews" },
    fit: { classes: "w-max", description: "As wide as what it holds, up to the window: a picture" },
  },
  tone: {
    default: { classes: "", description: "The button that `submitLabel` names is primary (default)" },
    danger: { classes: "", description: "It is a danger button, for what stops or removes something" },
  },
} as const;
export const KAESO_DIALOG_DEFAULT_VARIANTS = { size: "md", tone: "default" } as const;

const BACKDROP = "fixed inset-0 z-50 bg-overlay backdrop-motion away";
const DIALOG_VIEWPORT = "foot:phone-dialog-room dialog-middle fixed inset-0 z-50 flex flex-col items-center px-16";
const DIALOG_POPUP =
  "relative flex dialog-limits min-h-0 shrink-0 flex-col overflow-hidden rounded-dialog layer-tone bg-raised text-fg shadow-dialog outline-none dialog-motion away foot:phone-dialog foot:phone-plate foot:w-full";

const DialogBusy = createContext(false);
/** Which places of the frame the shown page fills, while the other pages' parts stay in them, hidden. */
export const PageSlots = createContext({ toolbar: true, footerStart: true });
/** Over a page with a headline of its own the dialog's title is a quiet line, and its description, the count of the steps, on it. */
export const QuietTitle = createContext(false);
/** Which of its pages a dialog with steps or layers shows. In any dialog another title is another page too. */
export const DialogPage = createContext(0);

function isComposing(e: KeyboardEvent): boolean {
  // Safari ends composition before the Enter that confirms it, leaving only keyCode 229: https://bugs.webkit.org/show_bug.cgi?id=165004
  return e.nativeEvent.isComposing || e.keyCode === 229;
}

function keepFocusOnBackdrop(e: MouseEvent<HTMLElement>) {
  if (e.target === e.currentTarget) e.preventDefault();
}

/** Where each dialog put the focus itself, until somebody presses or types in it: what loads meanwhile may be what they came for. */
const placed = new WeakMap<Element, Element>();
const leaveFocus = (e: SyntheticEvent) => void placed.delete(e.currentTarget);

/** Keeps the focus in an open dialog when the control that had it goes, and takes it along when its first field arrives late. */
function useKeepFocus(box: HTMLElement | null, inline: boolean | undefined) {
  const had = useRef(false);
  useEffect(() => {
    const active = document.activeElement;
    const lost = !active || active === document.body;
    const frame = box?.querySelector<HTMLElement>("[data-dialog-frame]");
    // One that takes another's place waits for its own turn: the focus the other gives back comes after its first renders.
    if (inline || !box || !frame || (lost ? !had.current : active !== placed.get(frame)) || box.matches("[data-ending-style], [data-closed]")) return;
    // Under another dialog it leaves the focus alone: what somebody types, their password maybe, belongs to the one above.
    if (box.closest('[inert], [aria-hidden="true"]')) return;
    const first = initialDialogControl(frame);
    if (!first || first === active) return;
    moveFocus(first, { preventScroll: true });
    if (!lost) placed.set(frame, first);
  });
  return () => void (had.current = true);
}

const SINGLE_LINE = new Set(["text", "email", "password", "tel", "url", "number"]);

function submitsOnEnter(e: KeyboardEvent): boolean {
  if (e.key !== "Enter" || e.altKey || isComposing(e)) return false;
  if (e.metaKey || e.ctrlKey) return true;
  const target = e.target as HTMLElement;
  return !e.defaultPrevented && !e.shiftKey && target instanceof HTMLInputElement && SINGLE_LINE.has(target.type) && target.getAttribute("role") !== "combobox";
}

function useBox(inline: boolean | undefined) {
  const [box, setBox] = useState<HTMLElement | null>(null);
  const ref = useCallback((el: HTMLElement | null) => setBox(inline ? el : (el?.parentElement ?? null)), [inline]);
  return [box, ref] as const;
}

/** What a dialog asks before closing would lose what a person entered. */
export interface UnsavedQuestion {
  title: string;
  description: string;
  confirmLabel: string;
  cancelLabel: string;
}

export interface DialogProps {
  open?: boolean | undefined;
  defaultOpen?: boolean | undefined;
  onOpenChange?: ((open: boolean) => void) | undefined;
  trigger?: ReactElement | undefined;
  title: ReactNode;
  description?: ReactNode | undefined;
  picture?: { src: string; alt: string } | undefined;
  reading?: boolean | undefined;
  busy?: boolean | undefined;
  size?: keyof typeof KAESO_DIALOG_VARIANTS.size | undefined;
  children?: ReactNode | undefined;
  toolbar?: ReactNode | undefined;
  footer?: ReactNode | undefined;
  footerStart?: ReactNode | undefined;
  onSubmit?: (() => void) | undefined;
  hideClose?: boolean | undefined;
  className?: string | undefined;
  inline?: boolean | undefined;
  persistent?: boolean | undefined;
  unsaved?: UnsavedQuestion | null | undefined;
  submitLabel?: string | undefined;
  blockedReason?: string | null | undefined;
  tone?: keyof typeof KAESO_DIALOG_VARIANTS.tone | undefined;
}

function DialogFrame({
  title,
  description,
  picture,
  reading,
  children,
  toolbar,
  footer: ownFooter,
  footerStart,
  submitLabel,
  blockedReason,
  tone,
  onSubmit,
  hideClose,
  size = "md",
  className,
  inline,
  busy,
  rootRef,
}: DialogProps & { rootRef?: Ref<HTMLDivElement> | undefined }) {
  const { ref, under, scrolled, check } = useScrolledUnder<HTMLDivElement>();
  const slots = use(PageSlots);
  const quietTitle = use(QuietTitle);
  const page = `${use(DialogPage)} ${typeof title === "string" ? title : ""}`;
  // Over a foot a line says that there is more; without one, and without a bar on top, its rows fade as a list's do.
  const fades = !ownFooter && !submitLabel && !footerStart && !toolbar;
  const [box, boxRef] = useBox(inline);
  const quiet = useNoKeyboardYet();
  const frameRef = useMemo(() => mergeRefs(quiet.arrived, boxRef, rootRef), [quiet.arrived, boxRef, rootRef]);
  useResizeMotion(box, check, inline ? undefined : page);
  const focused = useKeepFocus(box, inline);
  const [refused, refuse] = useRefused(blockedReason);
  const t = useUiText();
  const Title = inline ? "h2" : BaseDialog.Title;
  const closeButton = <Button variant="quiet" size="sm" icon={icons.close} aria-label={t("dialog.close", "Close")} tooltip={false} disabled={!!busy} />;
  const close = hideClose ? null : inline ? closeButton : <BaseDialog.Close render={closeButton} />;
  const Description = inline ? "p" : BaseDialog.Description;
  const cancel = <Button disabled={!!busy}>{t("alertDialog.cancel", "Cancel")}</Button>;
  const footer =
    ownFooter ||
    (submitLabel && (
      <div className={DIALOG_ANSWERS}>
        {inline ? cancel : <BaseDialog.Close render={cancel} />}
        <Button
          variant={tone === "danger" ? "danger" : "primary"}
          loading={!!busy}
          disabled={!!blockedReason}
          disabledReason={blockedReason ?? undefined}
          onClick={() => onSubmit?.()}
        >
          {submitLabel}
        </Button>
      </div>
    ));
  return (
    <DialogBusy value={!!busy}>
      <QuietTitle value={false}>
        <DialogPage value={0}>
          <div
            ref={frameRef}
            data-dialog-frame=""
            inert={!inline && quiet.inert}
            className={cn(
              "flex min-h-0 flex-col",
              // A container's width never comes from what it holds.
              size !== "fit" && "@container",
              inline ? "max-w-full rounded-dialog layer-tone bg-raised shadow-dialog" : "foot:w-full max-w-full flex-1 self-center",
              KAESO_DIALOG_VARIANTS.size[size].classes,
              className,
            )}
            onKeyDown={(e: KeyboardEvent) => {
              // A key held down answers one question, not the next ones too.
              if (e.key === "Enter" && e.repeat && !(e.target as HTMLElement).matches("textarea, [contenteditable]")) return e.preventDefault();
              // A list or a calendar opened from it stands outside it: its keys are its own.
              if (onSubmit && !busy && e.currentTarget.contains(e.target as Node) && submitsOnEnter(e)) {
                e.preventDefault();
                if (!refuse()) onSubmit();
              }
            }}
            onKeyDownCapture={leaveFocus}
            onPointerDownCapture={leaveFocus}
            onFocus={focused}
          >
            {!picture && (
              <div
                data-dialog-header=""
                data-layer-handle=""
                className={cn(
                  "flex shrink-0 items-start gap-x-12 px-20 pt-20 transition-control",
                  quietTitle ? "pb-8" : "flex-wrap pb-16",
                  !inline && "foot:phone-layer-grip",
                  scrolled && !toolbar && !fades && "hairline-b-strong",
                )}
              >
                <Title
                  className={cn(
                    "min-w-0",
                    // The count of the steps never breaks; a long task before it gives way.
                    quietTitle
                      ? "truncate text-body leading-24 font-medium text-fg-secondary"
                      : "flex-1 text-title-sm font-semibold text-fg text-balance wrap-anywhere",
                  )}
                >
                  {title}
                </Title>
                {quietTitle && description && (
                  <Description className="flex-1 text-body leading-24 whitespace-nowrap text-fg-secondary tabular">{description}</Description>
                )}
                {close && (
                  <span data-dialog-close="" className="ms-auto -me-10 -my-4 flex h-32 items-center">
                    {close}
                  </span>
                )}
                {!quietTitle && description && (
                  <Description className="basis-full pt-4 text-body text-fg-secondary text-pretty wrap-anywhere">{description}</Description>
                )}
              </div>
            )}
            {toolbar && (
              <div
                data-dialog-toolbar=""
                hidden={!slots.toolbar}
                className={cn("flex shrink-0 flex-wrap items-center gap-8 px-20 pb-12 transition-control", scrolled && "hairline-b-strong")}
              >
                {toolbar}
              </div>
            )}
            {/* Under its last line as much room as the target of a text link reaches over it, 12px for a finger, or the body would scroll
              by that and say there is more. The foot gives as much of its own, so nothing moves. */}
            {(children || picture) && (
              <div
                ref={ref}
                data-dialog-body=""
                {...(reading ? { "data-autofocus": "", tabIndex: -1, role: "group", ...(typeof title === "string" ? { "aria-label": title } : {}) } : {})}
                className={cn(
                  reading && "outline-none",
                  "min-h-0 flex-1 overflow-y-auto overscroll-contain scrollbar-quiet",
                  !picture && "px-20 pt-4",
                  footer || footerStart ? "pb-6 coarse:pb-12" : "pb-20",
                  fades && "scroll-more",
                )}
                style={{ ["--k-plate-end" as string]: footer || footerStart ? "6px" : "20px" }}
              >
                {picture && (
                  <>
                    <div className="relative">
                      <img
                        key={picture.src}
                        src={picture.src}
                        alt={picture.alt}
                        decoding="sync"
                        draggable={false}
                        style={{ aspectRatio: "16 / 9" }}
                        className="block w-full object-cover"
                      />
                      {/* On the picture, whatever its colors, and gone with it once the text is scrolled. */}
                      {!inline && (
                        <div
                          data-layer-handle=""
                          className="absolute inset-x-0 top-0 h-44 foot:phone-layer-grip"
                          style={{ ["--k-fill-3" as string]: "color-mix(in oklab, white 75%, transparent)" }}
                        />
                      )}
                    </div>
                    <Title className="px-20 pt-20 pb-8 text-title font-semibold text-fg text-balance wrap-anywhere">{title}</Title>
                    {description && <Description className="px-20 pb-8 text-body text-fg-secondary text-pretty wrap-anywhere">{description}</Description>}
                  </>
                )}
                <GutterContent>
                  <RaisedContent dialog>{picture ? <div className="px-20">{children}</div> : children}</RaisedContent>
                </GutterContent>
              </div>
            )}
            {(footer || footerStart) && (
              <div
                data-dialog-footer=""
                className={cn("dialog-actions px-20 pb-20 transition-control", children ? "pt-14 coarse:pt-8" : "pt-4", under && "hairline-t-strong")}
              >
                {footerStart && (
                  <div
                    hidden={!slots.footerStart}
                    {...(ownFooter ? {} : { "data-foot-start": "" })}
                    className={ownFooter ? "mr-auto flex max-w-full items-center justify-center gap-8" : "contents"}
                  >
                    {footerStart}
                  </div>
                )}
                {refusal(refused, !!footerStart)}
                {footer}
              </div>
            )}
          </div>
        </DialogPage>
      </QuietTitle>
    </DialogBusy>
  );
}

/** Focuses what a dialog opens on, without scrolling to it: a low window would open below the lines a person has to read first. */
function focusFirstControl(): boolean {
  // By its frame: a toast is a dialog too, and may lie behind this one in the page.
  const frame = [...document.querySelectorAll<HTMLElement>("[data-dialog-frame]")].pop();
  const open = frame?.closest<HTMLElement>("[role=dialog]");
  const first = (frame && initialDialogControl(frame)) ?? open;
  if (!first) return true;
  // Its content took the focus itself; Base UI's default, the first button, would take it away again.
  if (open?.contains(document.activeElement)) return false;
  moveFocus(first, { preventScroll: true });
  if (frame) placed.set(frame, first);
  return false;
}

// Dialog.Close around a Cancel button is a choice to leave, and the question's answer closes through the actions; the close
// circle, Escape and a press outside can be a slip.
function choseToLeave(details: BaseDialog.Root.ChangeEventDetails): boolean {
  const { reason, event } = details;
  return reason === "imperative-action" || (reason === "close-press" && !(event.target instanceof Element && event.target.closest("[data-dialog-close]")));
}

const Root = forwardRef<HTMLDivElement, DialogProps>(function Dialog(props, ref) {
  const { open, defaultOpen, onOpenChange, trigger, size = "md", inline, busy, persistent, unsaved } = props;
  const [asking, setAsking] = useState(false);
  const actions = useRef<BaseDialog.Root.Actions | null>(null);
  const shown = useArrives(open);
  const focus = useRestoreFocus(open, focusFirstControl);
  const container = usePortalContainer();
  const overSheet = use(OverNonModalSheet);
  const settled = useScopedDialog(inline ? false : open);
  const layer = usePhoneLayer<HTMLDivElement>();
  const look = useLastLook();
  const popupRef = useMemo(() => mergeRefs(layer.ref, ref, look), [layer.ref, ref, look]);
  if (inline) return <DialogFrame {...props} rootRef={ref} />;
  return (
    <BaseDialog.Root
      actionsRef={actions}
      {...(shown !== undefined ? { open: shown } : {})}
      {...(defaultOpen !== undefined ? { defaultOpen } : {})}
      onOpenChange={(o: boolean, details: BaseDialog.Root.ChangeEventDetails) => {
        if (!o && busy) return details.cancel();
        if (!o && unsaved && !choseToLeave(details)) {
          details.cancel();
          return setAsking(true);
        }
        onOpenChange?.(o);
      }}
      onOpenChangeComplete={settled}
      {...(persistent ? { disablePointerDismissal: true } : {})}
    >
      {trigger && <BaseDialog.Trigger render={trigger} />}
      <BaseDialog.Portal container={container}>
        <BaseDialog.Backdrop data-backdrop="" className={BACKDROP} forceRender={overSheet} />
        <BaseDialog.Viewport className={DIALOG_VIEWPORT} onMouseDown={keepFocusOnBackdrop}>
          <BaseDialog.Popup
            ref={popupRef}
            data-phone-layer=""
            initialFocus={focus.initialFocus}
            finalFocus={focus.finalFocus}
            className={cn(DIALOG_POPUP, KAESO_DIALOG_VARIANTS.size[size].classes)}
          >
            <InsetContent inset={false}>
              <OverNonModalSheet value={false}>
                <DialogFrame {...props} />
              </OverNonModalSheet>
            </InsetContent>
          </BaseDialog.Popup>
        </BaseDialog.Viewport>
      </BaseDialog.Portal>
      {unsaved && <AlertDialog open={asking} onOpenChange={setAsking} tone="leave" {...unsaved} onConfirm={() => actions.current?.close()} />}
    </BaseDialog.Root>
  );
});
Root.displayName = "Dialog";

function Close({ children }: { children: ReactElement<{ disabled?: boolean | undefined }> }) {
  const busy = use(DialogBusy);
  return <BaseDialog.Close render={busy ? cloneElement(children, { disabled: true }) : children} />;
}
Close.displayName = "Dialog.Close";

export const Dialog = Object.assign(Root, { Close });

export const KAESO_ALERT_DIALOG_VARIANTS = {
  tone: {
    danger: { classes: "", description: "Destructive: a danger confirm, with the focus on Cancel (default)" },
    warning: { classes: "", description: "Risky but reversible: a primary confirm, with the focus on Cancel" },
    leave: { classes: "", description: "Leaving would lose what was entered: staying is the main button and has the focus" },
    info: { classes: "", description: "A neutral confirmation: a primary confirm, with the focus on it" },
  },
} as const;
export const KAESO_ALERT_DIALOG_DEFAULT_VARIANTS = { tone: "danger" } as const;

export interface AlertDialogProps {
  open?: boolean | undefined;
  defaultOpen?: boolean | undefined;
  onOpenChange?: ((open: boolean) => void) | undefined;
  trigger?: ReactElement | undefined;
  title: ReactNode;
  description: ReactNode;
  confirmLabel: string;
  cancelLabel?: string | undefined;
  onConfirm: () => void | Promise<unknown>;
  tone?: keyof typeof KAESO_ALERT_DIALOG_VARIANTS.tone | undefined;
  confirmText?: string | undefined;
  loading?: boolean | undefined;
  inline?: boolean | undefined;
}

function AlertFrame({
  title,
  description,
  confirmLabel,
  cancelLabel: cancelProp,
  onConfirm,
  tone = "danger",
  confirmText,
  loading,
  inline,
  close,
  busy,
  setBusy,
  rootRef,
  confirmRef,
  cancelRef,
  fieldRef,
}: AlertDialogProps & {
  close: () => void;
  busy: boolean;
  setBusy: (busy: boolean) => void;
  rootRef?: Ref<HTMLDivElement> | undefined;
  confirmRef?: Ref<HTMLButtonElement> | undefined;
  cancelRef?: Ref<HTMLButtonElement> | undefined;
  fieldRef?: Ref<HTMLInputElement> | undefined;
}) {
  const [typed, setTyped] = useState("");
  const pending = useRef(false);
  const t = useUiText();
  const [box, boxRef] = useBox(inline);
  const frameRef = useMemo(() => mergeRefs(boxRef, rootRef), [boxRef, rootRef]);
  const { ref, under, check } = useScrolledUnder<HTMLDivElement>();
  useResizeMotion(box, check, inline ? undefined : "");
  const cancelLabel = cancelProp ?? t("alertDialog.cancel", "Cancel");
  const [typeBefore, typeAfter = ""] = t("alertDialog.typeToConfirm", "Type {text} to confirm").split("{text}");
  const Title = inline ? "h2" : BaseAlertDialog.Title;
  const Description = inline ? "p" : BaseAlertDialog.Description;
  const working = busy || !!loading;
  const ok = !confirmText || typedMatches(typed, confirmText);
  const [refused, refuse] = useRefused(ok ? null : t("alertDialog.typeExactly", "Enter it exactly as shown, capitals too"));
  const confirm = async () => {
    if (working || pending.current || refuse()) return;
    const r = onConfirm();
    if (!(r instanceof Promise)) return close();
    pending.current = true;
    setBusy(true);
    const done = await r.then(
      () => true,
      () => false,
    );
    pending.current = false;
    setBusy(false);
    if (done) close();
  };
  const cancelButton = (
    <Button key="cancel" ref={cancelRef} disabled={working} variant={tone === "leave" ? "primary" : "secondary"}>
      {cancelLabel}
    </Button>
  );
  const cancel = inline ? cancelButton : <BaseAlertDialog.Close key="cancel" render={cancelButton} />;
  const sure = (
    <Button
      key="confirm"
      ref={confirmRef}
      variant={tone === "danger" ? "danger" : tone === "leave" ? "secondary" : "primary"}
      onClick={confirm}
      disabled={!ok}
      disabledReason={ok ? undefined : [typeBefore, confirmText, typeAfter].join("")}
      loading={working}
    >
      {confirmLabel}
    </Button>
  );
  return (
    <div
      ref={frameRef}
      className={cn(
        "@container flex min-h-0 w-400 flex-col",
        inline ? "max-w-full rounded-dialog layer-tone bg-raised shadow-dialog" : "foot:w-full max-w-full flex-1 self-center",
      )}
      onKeyDown={(e) => {
        if (e.key !== "Enter" || isComposing(e)) return;
        // The key that opened the question, held a moment too long, is no answer to it.
        if (e.repeat) e.preventDefault();
        else if (e.target instanceof HTMLInputElement) void confirm();
      }}
    >
      {!inline && <div data-layer-handle="" className="absolute inset-x-0 top-0 h-24 foot:phone-layer-grip" />}
      <div
        ref={ref}
        data-dialog-body=""
        className="flex min-h-0 flex-col gap-20 overflow-y-auto overscroll-contain px-20 pt-20 pb-6 scrollbar-quiet coarse:pb-12"
      >
        <div className="flex flex-col gap-4">
          <Title className="text-title-sm font-semibold text-fg text-balance wrap-anywhere">{title}</Title>
          <Description className="text-body text-fg-secondary text-pretty wrap-anywhere">{description}</Description>
        </div>
        {confirmText && (
          <div>
            <Input
              ref={fieldRef}
              label={
                <span className="font-regular">
                  {typeBefore}
                  <span className="font-medium select-all wrap-anywhere">{confirmText}</span>
                  {typeAfter}
                </span>
              }
              value={typed}
              onChange={(e) => !working && setTyped(e.target.value)}
              autoComplete="off"
              autoCapitalize="none"
              autoCorrect="off"
              spellCheck={false}
            />
            {refused && <div className="pt-8">{refusal(refused, true)}</div>}
          </div>
        )}
      </div>
      <div
        data-dialog-footer=""
        data-answers=""
        className={cn("dialog-actions px-20 pt-14 pb-20 transition-control coarse:pt-8", under && "hairline-t-strong")}
      >
        {tone === "leave" ? [sure, cancel] : [cancel, sure]}
      </div>
    </div>
  );
}

export const AlertDialog = forwardRef<HTMLDivElement, AlertDialogProps>(function AlertDialog(props, ref) {
  const { open, defaultOpen, onOpenChange, trigger, inline } = props;
  const [inner, setInner] = useState(defaultOpen ?? false);
  const isOpen = open ?? inner;
  const setOpen = (o: boolean) => {
    if (open === undefined) setInner(o);
    onOpenChange?.(o);
  };
  const shown = useArrives(isOpen);
  const [busy, setBusy] = useState(false);
  const confirmRef = useRef<HTMLButtonElement>(null);
  const cancelRef = useRef<HTMLButtonElement>(null);
  const fieldRef = useRef<HTMLInputElement>(null);
  const focus = useRestoreFocus(isOpen, () => {
    const first = props.confirmText ? !isTouch() && props.tone !== "leave" && fieldRef : props.tone === "info" && confirmRef;
    // Without scrolling to it: in a low window the question itself would be out of sight.
    const control = (first || cancelRef).current;
    moveFocus(control, { preventScroll: true });
    return document.activeElement !== control;
  });
  const container = usePortalContainer();
  const overSheet = use(OverNonModalSheet);
  const settled = useScopedDialog(inline ? false : isOpen);
  const layer = usePhoneLayer<HTMLDivElement>();
  const look = useLastLook();
  const popupRef = useMemo(() => mergeRefs(layer.ref, ref, look), [layer.ref, ref, look]);
  if (inline) return <AlertFrame {...props} close={() => undefined} busy={busy} setBusy={setBusy} rootRef={ref} />;
  return (
    <BaseAlertDialog.Root
      open={shown}
      onOpenChange={(o: boolean, details: BaseAlertDialog.Root.ChangeEventDetails) => {
        if (!o && (busy || props.loading)) return details.cancel();
        setOpen(o);
      }}
      onOpenChangeComplete={settled}
    >
      {trigger && <BaseAlertDialog.Trigger render={trigger} />}
      <BaseAlertDialog.Portal container={container}>
        <BaseAlertDialog.Backdrop data-backdrop="" className={BACKDROP} forceRender={overSheet} />
        <BaseAlertDialog.Viewport className={DIALOG_VIEWPORT} onMouseDown={keepFocusOnBackdrop}>
          <BaseAlertDialog.Popup
            ref={popupRef}
            data-phone-layer=""
            initialFocus={focus.initialFocus}
            finalFocus={focus.finalFocus}
            className={cn(DIALOG_POPUP, "w-400")}
          >
            <InsetContent inset={false}>
              <AlertFrame
                {...props}
                close={() => setOpen(false)}
                busy={busy}
                setBusy={setBusy}
                confirmRef={confirmRef}
                cancelRef={cancelRef}
                fieldRef={fieldRef}
              />
            </InsetContent>
          </BaseAlertDialog.Popup>
        </BaseAlertDialog.Viewport>
      </BaseAlertDialog.Portal>
    </BaseAlertDialog.Root>
  );
});
AlertDialog.displayName = "AlertDialog";
