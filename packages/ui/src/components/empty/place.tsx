import type { ReactNode } from "react";
import { Empty } from "@logicplanes/taso/empty";
import { EmptyPlace } from "@logicplanes/taso/parts";

const worded = (message: ReactNode) => (typeof message === "string" ? <Empty title={message} /> : message);

/**
 * The message has the room that is left on a page under what stands above it, but for its last 24px. In a sheet it has just what
 * it needs. It has it from the first frame on, follows the window by itself, and is measured again once something pushes it down:
 * a ResizeObserver would only answer a frame late where the list is drawn from another one's answer.
 */
function room(el: HTMLDivElement | null) {
  const body = el?.querySelector(".optical-centre") && el.closest("[data-frame-body]");
  if (!el || !body) return;
  const fit = () => {
    const above = el.getBoundingClientRect().top - body.getBoundingClientRect().top + body.scrollTop;
    el.style.minHeight = `calc(100dvh - ${Math.ceil(window.innerHeight - body.clientHeight + above + 24)}px)`;
  };
  fit();
  if (typeof IntersectionObserver === "undefined") return;
  const pushed = new IntersectionObserver(fit, { root: body, threshold: 1 });
  pushed.observe(el);
  return () => pushed.disconnect();
}

/** The message of a page's list that has none: as far down as on a page without a list. */
export const pageMessage = (message: ReactNode) => (
  <div ref={room} className="flex flex-col">
    {worded(message)}
  </div>
);

/** Under a table's head the message is one of its parts, not the page. */
export const tableMessage = (message: ReactNode) => <EmptyPlace value="table">{pageMessage(message)}</EmptyPlace>;

/** In a card the message is its one row. */
export const cardRow = (message: ReactNode) => <EmptyPlace value="row">{worded(message)}</EmptyPlace>;
