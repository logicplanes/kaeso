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
    danger: { classes: MENU_DANGER, description: "A destructive action: red text, a red tint on highlight" },
  },
  width: {
    auto: { classes: "", description: "220–360px, from its content (default)" },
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
  open?: boolean | undefined;
  defaultOpen?: boolean | undefined;
  onOpenChange?: ((open: boolean, reason?: string) => void) | undefined;
  modal?: boolean | undefined;
}

const NO_TRIGGER: RefObject<HTMLElement | null> = { current: null };
const TriggerContext = createContext<RefObject<HTMLElement | null> | null>(null);

function Root({ open, defaultOpen, onOpenChange, modal = false, children }: MenuProps) {
  const trigger = useRef<HTMLElement | null>(null);
  const phone = usePhoneSheet();
  const sheet = usePhoneSheets();
  return (
    <BaseMenu.Root
      {...(open !== undefined ? { open } : {})}
      {...(defaultOpen !== undefined ? { defaultOpen } : {})}
      {...(onOpenChange ? { onOpenChange: (o: boolean, details: BaseMenu.Root.ChangeEventDetails) => onOpenChange(o, details.reason) } : {})}
      modal={modal || (phone && sheet)}
    >
      <TriggerContext.Provider value={trigger}>{children}</TriggerContext.Provider>
    </BaseMenu.Root>
  );
}
Root.displayName = "Menu";

function Trigger({ children, openOnHover }: { children: ReactElement; openOnHover?: boolean | undefined }) {
  const trigger = useContext(TriggerContext);
  const setTrigger = useCallback(
    (el: HTMLElement | null) => {
      if (trigger) trigger.current = el;
    },
    [trigger],
  );
  return <BaseMenu.Trigger ref={setTrigger} render={children} {...(openOnHover ? { openOnHover } : {})} />;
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

function framed(header: ReactNode, footer: ReactNode, head: ReactNode) {
  return function framedMenuPopup(props: HTMLAttributes<HTMLDivElement> & { ref?: Ref<HTMLDivElement> | undefined }) {
    const { role, id, "aria-labelledby": labelledBy, "aria-orientation": orientation, children, className, ...rest } = props;
    return (
      <div {...rest} className={cn(className, "overflow-hidden p-0")}>
        <div
          ref={scrollEdges}
          className={cn("flex min-h-0 flex-1 flex-col overflow-y-auto overscroll-contain rounded-menu p-6 scroll-more scrollbar-quiet", !!head && "px-10 pt-0")}
        >
          {head}
          {header && <div className="-mx-6 mb-6 px-16 pt-6 pb-10 hairline-b-strong foot:-mx-10 foot:px-20">{header}</div>}
          <div role={role} id={id} aria-labelledby={labelledBy} aria-orientation={orientation} className="flex flex-col">
            {children}
          </div>
          {footer && <div className="px-10 pt-6 pb-4 text-caption text-fg-tertiary">{footer}</div>}
        </div>
      </div>
    );
  };
}

const Popup = forwardRef<HTMLDivElement, MenuContentProps & { alignOffset?: number | undefined }>(function MenuPopup(
  { children, side = "bottom", align = "start", sideOffset = 6, alignOffset = 0, width = "auto", className, title, header, footer },
  ref,
) {
  const trigger = useContext(TriggerContext);
  const anchored = width === "trigger" || width === "row";
  const triggerWidth = useLayoutWidth(trigger ?? NO_TRIGGER, anchored && !!trigger);
  const popup = useRef<HTMLDivElement | null>(null);
  const layer = usePopupLayer<HTMLDivElement>();
  const framing = !!(header || footer);
  const refs = useMemo(() => mergeRefs(popup, layer.ref, ref, framing ? undefined : scrollEdges), [layer.ref, ref, framing]);
  // What it is: its title, else the words of the button that opened it; a header of its own says it by itself.
  const head = layer.phone && <PhoneLayerHead>{title ?? (!header && openerName(trigger?.current))}</PhoneLayerHead>;
  return (
    <BaseMenu.Portal container={usePortalContainer()}>
      <BaseMenu.Positioner
        positionMethod="fixed"
        collisionBoundary={pageBoundary()}
        side={side}
        align={align}
        sideOffset={sideOffset}
        alignOffset={alignOffset}
        collisionPadding={8}
        className={cn("z-50 outline-none", layer.sheet && "foot:phone-sheet")}
      >
        <BaseMenu.Popup
          ref={refs}
          data-phone-layer=""
          finalFocus={() => {
            const at = document.activeElement;
            if (at && at !== document.body && !popup.current?.contains(at)) return false;
            return trigger?.current?.isConnected ? trigger.current : true;
          }}
          tabIndex={0}
          className={cn(
            MENU_POPUP,
            !framing && "scroll-more",
            layer.sheet && "foot:phone-sheet-popup foot:phone-plate foot:px-10 foot:pt-0",
            KAESO_MENU_VARIANTS.width[width].classes,
            className,
          )}
          style={anchored ? anchorWidthStyle(triggerWidth) : undefined}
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

function ItemContent({
  icon,
  leading,
  description,
  descriptionTone = "secondary",
  shortcut,
  hint,
  children,
  danger,
  hintId,
}: Pick<MenuItemProps, "icon" | "leading" | "description" | "descriptionTone" | "shortcut" | "hint" | "children"> & {
  danger?: boolean | undefined;
  hintId?: string | undefined;
}) {
  return (
    <>
      {leading ? (
        <span data-menu-glyph="" className={cn("flex size-16 shrink-0 items-center justify-center", description && "self-start mt-10")}>
          {leading}
        </span>
      ) : icon ? (
        <span data-menu-glyph="" className={cn("flex size-16 shrink-0", description && "self-start mt-10")}>
          <Icon icon={icon} size="sm" className={danger ? "text-danger-text forced-colors:text-current" : MENU_ICON} />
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
      {(shortcut || hint) && (
        <span id={hintId} aria-hidden className={cn(MENU_HINT, figures(hint))}>
          {hint}
          {shortcut && <Kbd keys={shortcut} tone="plain" className="foot:hidden" />}
        </span>
      )}
    </>
  );
}

const Item = forwardRef<HTMLDivElement, MenuItemProps>(function MenuItem(
  {
    children,
    icon,
    leading,
    description,
    descriptionTone,
    shortcut,
    hint,
    variant = "default",
    disabled,
    onClick,
    closeOnClick,
    className,
    "data-force": force,
  },
  ref,
) {
  const hintId = useId();
  return (
    <BaseMenu.Item
      ref={ref}
      {...(shortcut || hint ? { "aria-describedby": hintId } : {})}
      {...(disabled ? { disabled } : {})}
      {...(onClick ? { onClick } : {})}
      {...(closeOnClick !== undefined ? { closeOnClick } : {})}
      {...(force ? { "data-force": force } : {})}
      className={cn(MENU_ITEM, KAESO_MENU_VARIANTS.item[variant].classes, className)}
    >
      <ItemContent
        icon={icon}
        leading={leading}
        description={description}
        descriptionTone={descriptionTone}
        shortcut={shortcut}
        hint={hint}
        danger={variant === "danger"}
        hintId={hintId}
      >
        {children}
      </ItemContent>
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

const LinkItem = forwardRef<HTMLAnchorElement, MenuLinkItemProps>(function MenuLinkItem(
  { children, href, external, icon, leading, description, descriptionTone, shortcut, hint, className },
  ref,
) {
  const LinkComp = useLinkComponent();
  const hintId = useId();
  return (
    <BaseMenu.LinkItem
      ref={ref}
      {...(shortcut || hint ? { "aria-describedby": hintId } : {})}
      href={href}
      // What holds the menu may stay on the next page, and the menu would stay open over it.
      closeOnClick
      {...(external ? { target: "_blank", rel: "noopener noreferrer" } : { render: <LinkComp href={href} /> })}
      className={cn(MENU_ITEM, "no-underline", className)}
    >
      <ItemContent
        icon={icon}
        leading={leading}
        description={description}
        descriptionTone={descriptionTone}
        shortcut={shortcut}
        hint={hint ?? (external ? <Icon icon={icons.externalLink} size="xs" /> : undefined)}
        hintId={hintId}
      >
        {children}
      </ItemContent>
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
  {
    children,
    icon,
    leading,
    description,
    descriptionTone,
    shortcut,
    hint,
    checked,
    defaultChecked,
    onCheckedChange,
    disabled,
    closeOnClick = false,
    className,
  },
  ref,
) {
  const hintId = useId();
  return (
    <BaseMenu.CheckboxItem
      ref={ref}
      {...(shortcut || hint ? { "aria-describedby": hintId } : {})}
      {...(checked !== undefined ? { checked } : {})}
      {...(defaultChecked !== undefined ? { defaultChecked } : {})}
      {...(onCheckedChange ? { onCheckedChange: (c: boolean) => onCheckedChange(c) } : {})}
      {...(disabled ? { disabled } : {})}
      closeOnClick={closeOnClick}
      className={cn(MENU_ITEM, className)}
    >
      <ItemContent icon={icon} leading={leading} description={description} descriptionTone={descriptionTone} shortcut={shortcut} hint={hint} hintId={hintId}>
        {children}
      </ItemContent>
      <BaseMenu.CheckboxItemIndicator keepMounted className="flex size-16 shrink-0 items-center justify-center text-fg opacity-0 data-checked:opacity-100">
        <Icon icon={icons.check} size="sm" />
      </BaseMenu.CheckboxItemIndicator>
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

const RadioItem = forwardRef<HTMLDivElement, Omit<MenuItemProps, "variant"> & { value: string }>(function MenuRadioItem(
  { children, value, icon, leading, description, descriptionTone, shortcut, hint, disabled, closeOnClick, className },
  ref,
) {
  const hintId = useId();
  return (
    <BaseMenu.RadioItem
      ref={ref}
      {...(shortcut || hint ? { "aria-describedby": hintId } : {})}
      value={value}
      {...(disabled ? { disabled } : {})}
      {...(closeOnClick !== undefined ? { closeOnClick } : {})}
      className={cn(MENU_ITEM, className)}
    >
      <ItemContent icon={icon} leading={leading} description={description} descriptionTone={descriptionTone} shortcut={shortcut} hint={hint} hintId={hintId}>
        {children}
      </ItemContent>
      <BaseMenu.RadioItemIndicator keepMounted className="flex size-16 shrink-0 items-center justify-center text-fg opacity-0 data-checked:opacity-100">
        <Icon icon={icons.check} size="sm" />
      </BaseMenu.RadioItemIndicator>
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
    <div ref={ref} className="flex min-w-0 items-center gap-10 px-10 pt-8 pb-10">
      {avatar}
      <div className="flex min-w-0 flex-col">
        <span className="text-body font-semibold text-fg wrap-break-word">{name}</span>
        {email && <span className="text-caption font-regular text-fg-secondary wrap-anywhere">{email}</span>}
      </div>
    </div>
  );
});
Header.displayName = "Menu.Header";

function Sub({ children, open, onOpenChange }: { children: ReactNode; open?: boolean | undefined; onOpenChange?: ((o: boolean) => void) | undefined }) {
  const trigger = useRef<HTMLElement | null>(null);
  return (
    <BaseMenu.SubmenuRoot {...(open !== undefined ? { open } : {})} {...(onOpenChange ? { onOpenChange: (o: boolean) => onOpenChange(o) } : {})}>
      <TriggerContext.Provider value={trigger}>{children}</TriggerContext.Provider>
    </BaseMenu.SubmenuRoot>
  );
}
Sub.displayName = "Menu.Sub";

const SubTrigger = forwardRef<HTMLDivElement, Omit<MenuItemProps, "shortcut" | "variant" | "onClick">>(function MenuSubTrigger(
  { children, icon, leading, description, descriptionTone, hint, disabled, className },
  ref,
) {
  const trigger = useContext(TriggerContext);
  const setRef = useCallback(
    (el: HTMLDivElement | null) => {
      if (trigger) trigger.current = el;
      if (typeof ref === "function") ref(el);
      else if (ref) ref.current = el;
    },
    [trigger, ref],
  );
  const hintId = useId();
  return (
    <BaseMenu.SubmenuTrigger
      ref={setRef}
      {...(disabled ? { disabled } : {})}
      {...(hint ? { "aria-describedby": hintId } : {})}
      className={cn(MENU_ITEM, "open:bg-item-hover", className)}
    >
      <ItemContent icon={icon} leading={leading} description={description} descriptionTone={descriptionTone} hint={hint} hintId={hintId}>
        {children}
      </ItemContent>
      <Icon icon={icons.chevronRight} size="sm" className="-mr-2 text-fg-tertiary" />
    </BaseMenu.SubmenuTrigger>
  );
});
SubTrigger.displayName = "Menu.SubTrigger";

const SubContent = forwardRef<HTMLDivElement, Omit<MenuContentProps, "side" | "align">>(function MenuSubContent(props, ref) {
  return <Popup ref={ref} side="right" align="start" sideOffset={8} alignOffset={-6} {...props} />;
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

// A row, option or cell that a roving focus took out of the tab order (-1) is still reached from the keyboard.
const FOCUSABLE =
  'a[href], button, input, select, textarea, [tabindex]:not([tabindex="-1"]), [role=row][tabindex], [role=option][tabindex], [role=gridcell][tabindex]';

function ContextRoot({ children, onOpenChange }: { children: ReactNode; onOpenChange?: ((open: boolean) => void) | undefined }) {
  const opener = useRef<HTMLElement | null>(null);
  return (
    <BaseContextMenu.Root
      onOpenChange={(o: boolean) => {
        if (o) {
          const at = document.activeElement;
          opener.current = at instanceof HTMLElement && at !== document.body ? at : null;
        }
        onOpenChange?.(o);
      }}
    >
      <TriggerContext.Provider value={opener}>{children}</TriggerContext.Provider>
    </BaseContextMenu.Root>
  );
}
ContextRoot.displayName = "ContextMenu";
const ContextTrigger = forwardRef<HTMLDivElement, { children: ReactNode; className?: string | undefined; "data-force"?: string | undefined }>(
  function ContextMenuTrigger({ children, className, "data-force": force }, ref) {
    const own = useRef<HTMLDivElement | null>(null);
    const [focusable, setFocusable] = useState(false);
    useLayoutEffect(() => {
      setFocusable(!own.current?.querySelector(FOCUSABLE));
    }, [children]);
    return (
      <BaseContextMenu.Trigger
        ref={(el: HTMLDivElement | null) => {
          own.current = el;
          if (typeof ref === "function") ref(el);
          else if (ref) ref.current = el;
        }}
        {...(focusable ? { tabIndex: 0 } : {})}
        {...(force ? { "data-force": force } : {})}
        className={cn(focusable && "focus-ring", className)}
      >
        {children}
      </BaseContextMenu.Trigger>
    );
  },
);
ContextTrigger.displayName = "ContextMenu.Trigger";
const ContextContent = forwardRef<HTMLDivElement, Omit<MenuContentProps, "side" | "align" | "sideOffset">>(function ContextMenuContent(
  { children, className, title, header, footer, width = "auto" },
  ref,
) {
  const opener = useContext(TriggerContext);
  const popup = useRef<HTMLDivElement | null>(null);
  const layer = usePopupLayer<HTMLDivElement>();
  const framing = !!(header || footer);
  const refs = useMemo(() => mergeRefs(popup, layer.ref, ref, framing ? undefined : scrollEdges), [layer.ref, ref, framing]);
  const head = layer.phone && <PhoneLayerHead>{title}</PhoneLayerHead>;
  return (
    <BaseContextMenu.Portal container={usePortalContainer()}>
      <BaseContextMenu.Positioner
        positionMethod="fixed"
        collisionBoundary={pageBoundary()}
        collisionPadding={8}
        className={cn("z-50 outline-none", layer.sheet && "foot:phone-sheet")}
      >
        <BaseContextMenu.Popup
          ref={refs}
          data-phone-layer=""
          finalFocus={() => {
            const at = document.activeElement;
            if (at && at !== document.body && !popup.current?.contains(at)) return false;
            return opener?.current?.isConnected ? opener.current : true;
          }}
          tabIndex={0}
          className={cn(
            MENU_POPUP,
            !framing && "scroll-more",
            layer.sheet && "foot:phone-sheet-popup foot:phone-plate foot:px-10 foot:pt-0",
            KAESO_MENU_VARIANTS.width[width].classes,
            className,
          )}
          {...(framing ? { render: framed(header, footer, head) } : {})}
        >
          {!framing && head}
          {children}
        </BaseContextMenu.Popup>
      </BaseContextMenu.Positioner>
    </BaseContextMenu.Portal>
  );
});
ContextContent.displayName = "ContextMenu.Content";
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
