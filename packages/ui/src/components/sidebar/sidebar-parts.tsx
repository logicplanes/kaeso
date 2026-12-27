import { forwardRef, useContext, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { cn } from "../../utils/cn.js";
import { useLinkComponent } from "../../utils/link-provider.js";
import { showsText, useHiddenDescription } from "../../utils/hidden-description.js";
import { useUiText } from "../../i18n/context.js";
import { icons } from "../../icons/vocabulary.js";
import { Icon } from "../icon/icon.js";
import { Tooltip } from "../tooltip/tooltip.js";
import { BarCtx, LazyMenu, SIDEBAR_ROW, useCut, useLayout } from "./sidebar-state.js";

export const KAESO_SIDEBAR_VARIANTS = {
  mode: {
    expanded: { classes: "w-(--k-sidebar-width)", description: "248px by default, resizable between 232 and 280" },
    rail: { classes: "w-60", description: "60px: icons only, labels in tooltips" },
  },
  item: {
    default: { classes: "text-fg hover:bg-fill-2 active:bg-fill-3", description: "A page: a 30px row, with its icon on the column of the headings" },
    word: {
      classes: "text-fg-secondary hover:bg-fill-2 hover:text-fg active:bg-fill-3",
      description: "A page without an icon under a heading: grey, so that the heading leads",
    },
    active: { classes: "bg-fill-3 text-fg", description: "The current page: the row and its icon filled, one step more than under the pointer" },
  },
  caption: {
    secondary: { classes: "text-fg-secondary", description: "A quiet second line under the switcher's label (default)" },
    danger: { classes: "text-danger-text", description: "A second line that warns: the organization is scheduled for deletion" },
  },
} as const;
export const KAESO_SIDEBAR_DEFAULT_VARIANTS = { mode: "expanded", item: "default", caption: "secondary" } as const;

export interface SidebarSwitcherProps {
  avatar: ReactNode;
  label: ReactNode;
  trailing?: ReactNode | undefined;
  caption?: ReactNode | undefined;
  captionTone?: keyof typeof KAESO_SIDEBAR_VARIANTS.caption | undefined;
  children: ReactNode;
  header?: ReactNode | undefined;
  footer?: ReactNode | undefined;
  /** Where the menu opens: above a switcher at the foot, below one at the top. */
  side?: "top" | "bottom" | undefined;
  "aria-label"?: string | undefined;
  className?: string | undefined;
  "data-force"?: string | undefined;
}

export const Switcher = forwardRef<HTMLButtonElement, SidebarSwitcherProps>(function SidebarSwitcher(
  {
    avatar,
    label,
    trailing,
    caption,
    captionTone = "secondary",
    children,
    header,
    footer,
    side = "top",
    "aria-label": ariaLabel,
    className,
    "data-force": force,
  },
  ref,
) {
  const { rail } = useLayout();
  const bar = useContext(BarCtx);
  const t = useUiText();
  const hasCaption = showsText(caption);
  const named = showsText(label);
  const hint = ariaLabel ?? t("sidebar.switchOrOpenSettings", "Switch or open settings");
  const purpose = useHiddenDescription(named ? hint : undefined);
  return (
    <>
      <LazyMenu
        side={bar ? "bottom" : side}
        header={header}
        footer={footer}
        trigger={
          <button
            ref={ref}
            type="button"
            {...(named ? { "aria-describedby": purpose.id } : { "aria-label": hint })}
            {...(force ? { "data-force": force } : {})}
            className={cn(
              "group/sw flex h-36 min-w-0 cursor-pointer items-center gap-8 rounded-sidebar pe-8 text-start text-body font-medium text-fg transition-control hover:bg-fill-2 active:bg-fill-3 open:bg-fill-2 focus-ring-inset coarse:h-44",
              bar ? "max-w-full ps-12" : "w-full ps-8",
              hasCaption && !rail && "h-44",
              rail && "justify-center px-0",
              className,
            )}
          >
            <span className="relative flex size-16 shrink-0 items-center justify-center">
              {avatar}
              {rail && hasCaption && captionTone === "danger" && (
                <Icon icon={icons.warning} size="xs" className="absolute -right-6 -bottom-6 rounded-pill bg-panel text-danger-text" />
              )}
            </span>
            {!rail && <SwitcherName label={label} caption={hasCaption ? caption : undefined} captionTone={captionTone} bar={bar} />}
            {rail && named && <span className="sr-only">{label}</span>}
            {rail && hasCaption && <span className="sr-only">{caption}</span>}
            {!rail && trailing}
            {!rail && <Icon icon={icons.unfold} size="xs" className="shrink-0 text-fg-tertiary transition-control group-hover/sw:text-fg-secondary" />}
          </button>
        }
      >
        {children}
      </LazyMenu>
      {purpose.node}
    </>
  );
});
Switcher.displayName = "SidebarSwitcher";

function SwitcherName({
  label,
  caption,
  captionTone,
  bar,
}: {
  label: ReactNode;
  caption: ReactNode | undefined;
  captionTone: keyof typeof KAESO_SIDEBAR_VARIANTS.caption;
  bar: boolean;
}) {
  const name = useRef<HTMLSpanElement>(null);
  const under = useRef<HTMLSpanElement>(null);
  const column = useRef<HTMLSpanElement>(null);
  const cut = useCut(name, true);
  const captionCut = useCut(under, caption !== undefined);
  const shown = cut || captionCut;
  const [past, setPast] = useState(0);
  // The whole name opens beside the switcher, past its chevron, rather than over it; in the phone bar, below its edge.
  useLayoutEffect(() => {
    const anchor = (caption === undefined ? name : column).current;
    const button = anchor?.closest("button");
    if (!shown || !anchor || !button) return;
    const [own, text] = [button.getBoundingClientRect(), anchor.getBoundingClientRect()];
    setPast(Math.max(0, bar ? own.bottom - text.bottom : own.right - text.right));
  }, [shown, caption, bar]);
  const side = bar ? "bottom" : "right";
  if (caption === undefined) {
    return (
      <Tooltip content={label} side={side} sideOffset={8 + past} disabled={!shown}>
        <span ref={name} className={cn("min-w-0 truncate", !bar && "flex-1")}>
          {label}
        </span>
      </Tooltip>
    );
  }
  return (
    <Tooltip
      content={
        <span className="flex flex-col gap-2">
          <span>{label}</span>
          <span className="font-regular text-fg-secondary">{caption}</span>
        </span>
      }
      side={side}
      sideOffset={8 + past}
      disabled={!shown}
    >
      <span ref={column} className={cn("flex min-w-0 flex-col", !bar && "flex-1")}>
        <span ref={name} className="truncate">
          {label}
        </span>
        <span ref={under} className={cn("truncate text-caption font-regular", KAESO_SIDEBAR_VARIANTS.caption[captionTone].classes)}>
          {caption}
        </span>
      </span>
    </Tooltip>
  );
}

export const BackLink = forwardRef<HTMLAnchorElement, { href: string; children?: ReactNode | undefined; className?: string | undefined }>(
  function SidebarBackLink({ href, children, className }, ref) {
    const { rail } = useLayout();
    const bar = useContext(BarCtx);
    const LinkComp = useLinkComponent();
    const t = useUiText();
    const label = children ?? t("sidebar.backToApp", "Back to app");
    const link = (
      <LinkComp
        ref={ref}
        href={href}
        className={cn(
          "group/back",
          SIDEBAR_ROW,
          bar ? "max-w-full px-12" : "w-full",
          KAESO_SIDEBAR_VARIANTS.item.word.classes,
          rail && "justify-center px-0",
          className,
        )}
      >
        <Icon icon={icons.chevronLeft} size="sm" className="text-fg-secondary transition-control group-hover/back:text-fg" />
        <span className={rail ? "sr-only" : "min-w-0 truncate"}>{label}</span>
      </LinkComp>
    );
    return rail ? (
      <Tooltip content={label} side="right">
        {link}
      </Tooltip>
    ) : (
      link
    );
  },
);
BackLink.displayName = "SidebarBackLink";
