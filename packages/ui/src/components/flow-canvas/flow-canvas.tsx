import {
  forwardRef,
  useCallback,
  useEffect,
  useId,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type CSSProperties,
  type HTMLAttributes,
  type KeyboardEvent,
  type PointerEvent,
  type ReactNode,
} from "react";
import { cn } from "../../utils/cn.js";
import { mergeRefs } from "../../utils/merge-refs.js";
import { observeResize } from "../../utils/observe-resize.js";
import { useCutOff } from "../../hooks/use-cut-off.js";
import { useScrollFadeX } from "../../hooks/use-scroll-fade.js";
import { useUiText } from "../../i18n/context.js";
import { icons } from "../../icons/vocabulary.js";
import { Button } from "../button/button.js";
import { Menu } from "../menu/menu.js";
import { Status } from "../status/status.js";
import { Tooltip } from "../tooltip/tooltip.js";
import { FlowPanel } from "./flow-workspace.js";
import { NODE_W, layoutFlow, type FlowCanvasEdge, type FlowCanvasNode, type FlowLayout, type Placed, type Wire } from "./layout.js";
import { WithInspector } from "./with-inspector.js";

const WIRE_TONE: Record<NonNullable<FlowCanvasEdge["tone"]>, string> = {
  success: "var(--k-success-text)",
  warning: "var(--k-warning-text)",
  danger: "var(--k-danger-text)",
};

const NODE_RING = { danger: "ring-invalid", warning: "ring-warning", success: "ring-success", neutral: undefined } as const;

export type { FlowCanvasEdge, FlowCanvasNode, FlowCanvasStatus } from "./layout.js";

export const KAESO_FLOW_CANVAS_VARIANTS = {
  background: {
    side: { classes: "bg-side", description: "The quiet ground, on which the steps stand out (default)" },
    plain: { classes: "bg-panel", description: "The page's own ground, for a route in a text or in a frame of its own" },
    dots: { classes: "bg-side", description: "Deprecated: the same as `side`; the next minor release removes it" },
  },
} as const;
export const KAESO_FLOW_CANVAS_DEFAULT_VARIANTS = { background: "side" } as const;

export interface FlowCanvasSlot {
  edge: string;
  insert: boolean;
}

export interface FlowCanvasProps {
  root: FlowCanvasNode;
  "aria-label": string;
  selected?: string | null | undefined;
  onSelect?: ((id: string | null) => void) | undefined;
  addMenu?: ((slot: FlowCanvasSlot) => ReactNode) | undefined;
  nodeActions?: ((id: string) => ReactNode) | undefined;
  onDelete?: ((id: string) => void) | undefined;
  trace?: readonly string[] | undefined;
  busy?: boolean | undefined;
  readOnly?: boolean | undefined;
  inspector?: ReactNode | undefined;
  inspectorLabel?: string | undefined;
  background?: keyof typeof KAESO_FLOW_CANVAS_VARIANTS.background | undefined;
  className?: string | undefined;
}

interface View {
  x: number;
  y: number;
  k: number;
}

const LEVELS = [0.25, 0.33, 0.5, 0.67, 0.8, 1, 1.2, 1.5] as const;
const MIN_K = 0.25;
const MAX_K = 1.5;
/** The first view shows the whole route where its words can still be read at that size, and else its start; "Fit to view" shows all of it. */
const READABLE_K = 0.8;
/** On a phone the start of a larger route is nearly full size, so its buttons take a finger. */
const PHONE_START_K = 0.9;
const PHONE = 640;
const EDGE = 24;
const PHONE_EDGE = 16;
/** The zoom buttons and the room around them, which a route that fits doesn't reach. */
const FOOT = 72;
/** As much of the route as stays in sight wherever it is dragged. */
const HOLD = 64;
const LINE = 16;
const DRAG = 4;

interface Size {
  w: number;
  h: number;
}

const clamp = (n: number, lo: number, hi: number) => Math.min(Math.max(n, lo), hi);
const clampK = (k: number) => clamp(k, MIN_K, MAX_K);
const stepped = (k: number, dir: 1 | -1): number =>
  dir > 0 ? (LEVELS.find((l) => l > k + 0.001) ?? MAX_K) : ([...LEVELS].reverse().find((l) => l < k - 0.001) ?? MIN_K);
const round = (n: number) => Math.round(n * 100) / 100;

const edgeOf = (width: number) => (width < PHONE ? PHONE_EDGE : EDGE);

function fitView(b: FlowLayout["bounds"], { w, h }: Size, whole: boolean): View {
  const edge = edgeOf(w);
  const room = w - 2 * edge;
  const all = room > 0 && h > 0 ? Math.min(1, room / (b.maxX - b.minX), (h - edge - FOOT) / (b.maxY - b.minY)) : 1;
  const k = whole ? Math.max(all, MIN_K) : all >= READABLE_K ? all : w < PHONE ? PHONE_START_K : READABLE_K;
  // A route wider than the view shows its start in the middle, as far as its steps reach to both sides.
  const x = k * (b.maxX - b.minX) <= room ? w / 2 - (k * (b.minX + b.maxX)) / 2 : clamp(w / 2, w - edge - k * b.maxX, edge - k * b.minX);
  // Whole pixels, so a step's edges stay crisp at 100%.
  return { k, x: Math.round(x), y: Math.round(edge - b.minY * k) };
}

/** `v` moved by a wheel: as far as the route reaches, so over a route that is all in sight the page scrolls. */
function scrolled(v: View, b: FlowLayout["bounds"], { w, h }: Size, dx: number, dy: number): View {
  const edge = edgeOf(w);
  return {
    k: v.k,
    x: round(clamp(v.x - dx, Math.min(v.x, w - edge - v.k * b.maxX), Math.max(v.x, edge - v.k * b.minX))),
    y: round(clamp(v.y - dy, Math.min(v.y, h - FOOT - v.k * b.maxY), Math.max(v.y, edge - v.k * b.minY))),
  };
}

function inSight(v: View, b: FlowLayout["bounds"], { w, h }: Size): View {
  if (w === 0 || h === 0) return v;
  return { k: v.k, x: round(clamp(v.x, HOLD - v.k * b.maxX, w - HOLD - v.k * b.minX)), y: round(clamp(v.y, HOLD - v.k * b.maxY, h - HOLD - v.k * b.minY)) };
}

function prune(node: FlowCanvasNode): FlowCanvasNode {
  const children = node.children?.filter((e) => e.node).map((e) => ({ ...e, node: prune(e.node!) }));
  return children ? { ...node, children } : node;
}

function rich(template: string, values: Record<string, ReactNode>): ReactNode[] {
  return template.split(/(\{\w+\})/).map((part, i) => {
    const name = /^\{(\w+)\}$/.exec(part)?.[1];
    return name && name in values ? <span key={i}>{values[name]}</span> : part;
  });
}

const plainName = (node: FlowCanvasNode | undefined): string | undefined =>
  node ? (node.label ?? (typeof node.title === "string" ? node.title : typeof node.kind === "string" ? node.kind : undefined)) : undefined;

const filled = (n: ReactNode) => n !== undefined && n !== null && n !== "";

const box = (node: FlowCanvasNode, off: boolean, chosen: boolean) =>
  cn(
    "absolute flex items-center gap-8 rounded-group px-12 text-start forced-colors:outline-1 forced-colors:outline-solid",
    chosen ? "bg-fill-2" : !off && "bg-raised",
    (!off && node.status && NODE_RING[node.status.tone]) || (chosen ? "shadow-control-hover" : "shadow-control"),
  );
const placed = (p: Placed): CSSProperties => ({ left: p.x - p.w / 2, top: p.y, width: p.w, height: p.h });

/** A step in two lines: its name, then its details, or else what it is, and how it did. Its picture and its details say what it is by themselves. */
function StepWords({
  node,
  off,
  actions,
  titleRef,
  moreRef,
}: {
  node: FlowCanvasNode;
  off: boolean;
  actions: ReactNode;
  titleRef?: ((el: Element | null) => void) | undefined;
  moreRef?: ((el: Element | null) => void) | undefined;
}) {
  const more = filled(node.subtitle);
  const mark = node.status ? (
    <Status tone={node.status.tone} size="sm">
      {node.status.label}
    </Status>
  ) : filled(node.badge) ? (
    <span className="font-medium text-fg">{node.badge}</span>
  ) : null;
  return (
    <>
      <span className="sr-only">{node.kind} </span>
      {node.leading && <span className="flex shrink-0">{node.leading}</span>}
      <span className="min-w-0 flex-1">
        <span className="flex items-center gap-4">
          <span ref={titleRef} className={cn("min-w-0 flex-1 truncate text-body font-medium", off ? "text-fg-secondary" : "text-fg")}>
            {node.title}
          </span>
          {actions}
        </span>
        <span className="flex flex-row-reverse justify-end whole-pieces text-small text-fg-secondary">
          {mark && <span className="shrink-0">{mark}</span>}
          <span ref={moreRef} className="max-w-full truncate">
            {more ? node.subtitle : <span aria-hidden>{node.kind}</span>}
            {mark && <span aria-hidden>{"\u00a0·\u00a0"}</span>}
          </span>
        </span>
      </span>
    </>
  );
}

type StepProps = HTMLAttributes<HTMLDivElement> & { node: FlowCanvasNode; off: boolean; at: Placed; register: (el: HTMLElement | null) => void };

function Step({ node, off, at, register, className, children, ...props }: StepProps) {
  const [titleCut, titleRef] = useCutOff();
  const [moreCut, moreRef] = useCutOff();
  const whole = (
    <>
      {titleCut && <span className="block">{node.title}</span>}
      {moreCut && <span className="block">{node.subtitle}</span>}
    </>
  );
  return (
    <Tooltip content={whole} disabled={!titleCut && !moreCut}>
      <div ref={register} className={cn(box(node, off, props["aria-selected"] === true), className)} style={placed(at)} {...props}>
        <StepWords node={node} off={off} actions={children} titleRef={titleRef} moreRef={moreRef} />
      </div>
    </Tooltip>
  );
}

function useRoute(root: FlowCanvasNode, open: boolean, trace: readonly string[] | undefined) {
  const tree = useMemo(() => (open ? root : prune(root)), [root, open]);
  const layout = useMemo(() => layoutFlow(tree), [tree]);
  const traced = useMemo(() => (trace ? new Set(trace) : null), [trace]);
  return { tree, layout, traced };
}

/** The lines, and beside them the words of those on which nothing can be put. */
function Wires({
  layout,
  traced,
  selected = null,
  busy,
  words,
}: {
  layout: FlowLayout;
  traced: Set<string> | null;
  selected?: string | null | undefined;
  busy: boolean | undefined;
  words: string | false;
}) {
  const touches = (w: Wire) => selected !== null && (w.from === selected || w.to === selected);
  const onTrace = (w: Wire) => !traced || (traced.has(w.from) && traced.has(w.to));
  const toneOf = (w: Wire) => (w.edge?.tone && onTrace(w) ? w.edge.tone : undefined);
  const strong = (w: Wire) => !!traced && onTrace(w);
  const stroke = (w: Wire) => {
    const tone = toneOf(w);
    if (tone) return WIRE_TONE[tone];
    if (traced) return onTrace(w) ? "var(--k-text)" : "var(--k-line)";
    return touches(w) ? "var(--k-text-secondary)" : "var(--k-line-field)";
  };
  const rank = (w: Wire) => Number(strong(w)) + Number(!!toneOf(w));
  return (
    <div aria-hidden className="pointer-events-none">
      <svg className="absolute top-0 left-0 overflow-visible" width={1} height={1}>
        {[...layout.wires]
          .sort((a, b) => rank(a) - rank(b))
          .map((w) => {
            const tone = toneOf(w);
            const flowing = !!busy && strong(w) && !tone;
            return (
              <path
                key={w.key}
                data-flow-wire={w.key}
                {...(tone ? { "data-tone": tone } : {})}
                {...(flowing ? { "data-flowing": "" } : {})}
                d={w.d}
                fill="none"
                stroke={stroke(w)}
                strokeWidth={strong(w) ? 2 : 1.5}
                strokeLinecap="round"
                strokeLinejoin="round"
                className={flowing ? "animate-flow-wire" : undefined}
                {...(w.variant === "fallback" || flowing ? { strokeDasharray: "4 5" } : {})}
              />
            );
          })}
      </svg>
      {words !== false &&
        layout.wires.map(
          (w) =>
            w.at &&
            filled(w.label) && (
              <span
                key={w.key}
                data-flow-label={w.to}
                className={cn(
                  "absolute -translate-x-1/2 -translate-y-1/2 truncate px-6 text-caption font-medium",
                  strong(w) ? "text-fg" : "text-fg-secondary",
                  words,
                )}
                style={{ left: w.at.x, top: w.at.y, maxWidth: NODE_W }}
              >
                {w.label}
              </span>
            ),
        )}
    </div>
  );
}

/** The connections in words, for whoever can't see the lines. */
function Connections({ layout }: { layout: FlowLayout }) {
  const t = useUiText();
  const nameOf = (key: string): ReactNode => {
    const p = layout.items.get(key);
    return p?.kind === "slot" ? (p.edge?.addLabel ?? t("flowCanvas.add", "Add a step")) : p?.node?.title;
  };
  const plain = t("flowCanvas.connection", "{from} to {to}");
  const labelled = t("flowCanvas.connectionLabelled", "{from} to {to}, {label}");
  return (
    <ul className="sr-only">
      {layout.wires.map((w) => (
        <li key={w.key}>{rich(w.label ? labelled : plain, { from: nameOf(w.from), to: nameOf(w.to), label: w.label })}</li>
      ))}
    </ul>
  );
}

type CanvasProps = Omit<FlowCanvasProps, "readOnly" | "inspector" | "inspectorLabel">;

/** A route in a page: as high as it is, at its own size, and wider than its place it scrolls sideways. */
const Drawing = forwardRef<HTMLDivElement, CanvasProps>(function FlowCanvasDrawing(
  { root, trace, busy, background = "side", className, "aria-label": ariaLabel },
  ref,
) {
  const { layout, traced } = useRoute(root, false, trace);
  const scroller = useRef<HTMLDivElement>(null);
  const [cut, watch] = useCutOff();
  useScrollFadeX(scroller, "[data-flow-drawing]");
  const { minX, maxX, maxY } = layout.bounds;
  const pad = background === "plain" ? 1 : EDGE;
  // Wider than its place, it begins with the start in the middle.
  useLayoutEffect(() => {
    const el = scroller.current;
    if (el) el.scrollLeft = pad - minX - el.clientWidth / 2;
  }, [minX, pad]);
  const ground = KAESO_FLOW_CANVAS_VARIANTS.background[background].classes;
  return (
    <div
      ref={mergeRefs(ref, scroller, watch)}
      role="figure"
      aria-label={ariaLabel}
      aria-busy={busy || undefined}
      data-flow-canvas=""
      {...(cut ? { tabIndex: 0 } : {})}
      className={cn(
        "flex w-full overflow-x-auto overflow-y-hidden overscroll-x-contain rounded-group scroll-fade-x scrollbar-quiet focus-ring-inset",
        ground,
        className,
      )}
    >
      <div data-flow-drawing="" className="m-auto shrink-0" style={{ padding: pad }}>
        <div className="relative" style={{ width: maxX - minX, height: maxY }}>
          <div className="absolute top-0" style={{ left: -minX }}>
            <Wires layout={layout} traced={traced} busy={busy} words={ground} />
            {layout.order.map((key) => {
              const p = layout.items.get(key)!;
              const off = !!traced && !traced.has(key);
              return (
                <Step
                  key={key}
                  node={p.node!}
                  off={off}
                  at={p}
                  register={() => undefined}
                  data-flow-item={key}
                  {...(traced ? { "data-trace": off ? "off" : "on" } : {})}
                />
              );
            })}
          </div>
        </div>
        <Connections layout={layout} />
      </div>
    </div>
  );
});
Drawing.displayName = "FlowCanvasDrawing";

const Canvas = forwardRef<HTMLDivElement, CanvasProps>(function FlowCanvasSurface(
  { root, selected = null, onSelect, addMenu, nodeActions, onDelete, trace, busy, background = "side", className, "aria-label": ariaLabel },
  ref,
) {
  const t = useUiText();
  const hintId = `k-flow-hint-${useId().replace(/[^\w-]/g, "")}`;
  const { tree, layout, traced } = useRoute(root, !!addMenu, trace);
  const { bounds } = layout;
  const viewport = useRef<HTMLDivElement | null>(null);
  const els = useRef(new Map<string, HTMLElement>());
  const [size, setSize] = useState<Size>({ w: 0, h: 0 });
  const sizeRef = useRef(size);
  sizeRef.current = size;
  const [view, setView] = useState<View>({ x: 0, y: EDGE, k: 1 });
  // What the next wheel or key goes on from: several can come before the page is drawn again.
  const at = useRef(view);
  const [gliding, setGliding] = useState(false);
  const show = useCallback((next: View, glide = false) => {
    at.current = next;
    setGliding(glide);
    setView(next);
  }, []);
  // Until the person moves the view, it fits again whenever the canvas changes size, so a canvas measured mid-layout
  // (an island hydrating before its column has a width) still ends up fitted.
  const held = useRef(false);
  const whole = useRef(false);
  const fittedTo = useRef<Size | null>(null);
  const [focusKey, setFocusKey] = useState<string | null>(null);
  const [actionsOpen, setActionsOpen] = useState<string | null>(null);
  const [dragging, setDragging] = useState(false);
  const pointers = useRef(new Map<number, { x: number; y: number }>());
  const gesture = useRef<{ x: number; y: number; view: View; moved: boolean; pinch: { d: number; k: number } | null } | null>(null);

  useLayoutEffect(() => {
    const el = viewport.current;
    if (!el) return;
    const measure = () => setSize({ w: el.clientWidth, h: el.clientHeight });
    measure();
    return observeResize([el], measure);
  }, []);

  useLayoutEffect(() => {
    if (held.current || size.w === 0 || size.h === 0) return;
    if (fittedTo.current && fittedTo.current.w === size.w && fittedTo.current.h === size.h) return;
    fittedTo.current = size;
    show(fitView(bounds, size, whole.current));
  }, [bounds, size, show]);

  const zoomTo = useCallback(
    (k: number, cx: number, cy: number, glide = false) => {
      held.current = true;
      const v = at.current;
      const ratio = k / v.k;
      show(inSight({ k, x: cx - (cx - v.x) * ratio, y: cy - (cy - v.y) * ratio }, bounds, sizeRef.current), glide);
    },
    [bounds, show],
  );
  const zoomStep = (dir: 1 | -1, glide = false) => zoomTo(stepped(at.current.k, dir), size.w / 2, size.h / 2, glide);
  const fit = (glide = false) => {
    held.current = false;
    whole.current = true;
    fittedTo.current = size;
    show(fitView(bounds, size, true), glide);
  };

  const reveal = (key: string, glide = false) => {
    const p = layout.items.get(key);
    const { w, h } = size;
    if (!p || w === 0 || h === 0) return;
    const v = at.current;
    const edge = edgeOf(w);
    const within = (from: number, to: number, end: number) => (from < edge ? edge - from : to > end ? Math.max(end - to, edge - from) : 0);
    const dx = within(v.x + (p.x - p.w / 2) * v.k, v.x + (p.x + p.w / 2) * v.k, w - edge);
    const dy = within(v.y + p.y * v.k, v.y + (p.y + p.h) * v.k, h - edge);
    if (dx !== 0 || dy !== 0) show({ k: v.k, x: round(v.x + dx), y: round(v.y + dy) }, glide);
  };

  const revealLatest = useRef(reveal);
  revealLatest.current = reveal;
  useEffect(() => {
    if (selected) revealLatest.current(selected, true);
  }, [selected]);
  const traceEnd = trace?.[trace.length - 1];
  useEffect(() => {
    if (traceEnd) revealLatest.current(traceEnd, true);
  }, [traceEnd]);

  useEffect(() => {
    const el = viewport.current;
    if (!el) return;
    const onWheel = (e: WheelEvent) => {
      const unit = e.deltaMode === 1 ? LINE : e.deltaMode === 2 ? el.clientHeight : 1;
      if (e.ctrlKey || e.metaKey) {
        e.preventDefault();
        const frame = el.getBoundingClientRect();
        zoomTo(clampK(at.current.k * Math.exp(-e.deltaY * unit * 0.01)), e.clientX - frame.left, e.clientY - frame.top);
        return;
      }
      const next = scrolled(at.current, bounds, sizeRef.current, e.deltaX * unit, e.deltaY * unit);
      const moves = next.x !== at.current.x || next.y !== at.current.y;
      // Sideways the browser would go a page back.
      if (moves || Math.abs(e.deltaX) > Math.abs(e.deltaY)) e.preventDefault();
      if (!moves) return;
      held.current = true;
      show(next);
    };
    el.addEventListener("wheel", onWheel, { passive: false });
    return () => el.removeEventListener("wheel", onWheel);
  }, [zoomTo, bounds, show]);

  const startGesture = () => {
    const list = [...pointers.current.values()];
    const [a, b] = list;
    if (!a) {
      gesture.current = null;
      return;
    }
    const pinch = b ? { d: Math.hypot(b.x - a.x, b.y - a.y) || 1, k: view.k } : null;
    const x = b ? (a.x + b.x) / 2 : a.x;
    const y = b ? (a.y + b.y) / 2 : a.y;
    gesture.current = { x, y, view, moved: gesture.current?.moved ?? false, pinch };
  };

  const onPointerDown = (e: PointerEvent<HTMLDivElement>) => {
    // React bubbles events from portalled menus up the component tree; only the canvas itself pans.
    if (!e.currentTarget.contains(e.target as Node)) return;
    if ((e.target as Element).closest("[data-flow-interactive]")) return;
    if (e.pointerType === "mouse" && e.button !== 0) return;
    e.currentTarget.setPointerCapture?.(e.pointerId);
    pointers.current.set(e.pointerId, { x: e.clientX, y: e.clientY });
    startGesture();
  };

  const onPointerMove = (e: PointerEvent<HTMLDivElement>) => {
    if (!pointers.current.has(e.pointerId)) return;
    pointers.current.set(e.pointerId, { x: e.clientX, y: e.clientY });
    const g = gesture.current;
    if (!g) return;
    const [a, b] = [...pointers.current.values()];
    if (g.pinch && a && b) {
      const frame = e.currentTarget.getBoundingClientRect();
      const k = clampK(g.pinch.k * (Math.hypot(b.x - a.x, b.y - a.y) / g.pinch.d));
      const ratio = k / g.view.k;
      const x = (a.x + b.x) / 2 - frame.left - (g.x - frame.left - g.view.x) * ratio;
      const y = (a.y + b.y) / 2 - frame.top - (g.y - frame.top - g.view.y) * ratio;
      g.moved = true;
      held.current = true;
      show(inSight({ k, x, y }, bounds, size));
      return;
    }
    if (!a) return;
    const dx = a.x - g.x;
    const dy = a.y - g.y;
    if (!g.moved && Math.abs(dx) + Math.abs(dy) < DRAG) return;
    if (!g.moved) setDragging(true);
    g.moved = true;
    held.current = true;
    show(inSight({ k: g.view.k, x: g.view.x + dx, y: g.view.y + dy }, bounds, size));
  };

  const onPointerEnd = (e: PointerEvent<HTMLDivElement>) => {
    if (!pointers.current.delete(e.pointerId)) return;
    const moved = gesture.current?.moved ?? false;
    if (pointers.current.size > 0) {
      startGesture();
      return;
    }
    gesture.current = null;
    setDragging(false);
    if (!moved && e.type === "pointerup") onSelect?.(null);
  };

  // The step the keyboard is on; when it is gone, the chosen one, such as the step just added in its place, or the one before it.
  const trail = useRef<string[]>([]);
  const current =
    focusKey && layout.items.has(focusKey)
      ? focusKey
      : selected && layout.items.has(selected)
        ? selected
        : (trail.current.find((key) => layout.items.has(key)) ?? tree.id);
  const focused = (key: string) => {
    const above: string[] = [];
    for (let up = layout.items.get(key)?.parent; up; up = layout.items.get(up)?.parent) above.push(up);
    trail.current = above;
    setFocusKey(key);
  };

  // A step, slot or button that goes takes the focus with it, and so does the menu it opened: the focus stays in the route,
  // and goes to a step just added. While that menu is open and its step is still there, the focus is where it should be,
  // outside the route.
  const within = useRef(false);
  const before = useRef(layout);
  const latest = useRef({ current, selected });
  latest.current = { current, selected };
  const stood = useRef(current);
  useLayoutEffect(() => {
    const { items } = before.current;
    before.current = layout;
    const gone = !layout.items.has(stood.current);
    if (!within.current) return;
    const { current: here, selected: chosen } = latest.current;
    const added = chosen !== null && !items.has(chosen) && layout.items.has(chosen);
    const lost = !document.activeElement || document.activeElement === document.body;
    if (added || lost || (gone && !viewport.current?.contains(document.activeElement))) els.current.get(added ? chosen : here)?.focus({ preventScroll: true });
  }, [layout]);
  useLayoutEffect(() => void (stood.current = current));

  const move = (key: string | null | undefined) => {
    if (!key) return;
    els.current.get(key)?.focus({ preventScroll: true });
    reveal(key);
  };

  const onItemKey = (e: KeyboardEvent<HTMLElement>, p: Placed) => {
    const siblings = p.parent ? layout.items.get(p.parent)!.children : [p.key];
    const place = siblings.indexOf(p.key);
    let target: string | null | undefined;
    switch (e.key) {
      case "ArrowDown":
        target = p.children[0];
        break;
      case "ArrowUp":
        target = p.parent;
        break;
      case "ArrowLeft":
        target = siblings[place - 1];
        break;
      case "ArrowRight":
        target = siblings[place + 1];
        break;
      case "Home":
        target = tree.id;
        break;
      case "End":
        target = layout.order[layout.order.length - 1];
        break;
      case "Escape":
        if (selected === null) return;
        e.preventDefault();
        onSelect?.(null);
        return;
      case "+":
      case "=":
        e.preventDefault();
        zoomStep(1);
        return;
      case "-":
        e.preventDefault();
        zoomStep(-1);
        return;
      case "0":
        e.preventDefault();
        fit();
        return;
      default:
        if (p.kind !== "node") return;
        if ((e.key === "Enter" || e.key === " ") && onSelect) {
          e.preventDefault();
          onSelect(p.key);
        } else if ((e.key === "Delete" || e.key === "Backspace") && onDelete) {
          e.preventDefault();
          onDelete(p.key);
        } else if ((e.key === "ContextMenu" || (e.key === "F10" && e.shiftKey)) && nodeActions?.(p.key)) {
          e.preventDefault();
          setActionsOpen(p.key);
        }
        return;
    }
    e.preventDefault();
    move(target);
  };

  const register = (key: string) => (el: HTMLElement | null) => {
    if (el) els.current.set(key, el);
    else els.current.delete(key);
  };

  const ground = KAESO_FLOW_CANVAS_VARIANTS.background[background].classes;
  return (
    <div
      ref={mergeRefs(ref, viewport)}
      data-flow-canvas=""
      {...(dragging ? { "data-dragging": "" } : {})}
      className={cn("relative h-full min-h-0 w-full touch-none overflow-hidden select-none cursor-grab dragging:cursor-grabbing", ground, className)}
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={onPointerEnd}
      onPointerCancel={onPointerEnd}
      onFocus={() => (within.current = true)}
      onBlur={() => (within.current = false)}
    >
      <div
        className={cn("absolute top-0 left-0 origin-top-left", gliding && "indicator-motion")}
        style={{ transform: `translate(${view.x}px, ${view.y}px) scale(${view.k})` }}
      >
        <Wires layout={layout} traced={traced} selected={selected} busy={busy} words={!addMenu && ground} />
        {addMenu &&
          layout.wires.map((w) => {
            if (!w.at || !w.edge) return null;
            const insert = w.edge.insertLabel ?? t("flowCanvas.insert", "Insert a step here");
            return (
              <span
                key={w.key}
                data-flow-interactive=""
                className="absolute flex -translate-x-1/2 -translate-y-1/2"
                style={{ left: w.at.x, top: w.at.y, maxWidth: NODE_W }}
              >
                <Menu>
                  <Menu.Trigger>
                    {filled(w.label) ? (
                      <Button data-flow-label={w.to} trailingIcon={icons.add} size="xs" tabIndex={-1}>
                        {w.label}
                        <span className="sr-only">, {insert}</span>
                      </Button>
                    ) : (
                      <Button icon={icons.add} size="xs" tabIndex={-1} aria-label={insert} />
                    )}
                  </Menu.Trigger>
                  <Menu.Content align="center" title={insert}>
                    {addMenu({ edge: w.edge.id, insert: true })}
                  </Menu.Content>
                </Menu>
              </span>
            );
          })}
        <div role="tree" aria-label={ariaLabel} aria-describedby={hintId} aria-busy={busy || undefined}>
          {layout.order.map((key) => {
            const p = layout.items.get(key)!;
            const siblings = p.parent ? layout.items.get(p.parent)!.children : [key];
            const common = {
              role: "treeitem",
              "aria-level": p.level + 1,
              "aria-setsize": siblings.length,
              "aria-posinset": siblings.indexOf(key) + 1,
              tabIndex: current === key ? 0 : -1,
              "data-flow-item": key,
              "data-flow-interactive": "",
              onFocus: () => focused(key),
            } as const;
            if (p.kind === "slot") {
              const edge = p.edge!;
              const add = edge.addLabel ?? t("flowCanvas.add", "Add a step");
              const button = { ref: register(key), ...common, "aria-selected": false, "aria-label": add, size: "xs" } as const;
              return (
                <span
                  key={key}
                  className="absolute flex justify-center"
                  style={placed(p)}
                  // Before the menu's own keys: up and down move through the route, Enter opens the menu.
                  onKeyDownCapture={(e) => {
                    if (e.target !== els.current.get(key)) return;
                    onItemKey(e, p);
                    if (e.defaultPrevented) e.stopPropagation();
                  }}
                >
                  <Menu>
                    <Menu.Trigger>
                      {filled(edge.label) ? (
                        <Button {...button} variant="quiet" leadingIcon={icons.add}>
                          {edge.label}
                        </Button>
                      ) : (
                        <Button {...button} icon={icons.add} />
                      )}
                    </Menu.Trigger>
                    <Menu.Content align="center">{addMenu!({ edge: edge.id, insert: false })}</Menu.Content>
                  </Menu>
                </span>
              );
            }
            const node = p.node!;
            const off = !!traced && !traced.has(key);
            const actions = nodeActions?.(key);
            const chosen = selected === key;
            return (
              <Step
                key={key}
                node={node}
                off={off}
                at={p}
                register={register(key)}
                {...common}
                {...(onSelect ? { "aria-selected": chosen, onClick: () => onSelect(key) } : {})}
                {...(actions ? { "aria-haspopup": "menu" as const } : {})}
                {...(node["data-force"] ? { "data-force": node["data-force"] } : {})}
                {...(traced ? { "data-trace": off ? "off" : "on" } : {})}
                onKeyDown={(e) => e.target === e.currentTarget && onItemKey(e, p)}
                className={cn(
                  "group/step transition-control focus-ring",
                  onSelect && "cursor-pointer",
                  onSelect && (chosen ? "hover:bg-fill-3" : "hover:bg-raised-hover active:bg-raised-pressed"),
                )}
              >
                {actions && (
                  <span
                    aria-hidden
                    data-flow-interactive=""
                    className={cn("-my-2 -me-4 hidden shrink-0 group-hover/step:flex group-focus-visible/step:flex", (chosen || actionsOpen === key) && "flex")}
                    onClick={(e) => e.stopPropagation()}
                    onFocus={(e) => {
                      // The button hands the focus to its step; the menu it opened, which stands elsewhere in the page, keeps it.
                      if (!e.currentTarget.contains(e.target)) return;
                      els.current.get(key)?.focus({ preventScroll: true });
                    }}
                  >
                    <Menu open={actionsOpen === key} onOpenChange={(o) => setActionsOpen(o ? key : null)}>
                      <Menu.Trigger>
                        <Button
                          variant="ghost"
                          icon={icons.more}
                          size="xs"
                          tabIndex={-1}
                          aria-label={t("flowCanvas.actionsFor", "Actions for {name}", { name: plainName(node) ?? "" })}
                        />
                      </Menu.Trigger>
                      <Menu.Content align="end">{actions}</Menu.Content>
                    </Menu>
                  </span>
                )}
              </Step>
            );
          })}
        </div>
      </div>
      <div
        data-flow-interactive=""
        className={cn(
          "absolute start-16 bottom-16 flex cursor-default items-center gap-2 rounded-pill bg-raised shadow-control sm:start-24 sm:bottom-24 coarse:gap-20",
          // Beside the steps of a narrow view, which run down its middle, instead of over the last one.
          size.w > 0 && size.w < PHONE ? "w-32 flex-col py-4 coarse:w-44 coarse:py-12" : "h-32 px-4 coarse:h-44 coarse:px-12",
        )}
      >
        <Button
          size="xs"
          icon={icons.minus}
          variant="ghost"
          aria-label={t("flowCanvas.zoomOut", "Zoom out")}
          disabled={view.k <= MIN_K}
          onClick={(e) => zoomStep(-1, e.detail > 0)}
        />
        <Button
          size="xs"
          icon={icons.add}
          variant="ghost"
          aria-label={t("flowCanvas.zoomIn", "Zoom in")}
          disabled={view.k >= MAX_K}
          onClick={(e) => zoomStep(1, e.detail > 0)}
        />
        <Button size="xs" icon={icons.expand} variant="ghost" aria-label={t("flowCanvas.fit", "Fit to view")} onClick={(e) => fit(e.detail > 0)} />
      </div>
      <p id={hintId} className="sr-only">
        {t("flowCanvas.keys", "Arrow keys move between steps, Enter selects one, plus and minus zoom, and 0 fits the view.")}
        {nodeActions && ` ${t("flowCanvas.editKeys", "Shift F10 opens a step's actions, and Delete removes it.")}`}
      </p>
      <Connections layout={layout} />
    </div>
  );
});
Canvas.displayName = "FlowCanvasSurface";

const Root = forwardRef<HTMLDivElement, FlowCanvasProps>(function FlowCanvas({ readOnly, inspector, inspectorLabel, ...props }, ref) {
  if (readOnly) return <Drawing ref={ref} {...props} />;
  if (!filled(inspector)) return <Canvas ref={ref} {...props} />;
  const { className, ...canvas } = props;
  return (
    <WithInspector ref={ref} className={className} inspector={inspector} label={inspectorLabel}>
      <Canvas {...canvas} />
    </WithInspector>
  );
});
Root.displayName = "FlowCanvas";

export const FlowCanvas = Object.assign(Root, { Panel: FlowPanel });
