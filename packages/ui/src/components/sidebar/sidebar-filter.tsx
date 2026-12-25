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

export const FilterField = forwardRef<HTMLInputElement, FilterFieldProps>(function SidebarFilterField(
  { label, onClear, value, onKeyDown, className, ...props },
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
        "flex h-32 w-full min-w-0 cursor-text items-center gap-10 rounded-sidebar pr-6 pl-16 text-small bg-fill-1 shadow-ring text-fg-secondary transition-control hover:bg-fill-2 has-focus-visible:bg-fill-2 has-focus-visible:text-fg has-focus-visible:shadow-control-selected coarse:h-44",
        className,
      )}
    >
      <Icon icon={icons.search} size="sm" className="pointer-events-none shrink-0" />
      <input
        ref={refs}
        type="search"
        aria-label={label}
        placeholder={label}
        autoComplete="off"
        spellCheck={false}
        value={value}
        onKeyDown={(e) => {
          if (e.key === "Escape" && filled && onClear) {
            e.stopPropagation();
            onClear();
          }
          onKeyDown?.(e);
        }}
        className="min-w-0 flex-1 bg-transparent font-medium text-ellipsis text-fg outline-none placeholder:text-fg-secondary"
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
