import { forwardRef, useLayoutEffect, useMemo, useRef, useState, type ClipboardEvent, type InputHTMLAttributes, type KeyboardEvent } from "react";
import { cn } from "../../utils/cn.js";
import { joinIds, useHiddenDescription } from "../../utils/hidden-description.js";
import { mergeRefs } from "../../utils/merge-refs.js";
import { useCutOff } from "../../hooks/use-cut-off.js";
import { useField } from "../field/field.js";
import { useFieldControl, type FieldWrapProps } from "../field/use-field-control.js";
import { Icon } from "../icon/icon.js";
import { icons } from "../../icons/vocabulary.js";
import { TruncatedText } from "../text/truncated.js";
import { Tooltip } from "../tooltip/tooltip.js";
import { useUiText } from "../../i18n/context.js";
import { CHIP_FIELD, CHIP_ROWS, chipClass, chipCross } from "./chip.js";

export const KAESO_TAG_INPUT_VARIANTS = {
  size: {
    sm: { classes: CHIP_FIELD.sm.field, description: "32px at one row: beside other small fields" },
    md: { classes: CHIP_FIELD.md.field, description: "36px at one row: the default" },
    xl: { classes: CHIP_FIELD.xl.field, description: "48px at one row: sign-in and setup forms" },
  },
} as const;
export const KAESO_TAG_INPUT_DEFAULT_VARIANTS = { size: "md" } as const;

type TagInputSize = keyof typeof KAESO_TAG_INPUT_VARIANTS.size;

export interface TagInputProps extends FieldWrapProps {
  value?: string[] | undefined;
  defaultValue?: string[] | undefined;
  onValueChange?: ((value: string[]) => void) | undefined;
  onInputValueChange?: ((draft: string) => void) | undefined;
  placeholder?: string | undefined;
  size?: TagInputSize | undefined;
  validate?: ((tag: string) => true | string) | undefined;
  separators?: string[] | undefined;
  disabled?: boolean | undefined;
  disabledReason?: string | undefined;
  readOnly?: boolean | undefined;
  inputMode?: InputHTMLAttributes<HTMLInputElement>["inputMode"] | undefined;
  id?: string | undefined;
  name?: string | undefined;
  className?: string | undefined;
  "aria-label"?: string | undefined;
  "data-force"?: string | undefined;
}

const SEPARATORS = [",", " ", ";"];
/** The same marks as other keyboards write them, and the space that a copied page brings. */
const ALSO: Record<string, string> = { ",": "，、", ";": "；", " ": "\u00a0\u3000" };
/** An address as mail programs copy it: "Park, Lin" <lin@example.com>. */
const NAMED = /(?:"[^"]{0,200}"\s*|[^",;<>\n]{0,200})<([^<>\s@]+@[^<>\s@]+)>/g;

function Chip({
  tag,
  size,
  message,
  fixed,
  armed,
  place,
  onEdit,
  onRemove,
}: {
  tag: string;
  size: TagInputSize;
  message: true | string;
  fixed: boolean;
  armed: boolean;
  place: number | undefined;
  onEdit: () => void;
  onRemove: () => void;
}) {
  const t = useUiText();
  const [cut, watch] = useCutOff(!fixed);
  const wrong = message !== true;
  const mark = wrong && <Icon icon={icons.error} size="xs" label={t("tag.invalid", "Not accepted")} className="text-danger-text" />;
  return (
    <span
      {...(armed ? { "data-force": "focus" } : {})}
      style={{ order: place }}
      className={cn(chipClass(size, fixed), "focus-ring-inset", !fixed && "ps-0", wrong && ["ring-invalid text-danger-text", fixed && "ps-8"])}
    >
      {fixed ? (
        <>
          {mark}
          <TruncatedText>{tag}</TruncatedText>
        </>
      ) : (
        <>
          <Tooltip content={wrong ? (cut ? `${tag} · ${message}` : message) : tag} disabled={!wrong && !cut}>
            <button
              type="button"
              tabIndex={-1}
              aria-label={t("tagInput.change", "Change {tag}", { tag })}
              onClick={onEdit}
              className={cn(
                "relative inline-flex h-full min-w-0 cursor-text items-center gap-6 rounded-pill chip-tap",
                wrong || size === "sm" ? "ps-8" : "ps-10",
              )}
            >
              {mark}
              <span ref={watch} className="min-w-0 truncate">
                {tag}
              </span>
            </button>
          </Tooltip>
          <button type="button" tabIndex={-1} aria-label={t("tagInput.remove", "Remove {tag}", { tag })} onClick={onRemove} className={chipCross(size)}>
            <Icon icon={icons.close} size="xs" />
          </button>
        </>
      )}
    </span>
  );
}

export const TagInput = forwardRef<HTMLInputElement, TagInputProps>(function TagInput(props, ref) {
  const {
    value,
    defaultValue = [],
    onValueChange,
    onInputValueChange,
    placeholder,
    size = "md",
    validate,
    separators = SEPARATORS,
    readOnly = false,
    inputMode,
    id,
    name,
    label,
    error,
    required,
    "aria-label": ariaLabel,
    "data-force": force,
  } = props;
  const field = useField();
  const t = useUiText();
  const [inner, setInner] = useState<string[]>(defaultValue);
  const [draft, setDraftState] = useState("");
  /** The tag that is being changed: what it was, the place and the room its text has meanwhile, and whether another has taken its place. */
  const [changing, setChanging] = useState<{ was: string; at: number; width: number; replaced?: boolean | undefined } | null>(null);
  const [armed, setArmed] = useState<number | null>(null);
  const [status, setStatus] = useState("");
  const frame = useRef<HTMLDivElement>(null);
  const input = useRef<HTMLInputElement | null>(null);
  const setInput = useMemo(() => mergeRefs(input, ref), [ref]);
  const finger = useRef(false);
  const caret = useRef<number | null>(null);

  // What the form has: a tag being changed stays in it until another takes its place, so nothing saved meanwhile loses it.
  const held = value ?? inner;
  const holding = !!changing && !changing.replaced && held.includes(changing.was);
  const tags = holding ? held.filter((tag) => tag !== changing.was) : held;
  const at = Math.min(changing?.at ?? tags.length, tags.length);
  const check = (tag: string) => validate?.(tag) ?? true;
  const messages = tags.map(check);
  // A wrong tag that is being corrected keeps its message until it is right, so nothing under the field moves in between.
  const corrected = changing && check(changing.was) !== true && check(draft.trim() || changing.was);
  const wrong = [armed === null ? true : messages[armed], corrected, ...messages].find((m) => typeof m === "string");
  const fieldError = error ?? (typeof wrong === "string" ? wrong : undefined);
  const fc = useFieldControl(validate ? { ...props, error: fieldError } : props);
  const { disabled, reason } = fc;
  const fixed = !!disabled || readOnly;
  const holds = useHiddenDescription(
    tags.length && !fixed
      ? t("tagInput.holds", "{count, plural, one {# entry, reached with the left arrow key} other {# entries, reached with the left arrow key}}", {
          count: tags.length,
        })
      : undefined,
  );

  useLayoutEffect(() => {
    const el = input.current;
    if (caret.current === null || !el) return;
    const end = el.value.length - caret.current;
    el.setSelectionRange(end, end);
    caret.current = null;
  });

  const set = (next: string[]) => {
    if (next.length === held.length && next.every((tag, i) => tag === held[i])) return;
    if (value === undefined) setInner(next);
    onValueChange?.(next);
  };
  const setDraft = (next: string) => {
    if (next === draft) return;
    setDraftState(next);
    onInputValueChange?.(next);
  };
  const marks = separators.map((s) => s + (ALSO[s] ?? "")).join("");
  const splitter = new RegExp(`[${marks.replace(/[\]\\^-]/g, "\\$&")}\\n\\t]+`);
  /** The tags with those of a text in the place where it was typed. */
  const withText = (raw: string) => {
    const text = raw.includes("<") ? raw.replace(NAMED, "\n$1\n") : raw;
    const all = [...new Set(text.split(splitter).flatMap((p) => p.trim() || []))];
    const fresh = all.filter((p) => !tags.includes(p));
    return { all, fresh, next: [...tags.slice(0, at), ...fresh, ...tags.slice(at)] };
  };
  const add = (raw: string, rest = "") => {
    const { all, fresh, next } = withText(raw);
    set(next);
    setChanging(rest && changing ? { ...changing, at: at + fresh.length, replaced: true } : null);
    setDraft(rest);
    if (changing && all.join() === changing.was) setStatus("");
    else if (fresh.length) setStatus(t("tagInput.added", "{count, plural, one {Added {tag}} other {Added #}}", { count: fresh.length, tag: fresh[0] ?? "" }));
    else if (all[0]) setStatus(t("tagInput.known", "{tag} is already there", { tag: all[0] }));
  };
  const write = (next: string) => {
    if (fixed) return;
    if (armed !== null) arm(null);
    const typed = next.split(splitter);
    const rest = typed.length > 1 ? (typed.at(-1) ?? "") : next;
    if (rest === next) return setDraft(next);
    if (rest) caret.current = next.length - (input.current?.selectionStart ?? next.length);
    add(next.slice(0, next.length - rest.length), rest);
  };
  const remove = (index: number) => {
    const tag = tags[index];
    if (tag === undefined) return;
    set(held.filter((other) => other !== tag));
    if (changing && index < at) setChanging({ ...changing, at: at - 1 });
    setArmed(null);
    setStatus(t("tagInput.removed", "Removed {tag}", { tag }));
  };
  const arm = (index: number | null) => {
    setArmed(index);
    const tag = index === null ? undefined : tags[index];
    setStatus(tag === undefined ? "" : t("tagInput.selected", "{tag} selected. Press Enter to change it or Backspace to remove it.", { tag }));
  };
  /** A tag becomes text again in its own place; what was being typed becomes a tag first. */
  const edit = (index: number) => {
    const was = tags[index];
    if (was === undefined) return;
    const { next } = withText(draft);
    set(next);
    setChanging({ was, at: next.indexOf(was), width: frame.current?.children[index]?.clientWidth ?? 0 });
    setArmed(null);
    setDraft(was);
    caret.current = 0;
    setStatus(t("tagInput.changing", "Changing {tag}", { tag: was }));
    input.current?.focus();
  };
  const takeBack = () => {
    if (!changing) return;
    if (!holding && !tags.includes(changing.was)) set([...tags.slice(0, at), changing.was, ...tags.slice(at)]);
    setChanging(null);
    setDraft("");
    setStatus("");
  };

  const onKeyDown = (e: KeyboardEvent<HTMLInputElement>) => {
    // Enter and Escape belong to the input method while it is offering words.
    if (fixed || e.nativeEvent.isComposing) return;
    const erases = e.key === "Backspace" || e.key === "Delete";
    const atStart = e.currentTarget.selectionStart === 0 && e.currentTarget.selectionEnd === 0;
    // Held down, Backspace empties the text and stops there.
    if (e.repeat && ((armed !== null && erases) || (e.key === "Backspace" && atStart))) return e.preventDefault();
    // Enter with something to take is the field's own, also with Cmd or Ctrl: the form would save what stood here before it.
    if (e.key === "Enter" && (armed !== null || draft.trim() || changing)) e.stopPropagation();
    if (armed !== null && e.key === "Enter") edit(armed);
    else if (armed !== null && erases) remove(armed);
    else if (e.key === "Enter" && (draft.trim() || changing)) add(draft);
    else if (e.key === "Backspace" && atStart && at > 0) arm(at - 1);
    else if (e.key === "ArrowLeft" && atStart && (armed ?? at) > 0) arm((armed ?? at) - 1);
    else if (e.key === "ArrowLeft" && armed === 0) return e.preventDefault();
    else if (e.key === "ArrowRight" && armed !== null) arm(armed + 1 < at ? armed + 1 : null);
    else if (e.key === "Escape" && (armed !== null || changing)) {
      e.stopPropagation();
      if (armed !== null) arm(null);
      else takeBack();
    } else return;
    e.preventDefault();
  };

  const describedBy = joinIds(fc.controlProps["aria-describedby"] as string | undefined, holds.id);
  const { field: box, row, empty } = CHIP_FIELD[size];
  const beside = tags.length > 0 || !!changing;
  const control = (
    <div
      ref={frame}
      className={cn(
        "relative flex w-full min-w-0 items-center rounded-field material-field field-reach tap-target transition-control",
        CHIP_ROWS,
        box,
        disabled ? "cursor-not-allowed" : !readOnly && "cursor-text",
        fc.className,
      )}
      {...(fieldError || field?.invalid ? { "data-invalid": "" } : {})}
      {...(disabled ? { "data-disabled": "" } : {})}
      {...(force ? { "data-force": force } : {})}
      onPointerDown={(e) => (finger.current = e.pointerType === "touch")}
      onMouseDown={(e) => {
        const el = e.target as Element;
        if (fixed || e.button !== 0 || el.closest("input")) return;
        // The text being typed keeps the focus while a chip is pressed, so it isn't made a tag on the way.
        e.preventDefault();
        if (!el.closest("button")) input.current?.focus();
      }}
    >
      {tags.map((tag, i) => (
        <Chip
          key={tag}
          tag={tag}
          size={size}
          message={messages[i] ?? true}
          fixed={fixed}
          armed={armed === i}
          place={changing ? (i < at ? 0 : 2) : undefined}
          onEdit={() => edit(i)}
          onRemove={() => {
            remove(i);
            // On a phone the keyboard would come up over the form for a field nobody types in.
            if (!finger.current) input.current?.focus();
          }}
        />
      ))}
      <span
        style={changing ? { order: 1, minWidth: changing.width } : undefined}
        className={cn(
          "relative flex items-center",
          row,
          !beside ? ["min-w-0 flex-1", empty] : fixed ? "w-0 flex-1" : ["max-w-full min-w-32 overflow-hidden px-10", !changing && "grow"],
        )}
      >
        {/* The field is as wide as what is typed: a long text goes to a line of its own instead of scrolling in what is left of this one. */}
        {beside && !fixed && (
          <span aria-hidden className="invisible whitespace-pre">
            {draft}
          </span>
        )}
        <Tooltip content={reason} disabled={!reason || !!label}>
          <input
            ref={setInput}
            autoComplete="off"
            autoCapitalize="none"
            autoCorrect="off"
            spellCheck={false}
            enterKeyHint="enter"
            {...(inputMode ? { inputMode } : {})}
            {...(id ? { id } : {})}
            {...fc.controlProps}
            {...(ariaLabel ? { "aria-label": ariaLabel } : {})}
            {...(describedBy ? { "aria-describedby": describedBy } : {})}
            {...(fieldError ? { "aria-invalid": true } : {})}
            {...(reason ? { "aria-disabled": true } : {})}
            disabled={!!disabled && !reason}
            readOnly={readOnly && !disabled}
            required={required && held.length === 0}
            {...(required ? { "aria-required": true } : {})}
            value={draft}
            placeholder={beside ? undefined : placeholder}
            onChange={(e) => {
              if ((e.nativeEvent as InputEvent).isComposing) setDraft(e.target.value);
              else write(e.target.value);
            }}
            onCompositionEnd={(e) => write(e.currentTarget.value)}
            onKeyDown={onKeyDown}
            onPaste={(e: ClipboardEvent<HTMLInputElement>) => {
              const { selectionStart, selectionEnd, value: now } = e.currentTarget;
              const text = e.clipboardData.getData("text");
              if (fixed || !splitter.test(text)) return;
              e.preventDefault();
              add(now.slice(0, selectionStart ?? now.length) + text + now.slice(selectionEnd ?? now.length));
            }}
            onBlur={(e) => {
              // Another window was opened, to copy the rest from: what is typed waits.
              if (document.activeElement === e.currentTarget) return;
              setArmed(null);
              if (draft.trim() || changing) add(draft);
            }}
            className={cn(
              beside && !fixed ? "absolute inset-0 ps-10 pe-4" : "min-w-0 flex-1",
              "bg-transparent text-fg outline-none placeholder:text-fg-tertiary disabled:cursor-not-allowed",
              reason && "cursor-not-allowed text-fg-disabled",
              armed !== null && "caret-transparent",
            )}
          />
        </Tooltip>
      </span>
      {name && <input type="hidden" name={name} value={held.join(",")} {...(disabled ? { disabled: true } : {})} />}
      {holds.node}
      <span role="status" className="sr-only">
        {status}
      </span>
    </div>
  );
  return fc.wrap(control);
});
TagInput.displayName = "TagInput";
