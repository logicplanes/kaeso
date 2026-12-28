import {
  createContext,
  forwardRef,
  useContext,
  useLayoutEffect,
  useRef,
  useState,
  type HTMLAttributes,
  type TdHTMLAttributes,
  type ThHTMLAttributes,
} from "react";
import { useScrollFadeX } from "../../hooks/use-scroll-fade.js";
import { observeResize } from "../../utils/observe-resize.js";
import { cn } from "../../utils/cn.js";
import { useUiText } from "../../i18n/context.js";
import { STATUS_TONE_TEXT, type StatusTone } from "../../utils/tone.js";

export const KAESO_TABLE_VARIANTS = {
  align: {
    start: { classes: "text-start", description: "Text (default)" },
    end: { classes: "text-end tabular", description: "Numbers" },
  },
  density: {
    default: { classes: "", description: "By its room: 24px between columns, 16px on a narrow page and from five columns on (default)" },
    compact: { classes: "px-8", description: "Always 16px between columns" },
  },
} as const;
export const KAESO_TABLE_DEFAULT_VARIANTS = { align: "start", density: "default" } as const;

type Density = keyof typeof KAESO_TABLE_VARIANTS.density;
const DensityContext = createContext<Density>("default");

const LAST = { start: "last:pe-2", end: "last:pe-0" } as const;

export interface TableProps extends HTMLAttributes<HTMLTableElement> {
  density?: Density | undefined;
}
const Root = forwardRef<HTMLTableElement, TableProps>(function Table({ density = "default", className, "aria-label": label, ...props }, ref) {
  const t = useUiText();
  const scroller = useRef<HTMLDivElement | null>(null);
  const [overflows, setOverflows] = useState(false);
  useScrollFadeX(scroller, "table");
  useLayoutEffect(() => {
    const el = scroller.current;
    if (!el) return;
    const measure = () => setOverflows(el.scrollWidth > el.clientWidth + 1);
    measure();
    return observeResize([el, ...(el.firstElementChild ? [el.firstElementChild] : [])], measure);
  }, []);
  return (
    <DensityContext.Provider value={density}>
      <div className="relative min-w-0">
        <div
          ref={scroller}
          {...(overflows
            ? {
                tabIndex: 0,
                role: "group",
                "aria-label": label ? t("table.scrollsNamed", "{label}, scrolls sideways", { label }) : t("table.scrolls", "Table, scrolls sideways"),
              }
            : {})}
          className="peer/viewport overflow-x-auto overflow-y-hidden overscroll-x-contain outline-none scrollbar-quiet scroll-fade-x"
        >
          <table ref={ref} aria-label={label} className={cn("w-full border-collapse text-body", className)} {...props} />
        </div>
        {/* The fade would cut a ring of the box itself, and one inside it would lie on the words. */}
        <span
          aria-hidden
          className="pointer-events-none absolute inset-0 rounded-code peer-focus-visible/viewport:outline-2 peer-focus-visible/viewport:outline-offset-2 peer-focus-visible/viewport:outline-focus peer-focus-visible/viewport:outline-solid"
        />
      </div>
    </DensityContext.Provider>
  );
});
Root.displayName = "Table";
const Head = forwardRef<HTMLTableSectionElement, HTMLAttributes<HTMLTableSectionElement>>(function TableHead(props, ref) {
  return <thead ref={ref} {...props} />;
});
Head.displayName = "Table.Head";
const Body = forwardRef<HTMLTableSectionElement, HTMLAttributes<HTMLTableSectionElement>>(function TableBody({ className, ...props }, ref) {
  return <tbody ref={ref} className={cn("*:h-40", className)} {...props} />;
});
Body.displayName = "Table.Body";
const Row = forwardRef<HTMLTableRowElement, HTMLAttributes<HTMLTableRowElement>>(function TableRow(props, ref) {
  return <tr ref={ref} {...props} />;
});
Row.displayName = "Table.Row";
const HeaderCell = forwardRef<
  HTMLTableCellElement,
  Omit<ThHTMLAttributes<HTMLTableCellElement>, "align"> & { align?: "start" | "end" | undefined; wrap?: boolean | undefined }
>(function TableHeaderCell({ align = "start", wrap = false, className, ...props }, ref) {
  const density = useContext(DensityContext);
  return (
    <th
      ref={ref}
      scope="col"
      className={cn(
        "h-36 table-room text-caption font-medium text-fg-secondary rule-b first:ps-0",
        KAESO_TABLE_VARIANTS.density[density].classes,
        wrap ? "py-8 align-bottom text-balance" : "whitespace-nowrap",
        LAST[align],
        KAESO_TABLE_VARIANTS.align[align].classes,
        className,
      )}
      {...props}
    />
  );
});
HeaderCell.displayName = "Table.HeaderCell";
export interface TableCellProps extends Omit<TdHTMLAttributes<HTMLTableCellElement>, "align"> {
  align?: "start" | "end" | undefined;
  tone?: StatusTone | undefined;
}
const Cell = forwardRef<HTMLTableCellElement, TableCellProps>(function TableCell({ align = "start", tone, className, ...props }, ref) {
  const density = useContext(DensityContext);
  return (
    <td
      ref={ref}
      className={cn(
        "table-room py-10 pb-8 text-fg hairline-b first:ps-0",
        KAESO_TABLE_VARIANTS.density[density].classes,
        LAST[align],
        KAESO_TABLE_VARIANTS.align[align].classes,
        tone && STATUS_TONE_TEXT[tone],
        className,
      )}
      {...props}
    />
  );
});
Cell.displayName = "Table.Cell";

export const Table = Object.assign(Root, { Head, Body, Row, HeaderCell, Cell });
