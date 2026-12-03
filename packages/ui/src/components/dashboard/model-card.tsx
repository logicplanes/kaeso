import { forwardRef, type CSSProperties, type ReactNode } from "react";
import { cn } from "../../utils/cn.js";
import { figures } from "../../utils/figures.js";
import { Icon } from "../icon/icon.js";
import { icons } from "../../icons/vocabulary.js";
import { useUiText } from "../../i18n/context.js";

export interface ModelCardProps {
  mark: ReactNode;
  name: string;
  model: string;
  badge?: ReactNode | undefined;
  detail?: ReactNode | undefined;
  facts?: { label: ReactNode; value: ReactNode }[] | undefined;
  action?: ReactNode | undefined;
  className?: string | undefined;
}

export const ModelCard = forwardRef<HTMLElement, ModelCardProps>(function ModelCard({ mark, name, model, badge, detail, facts, action, className }, ref) {
  return (
    <article ref={ref} className={cn("flex min-w-0 flex-col bg-raised px-20 pt-20 pb-20", className)}>
      <div className="flex items-start justify-between gap-12">
        {mark}
        {badge}
      </div>
      <h3 className="mt-16 truncate text-title-sm font-semibold text-fg">{name}</h3>
      <p className="mt-2 truncate mono text-small text-fg-tertiary">{model}</p>
      {detail && <p className="mt-8 line-clamp-2 text-small text-fg-secondary">{detail}</p>}
      {facts && facts.length > 0 && (
        <dl className="mt-16 grid grid-cols-2 gap-x-16 gap-y-8 pt-12 hairline-t">
          {facts.map((f, i) => (
            <div key={i} className="flex min-w-0 flex-col gap-2">
              <dt className="truncate text-caption text-fg-tertiary">{f.label}</dt>
              <dd className={cn("text-small font-medium wrap-break-word text-fg", figures(f.value))}>{f.value}</dd>
            </div>
          ))}
        </dl>
      )}
      {action && <div className="mt-auto flex pt-20">{action}</div>}
    </article>
  );
});
ModelCard.displayName = "ModelCard";

// Kaeso's squares, nested toward the light in the lower right, in a release's hue: tinted fills on a light card, faint
// light on a dark one. The words never lie on them: they keep their own flat surface to the left. The view's right
// margin keeps the squares clear of the close button.
const SQUARES = [
  { x: 24, y: 20, s: 168 },
  { x: 46, y: 42, s: 136 },
  { x: 68, y: 64, s: 104 },
  { x: 90, y: 86, s: 72 },
  { x: 112, y: 108, s: 40 },
] as const;

function AccentArt() {
  return (
    <div aria-hidden className="release-accent pointer-events-none relative hidden w-2/5 shrink-0 @cell-lg:block">
      <svg viewBox="0 0 248 208" preserveAspectRatio="xMaxYMid meet" className="absolute inset-0 size-full">
        {SQUARES.map((q) => (
          <rect key={q.s} x={q.x} y={q.y} width={q.s} height={q.s} />
        ))}
      </svg>
    </div>
  );
}

export const Announcement = forwardRef<
  HTMLElement,
  {
    eyebrow?: ReactNode | undefined;
    title: ReactNode;
    description?: ReactNode | undefined;
    actions?: ReactNode | undefined;
    accent?: number | undefined;
    quiet?: boolean | undefined;
    onDismiss?: (() => void) | undefined;
    className?: string | undefined;
  }
>(function Announcement({ eyebrow, title, description, actions, accent, quiet, onDismiss, className }, ref) {
  const t = useUiText();
  const dismiss = onDismiss && (
    <button
      type="button"
      aria-label={t("banner.dismiss", "Dismiss")}
      onClick={onDismiss}
      className={cn(
        "inline-flex size-32 shrink-0 cursor-pointer items-center justify-center rounded-pill text-fg-secondary transition-control tap-target focus-ring hover:bg-fill-2 hover:text-fg active:bg-fill-3",
        quiet ? "relative" : "absolute top-12 right-12",
      )}
    >
      <Icon icon={icons.close} size="sm" />
    </button>
  );
  if (quiet) {
    return (
      <section ref={ref} className={cn("@container flex min-h-52 min-w-0 items-center gap-12 bg-raised py-8 pr-10 pl-20", className)}>
        <div className="flex min-w-0 flex-1 flex-col @cell-lg:flex-row @cell-lg:items-baseline @cell-lg:gap-8">
          <h2 className="min-w-0 truncate text-body font-semibold text-fg">{title}</h2>
          {/* Under the name on a narrow row the kind wraps, and always takes two lines' room so a placeholder holds its size. */}
          {eyebrow && <p className="min-h-36 min-w-0 text-small text-pretty text-fg-secondary @cell-lg:min-h-0 @cell-lg:truncate">{eyebrow}</p>}
        </div>
        <div className="flex shrink-0 items-center gap-4">
          {actions}
          {dismiss}
        </div>
      </section>
    );
  }
  return (
    <section
      ref={ref}
      {...(accent === undefined ? {} : { style: { "--k-accent-hue": accent } as CSSProperties })}
      className={cn("@container relative flex min-w-0 overflow-hidden bg-raised", className)}
    >
      <div className="flex min-w-0 flex-1 flex-col justify-center px-20 py-24">
        <h2 className={cn("text-title-lg font-semibold text-pretty text-fg", onDismiss && "pr-40")}>{title}</h2>
        {eyebrow && <p className="mt-6 text-small font-medium text-fg-secondary">{eyebrow}</p>}
        {description && <p className="mt-12 line-clamp-2 min-h-40 max-w-summary text-body text-pretty text-fg-secondary">{description}</p>}
        {actions && <div className="mt-16 flex flex-wrap items-center gap-8">{actions}</div>}
      </div>
      {accent !== undefined && <AccentArt />}
      {dismiss}
    </section>
  );
});
Announcement.displayName = "Announcement";
