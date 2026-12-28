import { forwardRef, useId, type Ref, type ReactNode } from "react";
import { devWarn } from "../../utils/dev.js";
import { icons } from "../../icons/vocabulary.js";
import { Button } from "../button/button.js";
import { Checkbox, CheckboxGroup } from "../checkbox/checkbox.js";
import { Popover } from "../popover/popover.js";
import { Segmented, type SegmentedOption } from "../segmented/segmented.js";
import { Select, type SelectOption } from "../select/select.js";
import { Switch } from "../switch/switch.js";
import { TruncatedText } from "../text/truncated.js";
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

export interface DisplayOptionsProperties {
  options: { value: string; label: string }[];
  value: string[];
  onChange: (v: string[]) => void;
  label?: string | undefined;
  hidden?: string[] | undefined;
}

export interface DisplayOptionsProps {
  view?: { value: string; options: SegmentedOption[]; onChange: (v: string) => void } | undefined;
  rows?: DisplayOptionsRow[] | undefined;
  toggles?: DisplayOptionsToggle[] | undefined;
  properties?: DisplayOptionsProperties | undefined;
  trigger?: keyof typeof KAESO_DISPLAY_OPTIONS_VARIANTS.trigger | undefined;
  inline?: boolean | undefined;
  footer?: ReactNode | undefined;
}

const isPair = (options: SelectOption[]) => options.length === 2 && options.every((o) => !o.description && !o.leading);

function Row({ label, icon, value, options, onChange }: DisplayOptionsRow) {
  const control = { size: "sm" as const, "aria-label": label, options, value, onValueChange: onChange };
  return (
    <div className="rings-quiet flex min-h-32 flex-wrap items-center justify-between gap-x-12 gap-y-4 coarse:min-h-44">
      <span className="flex min-w-0 items-center gap-8">
        {icon && <Icon icon={icon} size="sm" className="shrink-0 text-fg-secondary" />}
        <span className="min-w-0 truncate">{label}</span>
      </span>
      {isPair(options) ? <Segmented {...control} /> : <Select {...control} className="w-160" />}
    </div>
  );
}

function Properties({ options, value, onChange, label, hidden = [] }: DisplayOptionsProperties) {
  const t = useUiText();
  const locale = useLocale();
  const id = useId();
  const squeezed = options.filter((o) => value.includes(o.value) && hidden.includes(o.value));
  const half = Math.ceil(options.length / 2);
  return (
    <div className="mt-12 flex flex-col gap-4 first:mt-0">
      <div className="flex items-baseline justify-between gap-12">
        <span id={id} className="shrink-0 font-medium">
          {label ?? t("displayOptions.properties", "Display properties")}
        </span>
        {squeezed.length > 0 && (
          <TruncatedText
            className="min-w-0 text-small text-fg-secondary"
            hint={t(
              "displayOptions.hiddenProperties",
              "{count, plural, one {{properties} doesn't fit at this width.} other {{properties} don't fit at this width.}}",
              {
                count: squeezed.length,
                properties: new Intl.ListFormat(locale, { type: "conjunction" }).format(squeezed.map((o) => o.label)),
              },
            )}
          >
            {t("displayOptions.hiddenCount", "{count, plural, one {# doesn't fit at this width} other {# don't fit at this width}}", {
              count: squeezed.length,
            })}
          </TruncatedText>
        )}
      </div>
      {squeezed.length > 0 && (
        <span id={`${id}-out`} hidden>
          {t("displayOptions.doesNotFit", "Doesn't fit at this width")}
        </span>
      )}
      <CheckboxGroup aria-labelledby={id} value={value} onValueChange={onChange} className="grid grid-cols-2 gap-x-16">
        {[options.slice(0, half), options.slice(half)].map((column, i) => (
          <div key={i} className="flex min-w-0 flex-col wrap-anywhere">
            {column.map((o) => {
              const out = squeezed.includes(o);
              return (
                <Checkbox
                  key={o.value}
                  value={o.value}
                  label={out ? <span className="text-fg-secondary">{o.label}</span> : o.label}
                  {...(out ? { "aria-describedby": `${id}-out` } : {})}
                />
              );
            })}
          </div>
        ))}
      </CheckboxGroup>
    </div>
  );
}

function Panel({ view, rows, toggles, properties }: DisplayOptionsProps) {
  const t = useUiText();
  return (
    <RaisedContent>
      <div className="flex flex-col gap-8">
        {view && (
          <Segmented
            aria-label={t("displayOptions.view", "View")}
            options={view.options}
            value={view.value}
            onValueChange={view.onChange}
            fullWidth
            size="sm"
          />
        )}
        {rows?.map((r) => (
          <Row key={r.label} {...r} />
        ))}
        {toggles?.map((toggle) => (
          <Switch key={toggle.label} label={toggle.label} checked={toggle.checked} onCheckedChange={toggle.onChange} />
        ))}
        {properties && <Properties {...properties} />}
      </div>
    </RaisedContent>
  );
}

export const DisplayOptions = forwardRef<HTMLElement, DisplayOptionsProps>(function DisplayOptions({ trigger = "secondary", inline, ...props }, ref) {
  const t = useUiText();
  if (!props.view && !props.rows?.length && !props.toggles?.length && !props.properties)
    devWarn("DisplayOptions: pass view, rows, toggles or properties; an empty panel is never useful.");
  const title = t("displayOptions.displayOptions", "Display options");
  const content = { title, footer: props.footer, width: props.properties ? ("md" as const) : ("sm" as const) };
  if (inline)
    return (
      <Popover inline>
        <Popover.Content ref={ref as Ref<HTMLDivElement>} {...content}>
          <Panel {...props} />
        </Popover.Content>
      </Popover>
    );
  return (
    <Popover>
      <Popover.Trigger>
        <Button size="sm" ref={ref as Ref<HTMLButtonElement>} icon={icons.displayOptions} aria-label={title} variant={trigger} />
      </Popover.Trigger>
      <Popover.Content {...content} align="end">
        <Panel {...props} />
      </Popover.Content>
    </Popover>
  );
});
DisplayOptions.displayName = "DisplayOptions";
