import type { ReactNode } from "react";

export interface FlowCanvasStatus {
  tone: "danger" | "warning" | "success" | "neutral";
  label: string;
}

export interface FlowCanvasNode {
  id: string;
  kind: ReactNode;
  title: ReactNode;
  label?: string | undefined;
  subtitle?: ReactNode | undefined;
  leading?: ReactNode | undefined;
  status?: FlowCanvasStatus | undefined;
  badge?: ReactNode | undefined;
  terminal?: boolean | undefined;
  children?: FlowCanvasEdge[] | undefined;
  "data-force"?: string | undefined;
}

export interface FlowCanvasEdge {
  id: string;
  label?: ReactNode | undefined;
  variant?: "default" | "fallback" | undefined;
  tone?: "success" | "warning" | "danger" | undefined;
  node?: FlowCanvasNode | undefined;
  addLabel?: string | undefined;
  insertLabel?: string | undefined;
}

export const NODE_W = 208;
export const NODE_H = 56;
/** An open slot is a button with a word; its box is as wide as the longest of them. */
export const SLOT_W = 120;
export const SLOT_H = 24;
export const STUB = 20;
const V_GAP = 64;
const LEVEL = NODE_H + V_GAP;
const H_GAP = 24;
const FORK = 18;
const RADIUS = 12;
/** From the middle of a branch's word to its step. */
const WORD = 24;

interface Box {
  l: number;
  r: number;
}

interface Rel {
  key: string;
  x: number;
  level: number;
}

interface Shape {
  items: Rel[];
  contour: Box[];
}

export type PlacedKind = "node" | "slot";

export interface Placed {
  key: string;
  kind: PlacedKind;
  x: number;
  y: number;
  w: number;
  h: number;
  level: number;
  node: FlowCanvasNode | undefined;
  edge: FlowCanvasEdge | undefined;
  parent: string | null;
  children: string[];
}

export interface Wire {
  key: string;
  from: string;
  to: string;
  d: string;
  variant: "default" | "fallback";
  label: ReactNode | undefined;
  /** Where the line's word stands, and the button that puts a step on it; null on the way to an open slot. */
  at: { x: number; y: number } | null;
  edge: FlowCanvasEdge | null;
}

export interface FlowLayout {
  items: Map<string, Placed>;
  order: string[];
  wires: Wire[];
  bounds: { minX: number; maxX: number; minY: number; maxY: number };
}

const shift = (s: Shape, dx: number): Shape =>
  dx === 0
    ? s
    : {
        items: s.items.map((i) => ({ ...i, x: i.x + dx })),
        contour: s.contour.map((b) => ({ l: b.l + dx, r: b.r + dx })),
      };

function gapBetween(left: Shape, right: Shape): number {
  let need = -Infinity;
  left.contour.forEach((a, level) => {
    const b = right.contour[level];
    if (b) need = Math.max(need, a.r - b.l + H_GAP);
  });
  return need;
}

function merge(shapes: Shape[]): Shape {
  const contour: Box[] = [];
  for (const s of shapes)
    s.contour.forEach((b, level) => {
      const a = contour[level];
      contour[level] = a ? { l: Math.min(a.l, b.l), r: Math.max(a.r, b.r) } : b;
    });
  return { items: shapes.flatMap((s) => s.items), contour };
}

interface Built {
  placed: Map<string, Placed>;
  order: string[];
}

function edgeKey(parent: string, edge: FlowCanvasEdge) {
  return edge.node ? edge.node.id : `${parent}::${edge.id}`;
}

function slot(built: Built, parent: string, edge: FlowCanvasEdge, depth: number): string {
  const key = edgeKey(parent, edge);
  built.order.push(key);
  built.placed.set(key, { key, kind: "slot", x: 0, y: 0, w: SLOT_W, h: SLOT_H, level: depth, node: undefined, edge, parent, children: [] });
  return key;
}

function layoutTree(node: FlowCanvasNode, built: Built, parent: string | null, edge: FlowCanvasEdge | undefined, depth: number): Shape {
  const key = node.id;
  const children = node.children ?? [];
  built.order.push(key);
  built.placed.set(key, {
    key,
    kind: "node",
    x: 0,
    y: 0,
    w: NODE_W,
    h: NODE_H,
    level: depth,
    node,
    edge,
    parent,
    children: children.map((e) => edgeKey(key, e)),
  });
  const self: Box = { l: -NODE_W / 2, r: NODE_W / 2 };
  const shapes: Shape[] = children.map((e) =>
    e.node
      ? layoutTree(e.node, built, key, e, depth + 1)
      : { items: [{ key: slot(built, key, e, depth + 1), x: 0, level: 0 }], contour: [{ l: -SLOT_W / 2, r: SLOT_W / 2 }] },
  );
  let placedKids: Shape[] = [];
  let cursor: Shape | null = null;
  for (const s of shapes) {
    const next: Shape = cursor ? shift(s, gapBetween(cursor, s)) : s;
    placedKids.push(next);
    cursor = cursor ? merge([cursor, next]) : next;
  }
  if (placedKids.length > 0) {
    const roots = placedKids.map((s) => s.items[0]!.x);
    const dx = -(roots[0]! + roots[roots.length - 1]!) / 2;
    placedKids = placedKids.map((s) => shift(s, dx));
  }
  const group = placedKids.length > 0 ? merge(placedKids) : null;
  return {
    items: [{ key, x: 0, level: 0 }, ...(group ? group.items.map((i) => ({ ...i, level: i.level + 1 })) : [])],
    contour: [self, ...(group ? group.contour : [])],
  };
}

function elbow(x1: number, y1: number, x2: number, y2: number, turnY: number): string {
  if (Math.abs(x2 - x1) < 1) return `M${x1} ${y1}V${y2}`;
  const dir = x2 > x1 ? 1 : -1;
  const r = Math.min(RADIUS, Math.abs(x2 - x1) / 2, Math.abs(turnY - y1), Math.abs(y2 - turnY));
  return `M${x1} ${y1}V${turnY - r}Q${x1} ${turnY} ${x1 + dir * r} ${turnY}H${x2 - dir * r}Q${x2} ${turnY} ${x2} ${turnY + r}V${y2}`;
}

export function layoutFlow(root: FlowCanvasNode): FlowLayout {
  const built: Built = { placed: new Map(), order: [] };
  const shape = layoutTree(root, built, null, undefined, 0);
  for (const rel of shape.items) {
    const p = built.placed.get(rel.key)!;
    p.x = Math.round(rel.x);
    p.y = p.kind === "slot" ? rel.level * LEVEL + (NODE_H - SLOT_H) / 2 : rel.level * LEVEL;
  }
  const items = built.placed;
  for (const key of built.order) {
    const p = items.get(key)!;
    const parent = p.parent === null ? undefined : items.get(p.parent);
    if (p.kind === "slot" && parent?.node?.terminal) p.y = parent.y + NODE_H + STUB;
  }
  const wires: Wire[] = [];
  let maxBottom = 0;
  let minX = Infinity;
  let maxX = -Infinity;
  for (const p of items.values()) {
    maxBottom = Math.max(maxBottom, p.y + p.h);
    minX = Math.min(minX, p.x - p.w / 2);
    maxX = Math.max(maxX, p.x + p.w / 2);
  }
  const fanned = new Map<string, number>();
  for (const p of items.values()) if (p.parent !== null) fanned.set(p.parent, (fanned.get(p.parent) ?? 0) + 1);
  for (const key of built.order) {
    const p = items.get(key)!;
    if (p.parent === null) continue;
    const parent = items.get(p.parent)!;
    const edge = p.edge!;
    const variant = edge.variant ?? "default";
    const top = p.y;
    const turnY = parent.y + NODE_H + FORK;
    const d = elbow(parent.x, parent.y + NODE_H, p.x, top, turnY);
    // A step alone under another has its word in the middle of the line; in a fan all words stand on one height.
    const alone = Math.abs(p.x - parent.x) < 1 && (fanned.get(parent.key) ?? 0) < 2;
    const at = p.kind === "node" ? { x: p.x, y: top - (alone ? V_GAP / 2 : WORD) } : null;
    wires.push({ key: `wire:${key}`, from: parent.key, to: key, d, variant, label: edge.label, at, edge });
  }
  return { items, order: built.order, wires, bounds: { minX, maxX, minY: 0, maxY: maxBottom } };
}
