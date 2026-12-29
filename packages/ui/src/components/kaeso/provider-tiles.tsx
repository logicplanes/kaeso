import { forwardRef, useMemo, useRef, useState, type CSSProperties, type KeyboardEvent } from "react";
import { Radio as BaseRadio } from "@base-ui/react/radio";
import { RadioGroup as BaseRadioGroup } from "@base-ui/react/radio-group";
import { cn } from "../../utils/cn.js";
import { useInDialog } from "../../utils/inset.js";
import { mergeRefs } from "../../utils/merge-refs.js";
import { SCATTERED } from "../command-list/match.js";
import { Highlight } from "../combobox/highlight.js";
import { Input } from "../input/input.js";
import { useLocale, useUiText } from "../../i18n/context.js";
import { providerEntries, providerMark, providerScore, type ProviderEntry, type ProviderPickerOption } from "./provider-options.js";

/** Up to here one sees them all at once; more are searched. */
export const SEARCH_ABOVE = 9;

const TILES = "[role=radio]:not([data-disabled])";

/** Tiles fade under the search that stays over them; before they scroll, the fade lies on the empty line between the two. */
const FADE_UNDER = { "--scroll-area-overflow-y-start": "16px", "--scroll-area-overflow-y-end": "0px", "--k-more-start": "0px" } as CSSProperties;

/** The room it takes now, or what a dialog can show of it: kept while one searches, so the field stays where one types. */
function roomOf(el: HTMLElement): number {
  const body = el.closest<HTMLElement>("[data-dialog-body]");
  if (!body) return el.offsetHeight;
  const over = el.getBoundingClientRect().top - body.getBoundingClientRect().top + body.scrollTop;
  return Math.min(el.offsetHeight, body.clientHeight - over - (parseFloat(getComputedStyle(body).paddingBottom) || 0));
}

/** The tile over or under this one, or nothing past the last row. */
function neighbour(tiles: HTMLElement[], from: HTMLElement, down: boolean): HTMLElement | undefined {
  const at = from.getBoundingClientRect();
  const beyond = tiles
    .map((el) => ({ el, box: el.getBoundingClientRect() }))
    .filter(({ box }) => (down ? box.top >= at.bottom - 1 : box.bottom <= at.top + 1))
    .map(({ el, box }) => ({ el, rows: Math.abs(box.top - at.top), columns: Math.abs(box.left - at.left) }));
  return beyond.sort((a, b) => a.rows - b.rows || a.columns - b.columns)[0]?.el;
}

export interface ProviderTilesProps {
  providers: readonly ProviderPickerOption[];
  ordered: boolean | undefined;
  disabled: boolean | undefined;
  value: string | null | undefined;
  onValueChange: ((id: string | null) => void) | undefined;
  onChoose: ((id: string) => void) | undefined;
  autoFocus: boolean | undefined;
  label: string;
  placeholder: string;
  controlProps: Record<string, unknown>;
  className: string | undefined;
}

export const ProviderTiles = forwardRef<HTMLDivElement, ProviderTilesProps>(function ProviderTiles(
  { providers, ordered, disabled, value, onValueChange, onChoose, autoFocus, label, placeholder, controlProps, className },
  ref,
) {
  const t = useUiText();
  const locale = useLocale();
  const inDialog = useInDialog();
  const box = useRef<HTMLDivElement | null>(null);
  const refs = useMemo(() => mergeRefs(box, ref), [ref]);
  const search = useRef<HTMLInputElement | null>(null);
  const [query, setQuery] = useState("");
  const [held, setHeld] = useState<number>();
  const { connected, rest } = useMemo(() => providerEntries(providers, ordered, locale), [providers, ordered, locale]);
  const wanted = query.trim();
  const scored = wanted ? [...connected, ...rest].map((entry) => ({ entry, score: providerScore(entry, wanted, entry.option) })) : [];
  // Letters that only come in order count where nothing has them together.
  const least = scored.some((s) => s.score > SCATTERED) ? SCATTERED : 0;
  const found = scored
    .filter((s) => s.score > least || (s.score > 0 && s.entry.option.fallback))
    .sort((a, b) => b.score - a.score)
    .map((s) => s.entry);
  const sections: { label?: string | undefined; items: ProviderEntry[] }[] = wanted
    ? [{ items: found }]
    : connected.length && rest.length
      ? [
          { label: t("providerPicker.connected", "Connected"), items: connected },
          { label: t("providerPicker.other", "Other providers"), items: rest },
        ]
      : [{ items: [...connected, ...rest] }];
  const searchable = providers.length > SEARCH_ABOVE;
  // What Enter takes while one searches.
  const first = found.find((e) => !e.option.disabled)?.option.id;
  const tiles = () => [...(box.current?.querySelectorAll<HTMLElement>(TILES) ?? [])];

  const onSearchKey = (e: KeyboardEvent<HTMLInputElement>) => {
    if (e.nativeEvent.isComposing || e.altKey || e.metaKey || e.ctrlKey || e.shiftKey) return;
    const [tile] = tiles();
    if (e.key === "Enter" && first !== undefined) {
      e.preventDefault();
      tile?.click();
    } else if (e.key === "ArrowDown" && tile) {
      e.preventDefault();
      tile.focus();
    }
  };
  const onTileKey = (e: KeyboardEvent<HTMLElement>) => {
    const from = (e.target as HTMLElement).closest<HTMLElement>("[role=radio]");
    if (!from || e.altKey || e.metaKey || e.ctrlKey || e.shiftKey) return;
    if (e.key === "Enter") {
      e.preventDefault();
      from.click();
    } else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      const down = e.key === "ArrowDown";
      const to = neighbour(tiles(), from, down) ?? (down ? undefined : search.current);
      e.preventDefault();
      (e as typeof e & { preventBaseUIHandler?: (() => void) | undefined }).preventBaseUIHandler?.();
      // As Base UI does it: once the group knows that a key moved the focus, the tile it arrives at is chosen.
      if (to) queueMicrotask(() => to.focus());
    }
  };

  return (
    <div ref={refs} className={cn("@container flex w-full min-w-0 flex-col gap-16", className)} {...(held ? { style: { minHeight: held } } : {})}>
      {searchable && (
        <div className={cn(inDialog && "sticky -top-4 z-10 -mx-20 -mt-8 bg-raised px-20 pt-8")}>
          <Input
            ref={search}
            type="search"
            size="sm"
            aria-label={placeholder}
            placeholder={placeholder}
            {...(disabled ? { disabled: true } : {})}
            value={query}
            onChange={(e) => {
              const next = e.target.value;
              if (!next.trim()) setHeld(undefined);
              else if (!wanted && box.current) setHeld(roomOf(box.current));
              setQuery(next);
            }}
            onKeyDown={onSearchKey}
            {...(autoFocus ? { autoFocus: true } : {})}
          />
          <span role="status" className="sr-only">
            {wanted &&
              (found.length
                ? t("commandList.results", "{count, plural, one {# result} other {# results}}", { count: found.length })
                : t("providerPicker.noMatch", "No providers match"))}
          </span>
          {inDialog && <div aria-hidden className="pointer-events-none absolute inset-x-0 top-full scroll-more" style={FADE_UNDER} />}
        </div>
      )}
      {wanted && found.length === 0 ? (
        <p aria-hidden className="py-24 text-center text-body text-fg-secondary">
          {t("providerPicker.noMatch", "No providers match")}
        </p>
      ) : (
        <BaseRadioGroup
          {...controlProps}
          aria-label={label}
          value={value ?? null}
          {...(disabled ? { disabled: true } : {})}
          onValueChange={(v: unknown) => onValueChange?.(v ? String(v) : null)}
          onKeyDown={onTileKey}
          className="flex flex-col gap-20"
        >
          {sections.map((section, si) => (
            <div key={section.label ?? ""} {...(section.label ? { role: "group", "aria-label": section.label } : {})} className="flex flex-col gap-4">
              {section.label && (
                <div aria-hidden className="text-body font-medium text-fg">
                  {section.label}
                </div>
              )}
              <div className="-mx-8 grid gap-x-4 @tile-pair:grid-cols-2 @picker:grid-cols-3">
                {section.items.map(({ option: p, label: name }, i) => (
                  <BaseRadio.Root
                    key={p.id}
                    value={p.id}
                    {...(p.disabled ? { disabled: true } : {})}
                    {...(p["data-force"] ? { "data-force": p["data-force"] } : {})}
                    {...(autoFocus && !searchable && si === 0 && i === 0 && !value ? { autoFocus: true } : {})}
                    onClick={() => !disabled && !p.disabled && onChoose?.(p.id)}
                    className={cn(
                      "flex min-h-56 min-w-0 cursor-pointer scroll-mt-60 items-center gap-12 rounded-group p-8 text-left transition-control focus-ring-inset forced-checked",
                      "hover:bg-item-hover active:bg-item-pressed data-checked:ring-step disabled:pointer-events-none",
                      p.id === first && "bg-item-hover",
                    )}
                  >
                    {providerMark(p, "xl")}
                    <span className="flex min-w-0 flex-1 flex-col">
                      <span className={cn("text-body font-medium text-pretty wrap-break-word", disabled || p.disabled ? "text-fg-tertiary" : "text-fg")}>
                        <Highlight text={name} query={query} />
                      </span>
                      {p.hint !== undefined && <span className="text-small text-pretty text-fg-secondary">{p.hint}</span>}
                    </span>
                  </BaseRadio.Root>
                ))}
              </div>
            </div>
          ))}
        </BaseRadioGroup>
      )}
    </div>
  );
});
ProviderTiles.displayName = "ProviderTiles";
