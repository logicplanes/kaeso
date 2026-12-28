import { forwardRef, useMemo, useRef, type InputHTMLAttributes } from "react";
import { cn } from "../../utils/cn.js";
import { mergeRefs } from "../../utils/merge-refs.js";
import { focusInputOnPress } from "../../utils/field-press.js";
import { useUiText } from "../../i18n/context.js";
import { icons } from "../../icons/vocabulary.js";
import { Icon } from "../icon/icon.js";

export interface FilterFieldProps extends Omit<InputHTMLAttributes<HTMLInputElement>, "size" | "type" | "placeholder" | "className"> {
  label: string;
  onClear?: (() => void) | undefined;
  className?: string | undefined;
}

/** With `phone` the search of a phone's menu: drawn for a finger under a mouse too, such as in a picture of a phone. */
export const FilterField = forwardRef<HTMLInputElement, FilterFieldProps & { phone?: boolean | undefined }>(function SidebarFilterField(
  { label, onClear, phone = false, value, onKeyDown, className, ...props },
  ref,
) {
  const t = useUiText();
  const input = useRef<HTMLInputElement | null>(null);
  const refs = useMemo(() => mergeRefs(input, ref), [ref]);
  const filled = value !== undefined && String(value) !== "";
  return (
    <div
      onMouseDown={focusInputOnPress}
      className={cn(
        "flex h-32 w-full min-w-0 cursor-text items-center gap-8 rounded-sidebar ps-8 pe-6 text-body bg-fill-1 shadow-ring text-fg-secondary transition-control hover:bg-fill-2 filter-field coarse:h-44",
        phone && "h-44 rounded-pill ps-12 pe-10 text-touch",
        className,
      )}
    >
      <Icon icon={icons.search} size={phone ? "lg" : "sm"} className="pointer-events-none shrink-0" />
      <input
        ref={refs}
        type="search"
        aria-label={label}
        placeholder={label}
        autoComplete="off"
        spellCheck={false}
        value={value}
        onKeyDown={(e) => {
          // An input method takes these keys for its own word; Safari says so by the code alone.
          if (e.nativeEvent.isComposing || e.keyCode === 229) return;
          if (e.key === "Escape" && filled && onClear) {
            e.stopPropagation();
            onClear();
          }
          onKeyDown?.(e);
        }}
        className="min-w-0 flex-1 self-stretch bg-transparent text-ellipsis text-fg outline-none placeholder:text-fg-secondary"
        {...props}
      />
      {filled && onClear && (
        <button
          type="button"
          aria-label={t("searchInput.clear", "Clear search")}
          onClick={() => {
            onClear();
            input.current?.focus();
          }}
          className="relative inline-flex size-24 shrink-0 cursor-pointer items-center justify-center rounded-pill text-fg-tertiary transition-control tap-target hover:bg-fill-3 hover:text-fg focus-ring"
        >
          <Icon icon={icons.close} size="xs" />
        </button>
      )}
    </div>
  );
});
FilterField.displayName = "SidebarFilterField";
