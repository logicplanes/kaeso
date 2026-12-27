import { pageBoundary, usePortalContainer } from "../../utils/portal-context.js";
import {
  createContext,
  forwardRef,
  useCallback,
  useContext,
  useId,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type HTMLAttributes,
  type ReactElement,
  type ReactNode,
  type Ref,
  type RefObject,
} from "react";
import { Menu as BaseMenu } from "@base-ui/react/menu";
import { ContextMenu as BaseContextMenu } from "@base-ui/react/context-menu";
import { cn } from "../../utils/cn.js";
import { figures } from "../../utils/figures.js";
import { useLinkComponent } from "../../utils/link-provider.js";
import { Icon, type IconData } from "../icon/icon.js";
import { Kbd } from "../kbd/kbd.js";
import { icons } from "../../icons/vocabulary.js";
import { mergeRefs } from "../../utils/merge-refs.js";
import { scrollEdges } from "../../hooks/scroll-edges.js";
import { usePhoneSheet } from "../../hooks/use-phone.js";
import { openerName, PhoneLayerHead, usePopupLayer } from "../../utils/phone-layer.js";
import { usePhoneSheets } from "../../theme/theme-provider.js";
import { anchorWidthStyle, useLayoutWidth } from "../../hooks/use-layout-width.js";
import { MENU_DANGER, MENU_HINT, MENU_ICON, MENU_ITEM, MENU_LABEL, MENU_POPUP, MENU_SEPARATOR } from "./styles.js";

export const KAESO_MENU_VARIANTS = {
  item: {
    default: { classes: "", description: "An action" },
    danger: { classes: MENU_DANGER, description: "A destructive action: red, and apart from what stands before it" },
  },
  width: {
    auto: { classes: "", description: "As wide as its content, 160 to 360px (default)" },
    trigger: { classes: "w-anchor", description: "As wide as its trigger" },
    row: { classes: "min-w-menu-anchor", description: "At least as wide as the full-width row that opens it, and 220px" },
  },
  description: {
    secondary: { classes: "text-fg-secondary", description: "The second line of a rich item (default)" },
    danger: { classes: "text-danger-text", description: "A second line that warns: an organization scheduled for deletion" },
  },
} as const;
export const KAESO_MENU_DEFAULT_VARIANTS = { item: "default", width: "auto", description: "secondary" } as const;

type Side = "top" | "bottom" | "left" | "right";
type Align = "start" | "center" | "end";

export interface MenuProps {
  children: ReactNode;
  openOn?: "press" | "context" | undefined;
  open?: boolean | undefined;
  defaultOpen?: boolean | undefined;
  onOpenChange?: ((open: boolean, reason?: string) => void) | undefined;
  modal?: boolean | undefined;
  inline?: boolean | undefined;
}

interface Opener {
  /** What gets the focus back: the trigger, or what had it when a menu opened in an area. */
  ref: RefObject<HTMLElement | null>;
  area?: boolean | undefined;
  inline?: boolean | undefined;
}
const NO_OPENER: Opener = { ref: { current: null } };
const OpenerContext = createContext<Opener>(NO_OPENER);

function Root({ openOn = "press", inline = false, open = inline || undefined, defaultOpen, onOpenChange, modal = false, children }: MenuProps) {
  const ref = useRef<HTMLElement | null>(null);
  const phone = usePhoneSheet();
  const sheet = usePhoneSheets();
  const area = openOn === "context";
  const opener = useMemo(() => ({ ref, area, inline }), [area, inline]);
  const state = {
    ...(open !== undefined ? { open } : {}),
    ...(defaultOpen !== undefined ? { defaultOpen } : {}),
    onOpenChange: (o: boolean, { reason }: { reason: string }) => {
      if (area && o) {
        const at = document.activeElement;
        ref.current = at instanceof HTMLElement && at !== document.body ? at : null;
      }
      onOpenChange?.(o, reason);
    },
  };
  const content = <OpenerContext.Provider value={opener}>{children}</OpenerContext.Provider>;
  if (area) return <BaseContextMenu.Root {...state}>{content}</BaseContextMenu.Root>;
  return (
    <BaseMenu.Root {...state} modal={!inline && (modal || (phone && sheet))}>
      {content}
    </BaseMenu.Root>
  );
}
Root.displayName = "Menu";

// A row, option or cell that a roving focus took out of the tab order (-1) is still reached from the keyboard.
const FOCUSABLE =
  'a[href], button, input, select, textarea, [tabindex]:not([tabindex="-1"]), [role=row][tabindex], [role=option][tabindex], [role=gridcell][tabindex]';

function Area({ children }: { children: ReactElement }) {
  const own = useRef<HTMLDivElement | null>(null);
  const [focusable, setFocusable] = useState(false);
  useLayoutEffect(() => {
    const el = own.current;
    // Its own tabindex may be the one given here.
    setFocusable(!el?.querySelector(FOCUSABLE) && !el?.matches("a[href], button, [role=row], [role=option], [role=gridcell]"));
  }, [children]);
  return <BaseContextMenu.Trigger ref={own} render={children} {...(focusable ? { tabIndex: 0, className: "focus-ring" } : {})} />;
}

function Trigger({ children, openOnHover }: { children: ReactElement; openOnHover?: boolean | undefined }) {
  const { ref, area } = useContext(OpenerContext);
  const setRef = useCallback(
    (el: HTMLElement | null) => {
      ref.current = el;
    },
    [ref],
  );
  if (area) return <Area>{children}</Area>;
  return <BaseMenu.Trigger ref={setRef} render={children} {...(openOnHover ? { openOnHover } : {})} />;
}
Trigger.displayName = "Menu.Trigger";

export interface MenuContentProps {
  children: ReactNode;
  side?: Side | undefined;
  align?: Align | undefined;
  sideOffset?: number | undefined;
  width?: keyof typeof KAESO_MENU_VARIANTS.width | undefined;
  className?: string | undefined;
  title?: string | undefined;
  header?: ReactNode | undefined;
  footer?: ReactNode | undefined;
}

const LIST = "flex min-h-0 flex-1 flex-col overflow-y-auto overscroll-contain rounded-menu p-6 scroll-more scrollbar-quiet foot:px-10";

function framed(header: ReactNode, footer: ReactNode, head: ReactNode) {
  return function framedMenuPopup(props: HTMLAttributes<HTMLDivElement> & { ref?: Ref<HTMLDivElement> | undefined }) {
    const { role, id, "aria-labelledby": labelledBy, "aria-orientation": orientation, children, className, ...rest } = props;
    return (
      <div {...rest} className={cn(className, "overflow-hidden p-0")}>
        {head}
        {header && <div className="shrink-0 px-16 pt-12 pb-10 hairline-b-strong foot:px-20">{header}</div>}
        <div ref={scrollEdges} className={LIST}>
          <div role={role} id={id} aria-labelledby={labelledBy} aria-orientation={orientation} className="flex flex-col">
            {children}
          </div>
          {footer && <div className="px-10 pt-6 pb-4 text-caption text-fg-secondary">{footer}</div>}
        </div>
      </div>
    );
  };
}

type PopupProps = Omit<MenuContentProps, "side"> & { side?: Side | "inline-end" | undefined; alignOffset?: number | undefined };

const Popup = forwardRef<HTMLDivElement, PopupProps>(function MenuPopup(
  { children, side = "bottom", align = "start", sideOffset = 6, alignOffset = 0, width = "auto", className, title, header, footer },
  ref,
) {
  const { ref: opener, area, inline } = useContext(OpenerContext);
  const container = usePortalContainer();
  const anchored = !area && (width === "trigger" || width === "row");
  const openerWidth = useLayoutWidth(opener, anchored);
  const popup = useRef<HTMLDivElement | null>(null);
  const layer = usePopupLayer<HTMLDivElement>();
  const framing = !!(header || footer);
  const refs = useMemo(() => mergeRefs(popup, layer.ref, ref, framing ? undefined : scrollEdges), [layer.ref, ref, framing]);
  // What it is: its title, else the words of the button that opened it; a header of its own says it by itself.
  const head = layer.phone && (
    <PhoneLayerHead {...(framing ? { className: "px-20" } : {})}>{title ?? (!header && !area && openerName(opener.current))}</PhoneLayerHead>
  );
  if (inline) {
    const plate = { role: "menu", className: cn(MENU_POPUP, KAESO_MENU_VARIANTS.width[width].classes, className), children };
    return framing ? framed(header, footer, null)(plate) : <div {...plate} />;
  }
  return (
    <BaseMenu.Portal container={container}>
      <BaseMenu.Positioner
        positionMethod="fixed"
        collisionBoundary={pageBoundary()}
        // In an area it opens where the pointer is.
        {...(area ? {} : { side, align, sideOffset, alignOffset })}
        collisionPadding={8}
        className={cn("z-50 outline-none", layer.sheet && "foot:phone-sheet")}
      >
        <BaseMenu.Popup
          ref={refs}
          data-phone-layer=""
          finalFocus={() => {
            const at = document.activeElement;
            if (at && at !== document.body && !popup.current?.contains(at)) return false;
            return opener.current?.isConnected ? opener.current : true;
          }}
          tabIndex={0}
          className={cn(
            MENU_POPUP,
            !framing && "scroll-more",
            layer.sheet && ["foot:phone-sheet-popup foot:phone-plate", !framing && "foot:px-10 foot:pt-0"],
            KAESO_MENU_VARIANTS.width[width].classes,
            className,
          )}
          style={anchored ? anchorWidthStyle(openerWidth) : undefined}
          {...(framing ? { render: framed(header, footer, head) } : {})}
        >
          {!framing && head}
          {children}
        </BaseMenu.Popup>
      </BaseMenu.Positioner>
    </BaseMenu.Portal>
  );
});
Popup.displayName = "Menu.Popup";

const Content = forwardRef<HTMLDivElement, MenuContentProps>(function MenuContent(props, ref) {
  return <Popup ref={ref} {...props} />;
});
Content.displayName = "Menu.Content";

export interface MenuItemProps {
  children: ReactNode;
  icon?: IconData | undefined;
  leading?: ReactNode | undefined;
  description?: ReactNode | undefined;
  descriptionTone?: keyof typeof KAESO_MENU_VARIANTS.description | undefined;
  shortcut?: string[] | string[][] | undefined;
  hint?: ReactNode | undefined;
  variant?: keyof typeof KAESO_MENU_VARIANTS.item | undefined;
  disabled?: boolean | undefined;
  onClick?: (() => void) | undefined;
  closeOnClick?: boolean | undefined;
  className?: string | undefined;
  "data-force"?: string | undefined;
}

/** What every kind of entry shares: its look and state, and what it says. */
function useRow(
  {
    children,
    icon,
    leading,
    description,
    descriptionTone = "secondary",
    shortcut,
    hint,
    disabled,
    closeOnClick,
    className,
    "data-force": force,
  }: Omit<MenuItemProps, "variant" | "onClick">,
  own?: string,
  danger?: boolean,
) {
  const hintId = useId();
  const { inline } = useContext(OpenerContext);
  const glyph = "flex size-16 shrink-0 items-center justify-center";
  const hinted = !!(shortcut || hint);
  const row = {
    className: cn(MENU_ITEM, inline && "hover:bg-item-hover", own, className),
    ...(hinted ? { "aria-describedby": hintId } : {}),
    ...(disabled ? { disabled } : {}),
    ...(closeOnClick !== undefined ? { closeOnClick } : {}),
    ...(force ? { "data-force": force } : {}),
  };
  const content = (
    <>
      {leading || icon ? (
        <span data-menu-glyph="" className={cn(glyph, description && "self-start mt-10")}>
          {leading || (icon && <Icon icon={icon} size="sm" className={danger ? "text-danger-text forced-colors:text-current" : MENU_ICON} />)}
        </span>
      ) : (
        <span aria-hidden className="hidden size-16 shrink-0 group-has-data-menu-glyph/menu:block" />
      )}
      {description ? (
        <span className="flex min-w-0 flex-1 flex-col gap-2 py-8">
          <span className="font-medium text-pretty wrap-break-word">{children}</span>
          <span className={cn("text-small whitespace-normal", KAESO_MENU_VARIANTS.description[descriptionTone].classes)}>{description}</span>
        </span>
      ) : (
        <span className="min-w-0 flex-1 py-6 text-pretty wrap-break-word">{children}</span>
      )}
      {hinted && (
        <span id={hintId} aria-hidden className={cn(MENU_HINT, figures(hint))}>
          {hint}
          {shortcut && <Kbd keys={shortcut} tone="plain" className="foot:hidden" />}
        </span>
      )}
    </>
  );
  return { row, content };
}

const CHECK = {
  keepMounted: true,
  className: "flex size-16 shrink-0 items-center justify-center text-fg opacity-0 data-checked:opacity-100",
  children: <Icon icon={icons.check} size="sm" />,
};

const Item = forwardRef<HTMLDivElement, MenuItemProps>(function MenuItem({ variant = "default", onClick, ...props }, ref) {
  const { row, content } = useRow(props, KAESO_MENU_VARIANTS.item[variant].classes, variant === "danger");
  return (
    <BaseMenu.Item ref={ref} {...row} {...(onClick ? { onClick } : {})}>
      {content}
    </BaseMenu.Item>
  );
});
Item.displayName = "Menu.Item";

export interface MenuLinkItemProps extends Pick<
  MenuItemProps,
  "icon" | "leading" | "description" | "descriptionTone" | "shortcut" | "hint" | "children" | "className"
> {
  href: string;
  external?: boolean | undefined;
}

const LinkItem = forwardRef<HTMLAnchorElement, MenuLinkItemProps>(function MenuLinkItem({ href, external, ...props }, ref) {
  const LinkComp = useLinkComponent();
  const { row, content } = useRow({ hint: external && <Icon icon={icons.externalLink} size="xs" />, ...props }, "no-underline");
  return (
    <BaseMenu.LinkItem
      ref={ref}
      {...row}
      href={href}
      // What holds the menu may stay on the next page, and the menu would stay open over it.
      closeOnClick
      {...(external ? { target: "_blank", rel: "noopener noreferrer" } : { render: <LinkComp href={href} /> })}
    >
      {content}
    </BaseMenu.LinkItem>
  );
});
LinkItem.displayName = "Menu.LinkItem";

export interface MenuCheckboxItemProps extends Omit<MenuItemProps, "variant" | "onClick"> {
  checked?: boolean | undefined;
  defaultChecked?: boolean | undefined;
  onCheckedChange?: ((checked: boolean) => void) | undefined;
}

const CheckboxItem = forwardRef<HTMLDivElement, MenuCheckboxItemProps>(function MenuCheckboxItem(
  { checked, defaultChecked, onCheckedChange, closeOnClick = false, ...props },
  ref,
) {
  const { row, content } = useRow({ closeOnClick, ...props });
  return (
    <BaseMenu.CheckboxItem
      ref={ref}
      {...row}
      {...(checked !== undefined ? { checked } : {})}
      {...(defaultChecked !== undefined ? { defaultChecked } : {})}
      {...(onCheckedChange ? { onCheckedChange: (c: boolean) => onCheckedChange(c) } : {})}
    >
      {content}
      <BaseMenu.CheckboxItemIndicator {...CHECK} />
    </BaseMenu.CheckboxItem>
  );
});
CheckboxItem.displayName = "Menu.CheckboxItem";

const RadioGroup = forwardRef<
  HTMLDivElement,
  { value?: string | undefined; defaultValue?: string | undefined; onValueChange?: ((v: string) => void) | undefined; children: ReactNode }
>(function MenuRadioGroup({ value, defaultValue, onValueChange, children }, ref) {
  return (
    <BaseMenu.RadioGroup
      ref={ref}
      {...(value !== undefined ? { value } : {})}
      {...(defaultValue !== undefined ? { defaultValue } : {})}
      {...(onValueChange ? { onValueChange: (v: unknown) => onValueChange(String(v)) } : {})}
    >
      {children}
    </BaseMenu.RadioGroup>
  );
});
RadioGroup.displayName = "Menu.RadioGroup";

const RadioItem = forwardRef<HTMLDivElement, Omit<MenuItemProps, "variant"> & { value: string }>(function MenuRadioItem({ value, ...props }, ref) {
  const { row, content } = useRow(props);
  return (
    <BaseMenu.RadioItem ref={ref} {...row} value={value}>
      {content}
      <BaseMenu.RadioItemIndicator {...CHECK} />
    </BaseMenu.RadioItem>
  );
});
RadioItem.displayName = "Menu.RadioItem";

const Group = forwardRef<HTMLDivElement, { label?: ReactNode | undefined; children: ReactNode }>(function MenuGroup({ label, children }, ref) {
  return (
    <BaseMenu.Group ref={ref} className="flex flex-col">
      {label && <BaseMenu.GroupLabel className={MENU_LABEL}>{label}</BaseMenu.GroupLabel>}
      {children}
    </BaseMenu.Group>
  );
});
Group.displayName = "Menu.Group";

const Separator = forwardRef<HTMLDivElement>(function MenuSeparator(_props, ref) {
  return <div ref={ref} role="separator" aria-orientation="horizontal" className={MENU_SEPARATOR} />;
});
Separator.displayName = "Menu.Separator";

const Header = forwardRef<HTMLDivElement, { avatar?: ReactNode | undefined; name: ReactNode; email?: ReactNode | undefined }>(function MenuHeader(
  { avatar, name, email },
  ref,
) {
  return (
    <div ref={ref} className="flex min-w-0 items-center gap-10">
      {avatar}
      <div className="flex min-w-0 flex-col">
        <span className="text-body font-medium text-fg wrap-break-word">{name}</span>
        {email && <span className="text-small text-fg-secondary wrap-anywhere">{email}</span>}
      </div>
    </div>
  );
});
Header.displayName = "Menu.Header";

function Sub({ children, open, onOpenChange }: { children: ReactNode; open?: boolean | undefined; onOpenChange?: ((o: boolean) => void) | undefined }) {
  const ref = useRef<HTMLElement | null>(null);
  const opener = useMemo(() => ({ ref }), []);
  return (
    <BaseMenu.SubmenuRoot {...(open !== undefined ? { open } : {})} {...(onOpenChange ? { onOpenChange: (o: boolean) => onOpenChange(o) } : {})}>
      <OpenerContext.Provider value={opener}>{children}</OpenerContext.Provider>
    </BaseMenu.SubmenuRoot>
  );
}
Sub.displayName = "Menu.Sub";

const SubTrigger = forwardRef<HTMLDivElement, Omit<MenuItemProps, "shortcut" | "variant" | "onClick">>(function MenuSubTrigger(props, ref) {
  const { ref: opener } = useContext(OpenerContext);
  const refs = useMemo(() => mergeRefs<HTMLDivElement>(ref, (el) => void (opener.current = el)), [opener, ref]);
  const { row, content } = useRow({ ...props, closeOnClick: undefined }, "open:bg-item-hover");
  return (
    <BaseMenu.SubmenuTrigger ref={refs} {...row}>
      {content}
      <Icon icon={icons.chevronRight} size="sm" className="-me-2 text-fg-tertiary" />
    </BaseMenu.SubmenuTrigger>
  );
});
SubTrigger.displayName = "Menu.SubTrigger";

const SubContent = forwardRef<HTMLDivElement, Omit<MenuContentProps, "side" | "align">>(function MenuSubContent(props, ref) {
  return <Popup ref={ref} side="inline-end" align="start" sideOffset={8} alignOffset={-6} {...props} />;
});
SubContent.displayName = "Menu.SubContent";

export const Menu = Object.assign(Root, {
  Trigger,
  Content,
  Item,
  LinkItem,
  CheckboxItem,
  RadioGroup,
  RadioItem,
  Group,
  Separator,
  Header,
  Sub,
  SubTrigger,
  SubContent,
});

export const KAESO_CONTEXT_MENU_VARIANTS = {} as const;
export const KAESO_CONTEXT_MENU_DEFAULT_VARIANTS = {} as const;

const ContextRoot = (props: Pick<MenuProps, "children" | "onOpenChange">) => <Root openOn="context" {...props} />;
ContextRoot.displayName = "ContextMenu";

const ContextTrigger = forwardRef<HTMLDivElement, { children: ReactNode; className?: string | undefined; "data-force"?: string | undefined }>(
  function ContextMenuTrigger(props, ref) {
    return (
      <Trigger>
        <div ref={ref} {...props} />
      </Trigger>
    );
  },
);
ContextTrigger.displayName = "ContextMenu.Trigger";

const ContextContent = forwardRef<HTMLDivElement, Omit<MenuContentProps, "side" | "align" | "sideOffset">>(function ContextMenuContent(props, ref) {
  return <Popup ref={ref} {...props} />;
});
ContextContent.displayName = "ContextMenu.Content";

/** @deprecated The next minor release removes it; `<Menu openOn="context">`. */
export const ContextMenu = Object.assign(ContextRoot, {
  Trigger: ContextTrigger,
  Content: ContextContent,
  Item,
  LinkItem,
  CheckboxItem,
  RadioGroup,
  RadioItem,
  Group,
  Separator,
  Sub,
  SubTrigger,
  SubContent,
});
