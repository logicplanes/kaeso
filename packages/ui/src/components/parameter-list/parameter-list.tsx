import { forwardRef, useId, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { cn } from "@logicplanes/taso/utils";
import { useUiText } from "@logicplanes/taso/i18n";
import { icons } from "../../icons/vocabulary.js";
import { Icon } from "@logicplanes/taso/icon";
import { Button } from "@logicplanes/taso/button";

export const KAESO_PARAMETER_LIST_VARIANTS = {} as const;
export const KAESO_PARAMETER_LIST_DEFAULT_VARIANTS = {} as const;

export interface Parameter {
  name: string;
  /** Its type in words, such as "list of text". */
  type?: string | undefined;
  required?: boolean | undefined;
  /** What it is when it is left out. */
  fallback?: string | undefined;
  description?: string | undefined;
  /** The only values it takes. */
  values?: readonly string[] | undefined;
  /** The fields of an object, or of each entry of a list. */
  fields?: readonly Parameter[] | undefined;
}

export interface ParameterListProps {
  items: readonly Parameter[];
  "aria-label": string;
  /** How many stand there before the rest is asked for. */
  initial?: number | undefined;
  className?: string | undefined;
}

const VALUES = 12;

export const ParameterList = forwardRef<HTMLUListElement, ParameterListProps>(function ParameterList({ items, initial = 20, className, ...props }, ref) {
  const t = useUiText();
  const [all, setAll] = useState(false);
  const list = useRef<HTMLDivElement>(null);
  // One more than fits is no reason for a button that takes the room of the row it hides.
  const cut = !all && items.length > initial + 1;
  // The button that was pressed is gone with the press: the keyboard goes on at the first row it brought.
  useLayoutEffect(() => {
    if (all) list.current?.querySelectorAll<HTMLElement>(":scope > ul > li")[initial]?.focus();
  }, [all, initial]);
  return (
    <div ref={list} className={cn("flex flex-col items-start gap-12", className)}>
      <ul ref={ref} {...props} className="flex w-full flex-col">
        {(cut ? items.slice(0, initial) : items).map((p, i) => (
          <Row key={`${p.name}-${i}`} parameter={p} first={i === 0} />
        ))}
      </ul>
      {cut && (
        <Button size="sm" onClick={() => setAll(true)}>
          {t("parameterList.all", "Show all {count}", { count: String(items.length) })}
        </Button>
      )}
    </div>
  );
});
ParameterList.displayName = "ParameterList";

/** The value in a sentence that names it, as code: "Default query" would read as the name of something. */
function asCode(said: string, value: string): ReactNode {
  const at = value ? said.lastIndexOf(value) : -1;
  if (at < 0) return said;
  return (
    <>
      {said.slice(0, at)}
      <code className="mono text-caption text-fg">{value}</code>
      {said.slice(at + value.length)}
    </>
  );
}

function Row({ parameter: p, first }: { parameter: Parameter; first: boolean }) {
  const t = useUiText();
  const [open, setOpen] = useState(false);
  const id = useId();
  const values = p.values ?? [];
  const fields = p.fields ?? [];
  return (
    <li tabIndex={-1} className={cn("flex min-w-0 flex-col gap-4 py-12 outline-none", first ? "pt-0" : "hairline-t")}>
      <div className="flex min-w-0 items-baseline gap-16">
        <span className="flex min-w-0 flex-1 flex-wrap items-baseline gap-x-8">
          <bdi id={`${id}-name`} className="min-w-0 mono text-small font-medium text-fg wrap-anywhere">
            {p.name}
          </bdi>
          {p.type && <span className="text-small text-fg-secondary">{p.type}</span>}
        </span>
        <span className="max-w-1/2 shrink-0 text-right text-small text-fg-secondary wrap-anywhere">
          {p.required
            ? t("parameterList.required", "Required")
            : p.fallback !== undefined
              ? asCode(t("parameterList.default", "Default {value}", { value: p.fallback }), p.fallback)
              : t("parameterList.optional", "Optional")}
        </span>
      </div>
      {p.description && <p className="text-small text-fg-secondary wrap-anywhere">{p.description}</p>}
      {values.length > 0 && (
        <p className="flex flex-wrap items-center gap-6 pt-2 text-small text-fg-secondary">
          {values.slice(0, VALUES).map((v, i) => (
            <code key={i} className="max-w-full rounded-code bg-fill-2 px-6 mono text-caption text-fg wrap-anywhere">
              {v}
            </code>
          ))}
          {values.length > VALUES && <span>{t("parameterList.moreValues", "and {count} more", { count: String(values.length - VALUES) })}</span>}
        </p>
      )}
      {fields.length > 0 && (
        <>
          <button
            type="button"
            aria-expanded={open}
            aria-controls={open ? id : undefined}
            aria-labelledby={`${id}-count ${id}-name`}
            onClick={() => setOpen(!open)}
            className="relative -mx-4 flex h-24 cursor-pointer items-center gap-4 self-start rounded-code px-4 text-small text-fg-secondary transition-control tap-target hover:text-fg focus-ring"
          >
            <Icon icon={icons.chevronRight} size="xs" className={cn("collapse-turn", open && "rotate-90")} />
            <span id={`${id}-count`}>{t("parameterList.fields", "{count, plural, one {# field} other {# fields}}", { count: fields.length })}</span>
          </button>
          {open && (
            <ul id={id} aria-label={t("parameterList.fieldsOf", "Fields of {name}", { name: p.name })} className="mt-4 ml-6 flex flex-col divider-l pl-16">
              {fields.map((f, i) => (
                <Row key={`${f.name}-${i}`} parameter={f} first={i === 0} />
              ))}
            </ul>
          )}
        </>
      )}
    </li>
  );
}
