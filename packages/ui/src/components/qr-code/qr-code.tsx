import { forwardRef, useMemo, type ReactNode } from "react";
import { encode } from "uqr";
import { cn } from "@logicplanes/taso/utils";
import { Skeleton } from "../skeleton/index.js";

export const KAESO_QR_CODE_VARIANTS = {
  size: {
    md: { classes: "size-160", description: "160px: setup dialogs (default)" },
    lg: { classes: "size-200", description: "200px: a page of its own" },
  },
} as const;
export const KAESO_QR_CODE_DEFAULT_VARIANTS = { size: "md" } as const;

export interface QRCodeProps {
  value?: string | undefined;
  label: string;
  expired?: ReactNode | undefined;
  /** @deprecated The next minor release removes it; leave it out, every code is 160px. */
  size?: keyof typeof KAESO_QR_CODE_VARIANTS.size | undefined;
  className?: string | undefined;
}

export const QRCode = forwardRef<SVGSVGElement, QRCodeProps>(function QRCode({ value, label, expired, size = "md", className }, ref) {
  const place = cn("shrink-0", KAESO_QR_CODE_VARIANTS.size[size].classes, className);
  if (expired) return <div className={cn("flex items-center justify-center rounded-well bg-fill-1 shadow-ring", place)}>{expired}</div>;
  if (!value) return <Skeleton className={place} />;
  return <Code ref={ref} value={value} label={label} className={place} />;
});
QRCode.displayName = "QRCode";

const Code = forwardRef<SVGSVGElement, { value: string; label: string; className: string }>(function Code({ value, label, className }, ref) {
  const { path, extent } = useMemo(() => {
    // The fewest modules the value fits in, so each is as large as it can be; what room is left over goes into correction.
    const { data, size: n } = encode(value, { ecc: "L", boostEcc: true, border: 4 });
    let d = "";
    data.forEach((row, y) => row.forEach((dark, x) => dark && (d += `M${x} ${y}h1v1h-1z`)));
    return { path: d, extent: n };
  }, [value]);
  return (
    <svg
      ref={ref}
      viewBox={`0 0 ${extent} ${extent}`}
      role="img"
      aria-label={label}
      shapeRendering="crispEdges"
      className={cn("block rounded-well bg-scan text-on-scan shadow-ring", className)}
    >
      <path d={path} fill="currentColor" />
    </svg>
  );
});
