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
import { pageSlot, usePages } from "./pages.js";
import { DIALOG_ANSWERS, refusal, useRefused } from "./foot.js";
import { isTouch, useNoKeyboardYet } from "../../utils/keyboard-field.js";
import { useResizeMotion } from "../../utils/resize-motion.js";
import { mergeRefs } from "../../utils/merge-refs.js";
import { moveFocus } from "../../utils/move-focus.js";
import { useArrives } from "../../hooks/use-arrives.js";
import { useLastLook } from "../../utils/last-look.js";
import { usePhoneLayer } from "../../utils/phone-layer.js";

export const KAESO_DIALOG_VARIANTS = {
  size: {
    sm: { classes: "w-440", description: "440px: confirmations, short forms" },
    md: { classes: "w-560", description: "560px: forms (default)" },
    lg: { classes: "w-720", description: "720px: two columns, previews" },
  },
  anchor: {
    center: { classes: "dialog-middle", description: "The middle of the window (default)" },
    top: { classes: "dialog-middle dialog-line", description: "Its head a sixth down the window. The next minor release removes it" },
  },
  tone: {
    default: { classes: "", description: "The button that `submitLabel` names is primary (default)" },
    danger: { classes: "", description: "It is a danger button, for what stops or removes something" },
  },
} as const;
export const KAESO_DIALOG_DEFAULT_VARIANTS = { size: "md", anchor: "center", tone: "default" } as const;

const BACKDROP = "fixed inset-0 z-50 bg-overlay backdrop-motion away";
const DIALOG_VIEWPORT = "foot:phone-dialog-room fixed inset-0 z-50 flex flex-col items-center px-16";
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
  busy?: boolean | undefined;
  size?: keyof typeof KAESO_DIALOG_VARIANTS.size | undefined;
  /** @deprecated The next minor release removes it; leave it out, every dialog stands in the middle of the window. */
  anchor?: keyof typeof KAESO_DIALOG_VARIANTS.anchor | undefined;
  children?: ReactNode | undefined;
  toolbar?: ReactNode | undefined;
  footer?: ReactNode | undefined;
  footerStart?: ReactNode | undefined;
  onSubmit?: (() => void) | undefined;
  hideClose?: boolean | undefined;
  /** @deprecated The next minor release removes it with LayerDialog; a StepDialog has its way back at the foot. */
  headerStart?: ReactNode | undefined;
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
  children,
  toolbar,
  footer: ownFooter,
  footerStart,
  submitLabel,
  blockedReason,
  tone,
  onSubmit,
  hideClose,
  headerStart,
  size = "md",
  anchor = KAESO_DIALOG_DEFAULT_VARIANTS.anchor,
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
  useResizeMotion(box, check, inline || anchor === "top" ? undefined : page);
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
              "@container flex min-h-0 flex-col",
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
              {headerStart && (
                <span data-dialog-start="" className="-ms-8 -me-8 -my-4 flex h-32 min-w-0 items-center">
                  {headerStart}
                </span>
              )}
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
            {children && (
              <div
                ref={ref}
                data-dialog-body=""
                className={cn(
                  "min-h-0 flex-1 overflow-y-auto overscroll-contain px-20 pt-4 scrollbar-quiet",
                  footer || footerStart ? "pb-6 coarse:pb-12" : "pb-20",
                  fades && "scroll-more",
                )}
                style={{ ["--k-plate-end" as string]: footer || footerStart ? "6px" : "20px" }}
              >
                <GutterContent>
                  <RaisedContent dialog>{children}</RaisedContent>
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
  const { open, defaultOpen, onOpenChange, trigger, size = "md", anchor = KAESO_DIALOG_DEFAULT_VARIANTS.anchor, inline, busy, persistent, unsaved } = props;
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
        <BaseDialog.Viewport className={cn(DIALOG_VIEWPORT, KAESO_DIALOG_VARIANTS.anchor[anchor].classes)} onMouseDown={keepFocusOnBackdrop}>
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
}: AlertDialogProps & {
  close: () => void;
  busy: boolean;
  setBusy: (busy: boolean) => void;
  rootRef?: Ref<HTMLDivElement> | undefined;
  confirmRef?: Ref<HTMLButtonElement> | undefined;
  cancelRef?: Ref<HTMLButtonElement> | undefined;
}) {
  const [typed, setTyped] = useState("");
  const pending = useRef(false);
  const t = useUiText();
  const [box, boxRef] = useBox(inline);
  const frameRef = useMemo(() => mergeRefs(boxRef, rootRef), [boxRef, rootRef]);
  useResizeMotion(box, undefined, inline ? undefined : "");
  const cancelLabel = cancelProp ?? t("alertDialog.cancel", "Cancel");
  const [typeBefore, typeAfter = ""] = t("alertDialog.typeToConfirm", "Type {text} to confirm").split("{text}");
  const Title = inline ? "h2" : BaseAlertDialog.Title;
  const Description = inline ? "p" : BaseAlertDialog.Description;
  const ok = !confirmText || typed === confirmText;
  const confirm = async () => {
    if (!ok || loading || pending.current) return;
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
    <Button key="cancel" ref={cancelRef} disabled={busy || !!loading} variant={tone === "leave" ? "primary" : "secondary"}>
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
      loading={busy || loading}
    >
      {confirmLabel}
    </Button>
  );
  return (
    <div
      ref={frameRef}
      className={cn(
        "@container flex min-h-0 w-400 flex-col",
        inline ? "rounded-dialog layer-tone bg-raised shadow-dialog" : "foot:w-full max-w-full flex-1 self-center",
      )}
    >
      {!inline && <div data-layer-handle="" className="absolute inset-x-0 top-0 h-24 foot:phone-layer-grip" />}
      <div data-dialog-body="" className="flex min-h-0 flex-col gap-20 overflow-y-auto overscroll-contain px-20 pt-20 pb-6 scrollbar-quiet coarse:pb-12">
        <div className="flex flex-col gap-4">
          <Title className="text-title-sm font-semibold text-fg text-balance wrap-anywhere">{title}</Title>
          <Description className="text-body text-fg-secondary text-pretty wrap-anywhere">{description}</Description>
        </div>
        {confirmText && (
          <Input
            label={
              <span className="font-regular">
                {typeBefore}
                <span className="mono font-medium select-all">{confirmText}</span>
                {typeAfter}
              </span>
            }
            value={typed}
            onChange={(e) => setTyped(e.target.value)}
            autoComplete="off"
            spellCheck={false}
            onKeyDown={(e) => {
              if (e.key === "Enter" && !isComposing(e)) void confirm();
            }}
          />
        )}
      </div>
      <div data-dialog-footer="" data-answers="" className="dialog-actions px-20 pt-14 pb-20 coarse:pt-8">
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
  const focus = useRestoreFocus(
    isOpen,
    () =>
      (props.tone === "info" && !props.confirmText && confirmRef.current) ||
      ((props.tone === "leave" || (props.confirmText && isTouch())) && cancelRef.current) ||
      true,
  );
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
        <BaseAlertDialog.Viewport className={cn(DIALOG_VIEWPORT, KAESO_DIALOG_VARIANTS.anchor.center.classes)} onMouseDown={keepFocusOnBackdrop}>
          <BaseAlertDialog.Popup
            ref={popupRef}
            data-phone-layer=""
            initialFocus={focus.initialFocus}
            finalFocus={focus.finalFocus}
            className={cn(DIALOG_POPUP, "w-400")}
          >
            <InsetContent inset={false}>
              <AlertFrame {...props} close={() => setOpen(false)} busy={busy} setBusy={setBusy} confirmRef={confirmRef} cancelRef={cancelRef} />
            </InsetContent>
          </BaseAlertDialog.Popup>
        </BaseAlertDialog.Viewport>
      </BaseAlertDialog.Portal>
    </BaseAlertDialog.Root>
  );
});
AlertDialog.displayName = "AlertDialog";

export const KAESO_LAYER_DIALOG_VARIANTS = KAESO_DIALOG_VARIANTS;
export const KAESO_LAYER_DIALOG_DEFAULT_VARIANTS = { size: "md", anchor: "center" } as const;

export interface DialogLayer {
  title: ReactNode;
  description?: ReactNode | undefined;
  toolbar?: ReactNode | undefined;
  content: ReactNode;
  footer?: ReactNode | undefined;
  footerStart?: ReactNode | undefined;
}

export interface LayerDialogProps extends Omit<
  DialogProps,
  "title" | "description" | "children" | "toolbar" | "footer" | "footerStart" | "headerStart" | "submitLabel" | "blockedReason" | "tone"
> {
  layers: DialogLayer[];
  layer?: number | undefined;
  onLayerChange?: ((layer: number) => void) | undefined;
}

/** @deprecated The next minor release removes it: a StepDialog with `step` and without `counted` leads from a list to what was chosen. */
export const LayerDialog = forwardRef<HTMLDivElement, LayerDialogProps>(function LayerDialog(
  { layers, layer, onLayerChange, anchor = KAESO_LAYER_DIALOG_DEFAULT_VARIANTS.anchor, ...props },
  ref,
) {
  const [inner, setInner] = useState(0);
  const t = useUiText();
  const wanted = layer ?? inner;
  const index = wanted > 0 && wanted < layers.length ? wanted : 0;
  const { enter, sections, remember } = usePages(index);
  const go = (i: number) => {
    if (props.busy) return;
    if (layer === undefined) setInner(i);
    onLayerChange?.(i);
  };
  const stack = layers.slice(0, index + 1);
  const current = stack[index];
  if (!current) return null;
  const slot = (of: (l: DialogLayer) => ReactNode) =>
    pageSlot(
      stack.map((l, i) => [i, of(l)]),
      index,
      remember,
    );
  return (
    <PageSlots value={{ toolbar: !!current.toolbar, footerStart: !!current.footerStart }}>
      <DialogPage value={index}>
        <Dialog
          ref={ref}
          {...props}
          anchor={anchor}
          title={current.title}
          description={current.description}
          toolbar={slot((l) => l.toolbar)}
          footerStart={slot((l) => l.footerStart)}
          footer={current.footer ? slot((l) => l.footer) : undefined}
          headerStart={
            index > 0 ? (
              <Button
                variant="quiet"
                size="sm"
                key="back"
                data-enter="forward"
                icon={icons.chevronLeft}
                aria-label={t("dialog.back", "Back")}
                onClick={() => go(index - 1)}
                disabled={!!props.busy}
                className="animate-layer-in"
              />
            ) : null
          }
        >
          {stack.map((l, i) => (
            <div
              data-dialog-layer=""
              key={i}
              ref={(el) => {
                sections.current[i] = el;
              }}
              hidden={i !== index}
              {...(i === index && enter ? { "data-enter": enter } : {})}
              className="animate-layer-in"
              onFocus={remember(i)}
            >
              {l.content}
            </div>
          ))}
        </Dialog>
      </DialogPage>
    </PageSlots>
  );
});
LayerDialog.displayName = "LayerDialog";
