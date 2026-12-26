import { forwardRef, useId } from "react";
import type { ProviderMark } from "./provider-marks.js";

/**
 * A drawing from `PROVIDER_MARKS` as an SVG.
 * @deprecated Use `ProviderBadge`, which shows the owner's own file; goes with the next minor release.
 */
export const MarkGlyph = forwardRef<SVGSVGElement, { mark: ProviderMark; className: string }>(function MarkGlyph({ mark, className }, ref) {
  // useId's characters aren't all valid in a url(#…) reference.
  const uid = useId().replace(/[^\w-]/g, "");
  return (
    <svg ref={ref} viewBox={mark.viewBox ?? "0 0 24 24"} fill="currentColor" fillRule="evenodd" aria-hidden focusable="false" className={className}>
      {mark.image ? (
        <image href={mark.image} width="100%" height="100%" />
      ) : mark.parts ? (
        <>
          <defs>
            {mark.parts.map((part, i) =>
              part.gradient ? (
                <linearGradient
                  key={i}
                  id={`${uid}-${i}`}
                  gradientUnits={part.gradient.canvas ? "userSpaceOnUse" : undefined}
                  gradientTransform={part.gradient.transform}
                  x1={part.gradient.x1}
                  y1={part.gradient.y1}
                  x2={part.gradient.x2}
                  y2={part.gradient.y2}
                >
                  {part.gradient.stops.map((stop) => (
                    <stop key={stop.offset} offset={stop.offset} stopColor="currentColor" className={stop.color} />
                  ))}
                </linearGradient>
              ) : null,
            )}
          </defs>
          {mark.parts.map((part, i) =>
            part.gradient ? <path key={i} d={part.d} fill={`url(#${uid}-${i})`} /> : <path key={i} d={part.d} className={part.color} />,
          )}
        </>
      ) : (
        <path d={mark.d} />
      )}
    </svg>
  );
});
MarkGlyph.displayName = "MarkGlyph";
