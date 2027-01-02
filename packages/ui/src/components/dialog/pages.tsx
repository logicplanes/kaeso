import { useLayoutEffect, useRef, type FocusEvent, type Key, type ReactNode } from "react";
import { focusDialogSection } from "@logicplanes/taso/parts";
import { useTurn } from "./turn.js";

const bodyOf = (el: HTMLElement | null | undefined) => el?.closest<HTMLElement>("[data-dialog-body]") ?? null;

/** The pages of one dialog, of which `index` shows: a new one begins at its top, on what a person came for, and one they come
    back to is as they left it, scrolled and focused. */
export function usePages(index: number) {
  const sections = useRef<(HTMLElement | null)[]>([]);
  const focused = useRef<(HTMLElement | null)[]>([]);
  const tops = useRef<number[]>([]);
  const left = useRef(index);
  const shown = useRef(index);
  const enter = useTurn(index);
  if (left.current !== index) {
    tops.current[left.current] = bodyOf(sections.current[left.current])?.scrollTop ?? 0;
    left.current = index;
  }
  useLayoutEffect(() => {
    const from = shown.current;
    shown.current = index;
    if (from === index) return;
    const back = index < from;
    if (!back) focused.current[index] = null;
    focused.current.length = index + 1;
    const section = sections.current[index];
    const body = bodyOf(section);
    if (body) body.scrollTop = back ? (tops.current[index] ?? 0) : 0;
    focusDialogSection(section, back ? focused.current[index] : null);
  }, [index]);
  return {
    enter,
    sections,
    remember: (i: number) => (e: FocusEvent<HTMLElement>) => {
      if (e.target instanceof HTMLElement) focused.current[i] = e.target;
    },
    forget: (i: number) => {
      focused.current[i] = null;
      tops.current[i] = 0;
    },
  };
}

/** What each page puts into one place of the dialog's frame: the shown page's is there, the others' keep their state beside it. */
export function pageSlot(
  pages: readonly (readonly [id: Key, node: ReactNode])[],
  index: number,
  remember: (i: number) => (e: FocusEvent<HTMLElement>) => void,
): ReactNode {
  if (!pages.some(([, node]) => node)) return undefined;
  return pages.map(([id, node], i) =>
    node ? (
      <div key={id} hidden={i !== index} className="contents" onFocus={remember(i)}>
        {node}
      </div>
    ) : null,
  );
}
