import type { ReactNode } from "react";
import { Button, FilterChip, Popover, icons } from "@logicplanes/kaeso-ui";
import { t } from "~/i18n";

export interface PhoneFilter {
  id: string;
  label: string;
  /** What it is set to; left out for a filter that is only on or off. */
  value?: string | undefined;
  onRemove: () => void;
}

/**
 * A phone's filters and order behind one button beside the search, or `alone` with its name: they come up as a sheet, one
 * under the other. Those set stand under the bar, so a list that lacks rows says why, and a tap takes one away.
 */
export function PhoneFilters({ set, alone = false, children }: { set: readonly PhoneFilter[]; alone?: boolean; children: ReactNode }) {
  const label = t("kaeso.filters", "Filters");
  const count = set.length;
  return (
    <>
      <Popover>
        <Popover.Trigger>
          {alone ? (
            <Button size="sm" leadingIcon={icons.filter}>
              {count ? `${label} · ${count}` : label}
            </Button>
          ) : count ? (
            <Button size="sm" leadingIcon={icons.filter} aria-label={t("kaeso.filtersSet", "Filters, {count} set", { count })}>
              {String(count)}
            </Button>
          ) : (
            <Button size="sm" icon={icons.filter} aria-label={label} />
          )}
        </Popover.Trigger>
        <Popover.Content title={label}>
          <div className="flex flex-col gap-12">{children}</div>
        </Popover.Content>
      </Popover>
      {count > 0 && (
        <div className="order-last flex min-w-0 basis-full flex-wrap gap-8 coarse:gap-y-12">
          {set.map((f) => (
            <FilterChip
              key={f.id}
              property={f.label}
              {...(f.value === undefined ? {} : { operator: t("logs.filter.is", "is"), value: f.value })}
              onRemove={f.onRemove}
            />
          ))}
        </div>
      )}
    </>
  );
}
