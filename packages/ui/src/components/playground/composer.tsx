import {
  forwardRef,
  useCallback,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
  type ClipboardEvent,
  type DragEvent,
  type FormEvent,
  type KeyboardEvent,
  type MouseEvent,
  type ReactNode,
} from "react";
import { useUiText } from "../../i18n/context.js";
import { cn } from "../../utils/cn.js";
import { holdDefault } from "../../utils/held-default.js";

import { nextFrame, observeResize } from "../../utils/observe-resize.js";
import { useControllable } from "../../utils/use-controllable.js";
import { scrollEdges } from "../../hooks/scroll-edges.js";
import { markFadeY } from "../../hooks/use-scroll-fade.js";
import { useCoarsePointer } from "../../hooks/use-coarse-pointer.js";
import { icons } from "../../icons/vocabulary.js";
import { Button } from "../button/button.js";
import { Icon } from "../icon/icon.js";
import { Attachments, type Attachment } from "./attachments.js";

export const KAESO_COMPOSER_VARIANTS = {
  size: {
    md: {
      classes: "rounded-field",
      description: "Text 14/20 starting two lines tall, with room around the buttons (default)",
    },
    sm: { classes: "rounded-field", description: "The same box starting one line tall: a chat's prompt box, a follow-up field under a thread" },
  },
} as const;
export const KAESO_COMPOSER_DEFAULT_VARIANTS = { size: "md" } as const;

export interface ComposerProps {
  value?: string | undefined;
  defaultValue?: string | undefined;
  onValueChange?: ((value: string) => void) | undefined;
  onSubmit?: ((value: string) => void) | undefined;
  submitOn?: "enter" | "mod-enter" | undefined;
  onStop?: (() => void) | undefined;
  streaming?: boolean | undefined;
  loading?: boolean | undefined;
  disabled?: boolean | undefined;
  disabledReason?: string | undefined;
  clearOnSubmit?: boolean | undefined;
  placeholder?: string | undefined;
  "aria-label"?: string | undefined;
  maxRows?: number | undefined;
  size?: keyof typeof KAESO_COMPOSER_VARIANTS.size | undefined;
  actions?: ReactNode | undefined;
  submitLabel?: string | undefined;
  stopLabel?: string | undefined;
  autoFocus?: boolean | undefined;
  name?: string | undefined;
  attachments?: readonly Attachment[] | undefined;
  onAttach?: ((files: File[]) => void) | undefined;
  onRemoveAttachment?: ((id: string) => void) | undefined;
  accept?: string | undefined;
  attachLabel?: string | undefined;
  dropAnywhere?: boolean | undefined;
  "data-force"?: string | undefined;
  className?: string | undefined;
}

const NO_FILES: readonly Attachment[] = [];
const files = (list: FileList | null | undefined): File[] => (list ? Array.from(list) : []);
type FileDrag = DragEvent<HTMLFormElement> | globalThis.DragEvent;
const carriesFiles = (e: FileDrag) => Array.from(e.dataTransfer?.types ?? []).includes("Files");

export const Composer = forwardRef<HTMLTextAreaElement, ComposerProps>(function Composer(
  {
    value,
    defaultValue = "",
    onValueChange,
    onSubmit,
    onStop,
    submitOn = "enter",
    streaming = false,
    loading = false,
    disabled = false,
    disabledReason,
    clearOnSubmit = true,
    placeholder: placeholderProp,
    "aria-label": ariaLabelProp,
    maxRows = 10,
    size = "md",
    actions,
    submitLabel: submitLabelProp,
    stopLabel: stopLabelProp,
    autoFocus,
    name,
    attachments = NO_FILES,
    onAttach,
    onRemoveAttachment,
    accept,
    attachLabel: attachLabelProp,
    dropAnywhere = false,
    "data-force": force,
    className,
  },
  ref,
) {
  const t = useUiText();
  const reason = disabled ? disabledReason : undefined;
  const placeholder = reason ?? placeholderProp ?? t("composer.placeholder", "Write a prompt");
  const ariaLabel = ariaLabelProp ?? t("composer.prompt", "Prompt");
  const submitLabel = submitLabelProp ?? t("composer.send", "Send");
  const stopLabel = stopLabelProp ?? t("composer.stop", "Stop");
  const attachLabel = attachLabelProp ?? t("composer.attach", "Attach files");
  const [text, setText] = useControllable(value, defaultValue, onValueChange);
  const picker = useRef<HTMLInputElement | null>(null);
  const [dropping, setDropping] = useState(false);
  const attaching = !!onAttach && !disabled;
  const over = attaching && (dropping || force === "drop");
  const waitHint = useId();
  const stopToSend = t("composer.stopToSend", "Stop the response to send this");

  const box = useRef<HTMLTextAreaElement | null>(null);
  const grow = useCallback(() => {
    const el = box.current;
    if (!el) return;
    const { lineHeight, paddingTop, paddingBottom } = getComputedStyle(el);
    el.style.height = "auto";
    // Hidden, such as in a closed tab, it measures nothing; its rows hold until it shows.
    if (el.scrollHeight)
      el.style.height = `${Math.min(el.scrollHeight, maxRows * parseFloat(lineHeight) + parseFloat(paddingTop) + parseFloat(paddingBottom))}px`;
    markFadeY(el);
  }, [maxRows]);
  useLayoutEffect(grow, [grow, text]);
  useLayoutEffect(() => (box.current ? holdDefault(box.current, () => nextFrame(grow)) : undefined), [grow]);
  // Another width breaks the lines anew.
  useEffect(() => (box.current ? observeResize([box.current], grow) : undefined), [grow]);

  const empty = text.trim() === "" && attachments.length === 0;
  const canSend = !disabled && !streaming && !loading && !empty;
  const [refused, setRefused] = useState(false);
  if (refused && (!streaming || empty)) setRefused(false);
  const send = () => {
    if (streaming && !empty) setRefused(true);
    if (!canSend) return;
    onSubmit?.(text);
    if (clearOnSubmit && value === undefined) setText("");
  };
  const coarse = useCoarsePointer();
  const enterSends = submitOn === "enter" && !coarse;
  const onKeyDown = (e: KeyboardEvent<HTMLTextAreaElement>) => {
    if (e.key !== "Enter") return;
    if (e.nativeEvent.isComposing || e.keyCode === 229) return;
    const mod = e.metaKey || e.ctrlKey;
    if (!mod && (!enterSends || e.shiftKey || e.altKey)) return;
    e.preventDefault();
    send();
  };
  const onFormSubmit = (e: FormEvent<HTMLFormElement>) => {
    e.preventDefault();
    send();
  };
  const onPaste = (e: ClipboardEvent<HTMLTextAreaElement>) => {
    const pasted = files(e.clipboardData?.files);
    if (!attaching || pasted.length === 0) return;
    if (!e.clipboardData.getData("text/plain")) e.preventDefault();
    onAttach?.(pasted);
  };
  // A box that takes no files refuses them: left to itself, the browser would open the file in the page's place.
  const drop = {
    onDragEnter: (e: FileDrag) => {
      if (carriesFiles(e)) setDropping(attaching);
    },
    onDragOver: (e: FileDrag) => {
      if (!carriesFiles(e)) return;
      e.preventDefault();
      if (e.dataTransfer) e.dataTransfer.dropEffect = attaching ? "copy" : "none";
      setDropping(attaching);
    },
    onDragLeave: (e: FileDrag) => {
      if (!(e.currentTarget as Node | null)?.contains(e.relatedTarget as Node | null)) setDropping(false);
    },
    onDrop: (e: FileDrag) => {
      setDropping(false);
      const dropped = files(e.dataTransfer?.files);
      if (dropped.length === 0) return;
      e.preventDefault();
      if (attaching) onAttach(dropped);
    },
  };
  const onPage = useRef(drop);
  useLayoutEffect(() => {
    onPage.current = drop;
  });
  useEffect(() => {
    if (!dropAnywhere) return;
    const heard = [
      ["dragenter", (e: globalThis.DragEvent) => onPage.current.onDragEnter(e)],
      ["dragover", (e: globalThis.DragEvent) => onPage.current.onDragOver(e)],
      ["dragleave", (e: globalThis.DragEvent) => onPage.current.onDragLeave(e)],
      // Something on the page that takes files itself has said so by now.
      ["drop", (e: globalThis.DragEvent) => (e.defaultPrevented ? setDropping(false) : onPage.current.onDrop(e))],
    ] as const;
    for (const [kind, hear] of heard) document.addEventListener(kind, hear);
    return () => {
      for (const [kind, hear] of heard) document.removeEventListener(kind, hear);
    };
  }, [dropAnywhere]);
  // The box's own buttons leave the cursor in the text, so one writes on after Send or a file.
  const keepCursor = (e: MouseEvent) => {
    if (!coarse && box.current && document.activeElement === box.current) e.preventDefault();
  };

  const waiting = useRef<HTMLDivElement | null>(null);
  const waitingRef = useCallback((el: HTMLDivElement | null) => {
    waiting.current = el;
    return scrollEdges(el);
  }, []);
  const known = useRef(attachments);
  const [added, setAdded] = useState("");
  useEffect(() => {
    const before = new Set(known.current.map((a) => a.id));
    const names = attachments.filter((a) => !before.has(a.id)).map((a) => a.name);
    known.current = attachments;
    if (attachments.length === 0) setAdded("");
    if (names.length === 0) return;
    setAdded(names.join(", "));
    waiting.current?.scrollTo?.({ top: waiting.current.scrollHeight });
  }, [attachments]);

  return (
    <form
      onSubmit={onFormSubmit}
      onMouseDown={(e) => {
        if (disabled || e.button !== 0 || !e.currentTarget.contains(e.target as Node)) return;
        const control = (e.target as Element).closest("textarea, button, a, input, select, label, [role]:not([role=status]), [tabindex]");
        if (control && e.currentTarget.contains(control)) return;
        e.preventDefault();
        box.current?.focus();
      }}
      {...(dropAnywhere ? {} : drop)}
      {...(force ? { "data-force": force } : {})}
      {...(disabled ? { "data-disabled": "" } : {})}
      {...(over ? { "data-drop": "" } : {})}
      className={cn(
        "relative flex min-w-0 cursor-text flex-col material-composer transition-control",
        KAESO_COMPOSER_VARIANTS.size[size].classes,
        disabled && "cursor-not-allowed",
        className,
      )}
    >
      {attachments.length > 0 && (
        <div ref={waitingRef} onMouseDown={keepCursor} className="max-h-180 overflow-y-auto px-16 pt-16 scrollbar-quiet scroll-fade-y">
          <Attachments items={attachments} onRemove={disabled ? undefined : onRemoveAttachment} className={cn(disabled && "opacity-40")} />
        </div>
      )}
      <textarea
        ref={(el) => {
          box.current = el;
          if (typeof ref === "function") ref(el);
          else if (ref) ref.current = el;
        }}
        rows={size === "sm" ? 1 : 2}
        value={text}
        onChange={(e) => setText(e.target.value)}
        onKeyDown={onKeyDown}
        onPaste={onPaste}
        onScroll={(e) => markFadeY(e.currentTarget)}
        disabled={disabled}
        placeholder={placeholder}
        aria-label={ariaLabel}
        {...(streaming && !empty ? { "aria-describedby": waitHint } : reason ? { "aria-description": reason } : {})}
        aria-keyshortcuts={enterSends ? "Enter Meta+Enter Control+Enter" : "Meta+Enter Control+Enter"}
        {...(enterSends ? { enterKeyHint: "send" as const } : {})}
        autoFocus={autoFocus}
        {...(name ? { name } : {})}
        className={cn(
          "block w-full min-w-0 resize-none bg-transparent px-16 pt-12 pb-4 text-body text-fg outline-none scrollbar-quiet scroll-fade-y placeholder:text-fg-tertiary disabled:cursor-not-allowed disabled:text-fg-disabled",
          !reason && "disabled:placeholder:text-fg-disabled",
        )}
      />
      {streaming && !empty && (
        <span id={waitHint} className="sr-only">
          {stopToSend}
        </span>
      )}
      <span role="status" className="sr-only">
        {added && t("composer.attached", "Attached: {names}", { names: added })}
      </span>
      <div className="flex min-w-0 items-center gap-8 p-8 pt-4 controls-on-fill">
        <div className="flex min-w-0 items-center gap-4 coarse:gap-12">
          {onAttach && (
            <>
              <Button
                type="button"
                size="sm"
                variant="ghost"
                icon={icons.attach}
                aria-label={attachLabel}
                disabled={disabled}
                onMouseDown={keepCursor}
                onClick={() => picker.current?.click()}
              />
              <input
                ref={picker}
                type="file"
                multiple
                hidden
                tabIndex={-1}
                {...(accept ? { accept } : {})}
                onChange={(e) => {
                  const picked = files(e.currentTarget.files);
                  e.currentTarget.value = "";
                  if (picked.length) onAttach?.(picked);
                }}
              />
            </>
          )}
          {actions}
        </div>
        <span role="status" className="min-w-0 flex-1 truncate text-end text-small text-fg-secondary">
          {refused && stopToSend}
        </span>
        {streaming ? (
          <Button
            type="button"
            size="sm"
            variant="secondary"
            icon={icons.stop}
            aria-label={stopLabel}
            onMouseDown={keepCursor}
            onClick={() => onStop?.()}
            disabled={disabled}
          />
        ) : (
          <Button
            type="submit"
            size="sm"
            variant="primary"
            icon={icons.send}
            aria-label={submitLabel}
            onMouseDown={keepCursor}
            loading={loading}
            disabled={!canSend && !loading}
            disabledReason={reason ?? (disabled ? undefined : t("composer.nothing", "Nothing to send yet"))}
          />
        )}
      </div>
      {over && (
        <div className="pointer-events-none absolute inset-2 flex items-center justify-center gap-8 rounded-field bg-raised text-body font-medium text-fg">
          <Icon icon={icons.attach} />
          {attachLabel}
        </div>
      )}
    </form>
  );
});
Composer.displayName = "Composer";
