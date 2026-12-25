import { useLayoutEffect, useRef, useState, type ReactNode, type RefObject } from "react";

// The band above the card, where a desktop app's window keeps its title bar: as wide as the card and starting no further
// left than `start`, clear of the window's own buttons. It follows the card as the sidebar slides, so it is measured, not laid out.
export interface FrameBandProps {
  card: RefObject<HTMLElement | null>;
  start: number;
  children: ReactNode;
}

export function FrameBand({ card, start, children }: FrameBandProps) {
  const band = useRef<HTMLDivElement | null>(null);
  // What the band holds mounts once the band is placed, so it measures the band's real width at once: in a window that
  // starts behind others, a resize observer's frame wouldn't come until the window is shown.
  const [placed, setPlaced] = useState(false);
  useLayoutEffect(() => {
    setPlaced(true);
    const main = card.current;
    const el = band.current;
    if (!main || !el) return;
    const place = () => {
      const left = main.offsetLeft;
      el.style.left = `${left}px`;
      el.style.width = `${main.offsetWidth}px`;
      el.style.height = `${main.offsetTop}px`;
      el.style.paddingLeft = `${Math.max(0, start - left)}px`;
    };
    place();
    const sizes = new ResizeObserver(place);
    sizes.observe(main);
    const root = main.ownerDocument.documentElement;
    const variables = new MutationObserver(place);
    variables.observe(root, { attributes: true, attributeFilter: ["style", "class"] });
    return () => {
      sizes.disconnect();
      variables.disconnect();
    };
  }, [card, start]);
  return (
    <div ref={band} data-frame-band="" className="absolute top-0 flex items-center">
      {placed && children}
    </div>
  );
}
FrameBand.displayName = "AppFrame.Band";
