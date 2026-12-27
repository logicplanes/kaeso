import { forwardRef, type Ref, type ReactNode } from "react";
import { cn } from "../../utils/cn.js";
import { devWarn } from "../../utils/dev.js";
import { icons } from "../../icons/vocabulary.js";
import { Button } from "../button/button.js";
import { Popover } from "../popover/popover.js";
import { Segmented, type SegmentedOption } from "../segmented/segmented.js";
import { Select, type SelectOption } from "../select/select.js";
import { Switch } from "../switch/switch.js";
import { Tag } from "../tag/tag.js";
import type { IconData } from "../icon/icon.js";
import { Icon } from "../icon/icon.js";
import { useLocale, useUiText } from "../../i18n/context.js";
import { RaisedContent } from "../../utils/inset.js";

export const KAESO_DISPLAY_OPTIONS_VARIANTS = {
  trigger: {
    secondary: { classes: "", description: "A raised circle with a ring, like page-header buttons (default)" },
    ghost: { classes: "", description: "A ghost circle" },
  },
} as const;
export const KAESO_DISPLAY_OPTIONS_DEFAULT_VARIANTS = { trigger: "secondary" } as const;

export interface DisplayOptionsRow {
  label: string;
  icon?: IconData | undefined;
  value: string;
  options: SelectOption[];
  onChange: (value: string) => void;
}
export interface DisplayOptionsToggle {
  label: string;
  checked: boolean;
  onChange: (checked: boolean) => void;
}

export interface DisplayOptionsProps {
  view?: { value: string; options: SegmentedOption[]; onChange: (v: string) => void } | undefined;
  rows?: DisplayOptionsRow[] | undefined;
  toggles?: DisplayOptionsToggle[] | undefined;
  properties?: { options: { value: string; label: string }[]; value: string[]; onChange: (v: string[]) => void; hidden?: string[] | undefined } | undefined;
  trigger?: keyof typeof KAESO_DISPLAY_OPTIONS_VARIANTS.trigger | undefined;
  inline?: boolean | undefined;
  footer?: ReactNode | undefined;
}

function Panel({ view, rows, toggles, properties, footer }: DisplayOptionsProps) {
  const t = useUiText();
  const locale = useLocale();
  const squeezed = properties ? properties.options.filter((o) => properties.value.includes(o.value) && properties.hidden?.includes(o.value)) : [];
  return (
    <RaisedContent>
      <div className="flex flex-col">
        {view && (
          <div className="px-20 pt-4 pb-8">
            <Segmented
              aria-label={t("displayOptions.view", "View")}
              options={view.options}
              value={view.value}
              onValueChange={view.onChange}
              fullWidth
              size="sm"
            />
          </div>
        )}
        {rows && rows.length > 0 && (
          <div className="flex flex-col px-20 py-4">
            {rows.map((r) => (
              <div key={r.label} className="flex h-40 items-center justify-between gap-12">
                <span className="flex min-w-0 items-center gap-8 text-body text-fg">
                  {r.icon && <Icon icon={r.icon} size="sm" className="shrink-0 text-fg-secondary" />}
                  <span className="min-w-0 truncate">{r.label}</span>
                </span>
                <Select
                  size="sm"
                  appearance="default"
                  aria-label={r.label}
                  options={r.options}
                  value={r.value}
                  onValueChange={r.onChange}
                  className="min-w-120"
                />
              </div>
            ))}
          </div>
        )}
        {toggles && toggles.length > 0 && (
          <div className="flex flex-col px-20 py-4 not-first:hairline-t">
            {toggles.map((toggle) => (
              <Switch key={toggle.label} label={toggle.label} checked={toggle.checked} onCheckedChange={toggle.onChange} className="h-40" />
            ))}
          </div>
        )}
        {properties && (
          <div className={cn("flex flex-col gap-8 px-20 pb-20", view || rows?.length || toggles?.length ? "pt-16 hairline-t" : "pt-4")}>
            <span className="text-small font-medium text-fg-secondary">{t("displayOptions.properties", "Display properties")}</span>
            <div className="flex flex-wrap gap-6 coarse:gap-y-12">
              {properties.options.map((o) => {
                const on = properties.value.includes(o.value);
                const out = on && squeezed.includes(o);
                return (
                  <Tag
                    key={o.value}
                    size="sm"
                    pressed={on}
                    {...(out ? { icon: icons.hide, "aria-description": t("displayOptions.doesNotFit", "Doesn't fit at this width") } : {})}
                    onClick={() => properties.onChange(on ? properties.value.filter((v) => v !== o.value) : [...properties.value, o.value])}
                  >
                    {o.label}
                  </Tag>
                );
              })}
            </div>
            {squeezed.length > 0 && (
              <span className="text-caption text-fg-tertiary">
                {t(
                  "displayOptions.hiddenProperties",
                  "{count, plural, one {{properties} doesn't fit at this width.} other {{properties} don't fit at this width.}}",
                  {
                    count: squeezed.length,
                    properties: new Intl.ListFormat(locale, { type: "conjunction" }).format(squeezed.map((o) => o.label)),
                  },
                )}
              </span>
            )}
          </div>
        )}
        {footer && <div className="p-20 hairline-t">{footer}</div>}
      </div>
    </RaisedContent>
  );
}

export const DisplayOptions = forwardRef<HTMLElement, DisplayOptionsProps>(function DisplayOptions({ trigger = "secondary", inline, ...props }, ref) {
  const t = useUiText();
  if (!props.view && !props.rows?.length && !props.toggles?.length && !props.properties)
    devWarn("DisplayOptions: pass view, rows, toggles or properties; an empty panel is never useful.");
  const title = t("displayOptions.displayOptions", "Display options");
  if (inline)
    return (
      <Popover inline>
        <Popover.Content ref={ref as Ref<HTMLDivElement>} title={title} padding="none" width="sm">
          <Panel {...props} />
        </Popover.Content>
      </Popover>
    );
  return (
    <Popover>
      <Popover.Trigger>
        <Button size="sm" ref={ref as Ref<HTMLButtonElement>} icon={icons.displayOptions} aria-label={title} variant={trigger} />
      </Popover.Trigger>
      <Popover.Content title={title} padding="none" width="sm" align="end">
        <Panel {...props} />
      </Popover.Content>
    </Popover>
  );
});
DisplayOptions.displayName = "DisplayOptions";
