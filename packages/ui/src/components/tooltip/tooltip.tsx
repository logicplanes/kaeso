import {
  forwardRef,
  isValidElement,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
  type FocusEvent,
  type PointerEvent,
  type ReactElement,
  type ReactNode,
} from "react";
import { createPortal } from "react-dom";
import { usePortalContainer } from "../../utils/portal-context.js";
import { joinIds } from "../../utils/hidden-description.js";
import { cn } from "../../utils/cn.js";
import { lazyModule, useLazyModuleRetried } from "../../utils/lazy-module.js";
import { HandedTrigger, triggerPropsStore, type TriggerPropsStore } from "./trigger-props.js";
import { Kbd } from "../kbd/kbd.js";

export const KAESO_TOOLTIP_VARIANTS = {
  side: {
    top: { classes: "", description: "Above the trigger (default)" },
    bottom: { classes: "", description: "Below the trigger" },
    left: { classes: "", description: "Left of the trigger" },
    right: { classes: "", description: "Right of the trigger" },
  },
  shape: {
    pill: {
      classes: "rounded-pill h-28 px-12 whitespace-nowrap",
      description: "Single line: a pill (default)",
    },
    multiline: {
      classes: "rounded-tooltip px-12 py-8 max-w-280 text-pretty wrap-anywhere",
      description: "Several lines: radius 8, max 280px",
    },
  },
} as const;
export const KAESO_TOOLTIP_DEFAULT_VARIANTS = { side: "top", shape: "pill" } as const;

export interface TooltipProps {
  content: ReactNode;
  shortcut?: string[] | string[][] | undefined;
  children: ReactElement;
  side?: keyof typeof KAESO_TOOLTIP_VARIANTS.side | undefined;
  shape?: keyof typeof KAESO_TOOLTIP_VARIANTS.shape | undefined;
  open?: boolean | undefined;
  defaultOpen?: boolean | undefined;
  onOpenChange?: ((open: boolean) => void) | undefined;
  disabled?: boolean | undefined;
  delay?: number | undefined;
  sideOffset?: number | undefined;
}

const tooltipRoot = lazyModule(() => import("./tooltip-root.js"), { base: () => import.meta.url });

const words = (text: string | null | undefined) => (text ?? "").replace(/\s+/g, " ").trim().toLowerCase();

// What is hidden from screen readers, such as a picture's initials, is no part of what they read.
function readText(el: Element): string {
  if (!el.querySelector("[aria-hidden=true]")) return el.textContent ?? "";
  const read = el.cloneNode(true) as Element;
  for (const hidden of read.querySelectorAll("[aria-hidden=true]")) hidden.remove();
  return read.textContent ?? "";
}

function accessibleName(el: Element): string {
  const labelledBy = el.getAttribute("aria-labelledby");
  if (labelledBy)
    return labelledBy
      .split(/\s+/)
      .map((id) => el.ownerDocument.getElementById(id)?.textContent ?? "")
      .join(" ");
  return el.getAttribute("aria-label") ?? readText(el);
}

interface OwnDescription {
  "aria-describedby"?: string | undefined;
  "aria-description"?: string | undefined;
}

function ownDescription(doc: Document, own: OwnDescription): string {
  const ids = (own["aria-describedby"] ?? "").split(/\s+/).filter(Boolean);
  if (!ids.length) return own["aria-description"] ?? "";
  return ids.map((id) => doc.getElementById(id)?.textContent ?? "").join(" ");
}

function useDescription(content: ReactNode, store: TriggerPropsStore, off: boolean, own: OwnDescription) {
  const id = useId();
  const container = usePortalContainer();
  const node = useRef<HTMLSpanElement>(null);
  const [mounted, setMounted] = useState(false);
  const [describes, setDescribes] = useState(false);
  const plain = typeof content === "string" || typeof content === "number" ? String(content) : null;
  // aria-describedby overrides aria-description, so only a trigger without its own describedby can take plain text as an attribute.
  const asAttribute = plain !== null && !own["aria-describedby"];
  // A disabled tooltip describes nothing, so it skips the render this would cost; table cells hold hundreds of them.
  useEffect(() => {
    if (!off) setMounted(true);
  }, [off]);
  const { "aria-describedby": describedBy, "aria-description": description } = own;
  useLayoutEffect(() => {
    const trigger = store.element();
    const text = words(plain ?? node.current?.textContent);
    const next =
      !off &&
      !!trigger &&
      text !== "" &&
      text !== words(accessibleName(trigger)) &&
      !words(ownDescription(trigger.ownerDocument, { "aria-describedby": describedBy, "aria-description": description })).includes(text);
    if (next !== describes) setDescribes(next);
  }, [plain, off, mounted, content, describes, store, describedBy, description]);
  const hidden =
    mounted && (plain === null || (describes && !asAttribute)) && typeof document !== "undefined"
      ? createPortal(
          <span ref={node} id={id} hidden>
            {content}
          </span>,
          container ?? document.body,
        )
      : null;
  if (!describes) return { props: undefined, node: hidden };
  return { props: asAttribute ? { "aria-description": plain } : { "aria-describedby": joinIds(own["aria-describedby"], id) }, node: hidden };
}

export function Tooltip(props: TooltipProps) {
  const [mod, retry] = useLazyModuleRetried(tooltipRoot, true);
  const [store] = useState(triggerPropsStore);
  const own = (isValidElement(props.children) ? props.children.props : {}) as OwnDescription & {
    onPointerEnter?: ((e: PointerEvent<Element>) => void) | undefined;
    onFocus?: ((e: FocusEvent<Element>) => void) | undefined;
  };
  const description = useDescription(props.content, store, !!props.disabled, own);
  if (!isValidElement(props.children)) return props.children;
  const describedBy = description.props;
  const retryOnIntent = mod
    ? describedBy
    : {
        ...describedBy,
        onPointerEnter: (e: PointerEvent<Element>) => {
          own.onPointerEnter?.(e);
          retry();
        },
        onFocus: (e: FocusEvent<Element>) => {
          own.onFocus?.(e);
          retry();
        },
      };
  return (
    <>
      <HandedTrigger store={store} merge={mod?.mergeTriggerProps} extra={retryOnIntent}>
        {props.children}
      </HandedTrigger>
      {description.node}
      {/* A disabled tooltip never opens, so it mounts none of the popup machinery: text that might be cut off (every table cell) and every
          pill button keep one here until they need it. The trigger stays the same element when it turns on or off, as it does when the code loads. */}
      {mod && !props.disabled && <mod.TooltipRoot {...props} triggerProps={store} />}
    </>
  );
}
Tooltip.displayName = "Tooltip";

export interface TooltipSurfaceProps {
  children: ReactNode;
  shortcut?: string[] | string[][] | undefined;
  shape?: keyof typeof KAESO_TOOLTIP_VARIANTS.shape | undefined;
}

export const TooltipSurface = forwardRef<HTMLDivElement, TooltipSurfaceProps>(function TooltipSurface({ children, shortcut, shape = "pill" }, ref) {
  return (
    <div
      ref={ref}
      role="tooltip"
      data-theme="dark"
      className={cn("inline-flex items-center gap-8 bg-tooltip text-small font-medium text-fg shadow-xs", KAESO_TOOLTIP_VARIANTS.shape[shape].classes)}
    >
      <span>{children}</span>
      {shortcut && <Kbd keys={shortcut} />}
    </div>
  );
});
TooltipSurface.displayName = "TooltipSurface";
