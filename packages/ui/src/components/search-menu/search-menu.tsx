import { forwardRef, useState, type ReactElement, type ReactNode } from "react";
import { CommandList } from "../command-list/command-list.js";
import { PickerPopover } from "../command-list/picker-popover.js";
import { MENU_ICON } from "../menu/styles.js";
import { Icon, type IconData } from "../icon/icon.js";

export const KAESO_SEARCH_MENU_VARIANTS = {} as const;
export const KAESO_SEARCH_MENU_DEFAULT_VARIANTS = {} as const;

export interface SearchMenuItem {
  value: string;
  label: string;
  icon?: IconData | undefined;
  /** A quiet word at the row's end; the search finds it too. */
  hint?: string | undefined;
  /** Other words that find it. */
  keywords?: readonly string[] | undefined;
  disabled?: boolean | undefined;
}

export interface SearchMenuGroup {
  id: string;
  label?: string | undefined;
  items: SearchMenuItem[];
}

export interface SearchMenuProps {
  trigger: ReactElement;
  title: string;
  groups: SearchMenuGroup[];
  onSelect: (value: string) => void;
  onOpenChange?: ((open: boolean) => void) | undefined;
  loading?: boolean | undefined;
  placeholder?: string | undefined;
  emptyText?: ReactNode | undefined;
  align?: "start" | "end" | undefined;
  inline?: boolean | undefined;
}

function Rows({ title, groups, placeholder, emptyText, loading, onSelect, inline = false }: Omit<SearchMenuProps, "trigger" | "align" | "onOpenChange">) {
  return (
    <CommandList
      aria-label={title}
      autoFocus={!inline}
      counts={false}
      {...(placeholder ? { placeholder } : {})}
      {...(emptyText ? { emptyText } : {})}
      {...(loading ? { loading } : {})}
      groups={groups.map((group) => ({
        ...group,
        items: group.items.map(({ icon, hint, ...item }) => ({
          ...item,
          ...(icon ? { leading: <Icon icon={icon} size="sm" className={MENU_ICON} /> } : {}),
          ...(hint ? { meta: hint, keywords: [...(item.keywords ?? []), hint] } : {}),
        })),
      }))}
      onSelect={onSelect}
    />
  );
}
Rows.displayName = "SearchMenu.Rows";

export const SearchMenu = forwardRef<HTMLDivElement, SearchMenuProps>(function SearchMenu({ trigger, align, onSelect, onOpenChange, ...rows }, ref) {
  const [open, setShown] = useState(false);
  const setOpen = (next: boolean) => {
    setShown(next);
    onOpenChange?.(next);
  };
  if (rows.inline)
    return (
      <div ref={ref} className="flex w-320 max-w-full flex-col overflow-hidden rounded-popover layer-tone bg-raised text-fg shadow-raised">
        <Rows {...rows} onSelect={onSelect} />
      </div>
    );
  return (
    <PickerPopover ref={ref} trigger={trigger} title={rows.title} open={open} onOpenChange={setOpen} width="sm" {...(align ? { align } : {})}>
      <Rows
        {...rows}
        onSelect={(value) => {
          // The search is done: what the entry opens mustn't take it for someone typing.
          if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
          setOpen(false);
          onSelect(value);
        }}
      />
    </PickerPopover>
  );
});
SearchMenu.displayName = "SearchMenu";
