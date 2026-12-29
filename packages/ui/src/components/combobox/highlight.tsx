import { Fragment, forwardRef } from "react";
import { marksIn, searchFor, type Mark } from "../command-palette/find.js";

export interface HighlightProps {
  text: string;
  query: string;
}

// The letters that were typed at full strength, the rest a step back: by colour alone, or a name would move with every letter.
export const Marked = forwardRef<HTMLSpanElement, { text: string; marks: readonly Mark[] }>(function Marked({ text, marks }, ref) {
  let at = 0;
  return (
    <span ref={ref} className="text-fg-secondary group-data-disabled/item:text-fg-disabled">
      {marks.map(([start, end]) => {
        const before = text.slice(at, start);
        at = end;
        return (
          <Fragment key={start}>
            {before}
            <span className="text-fg group-data-disabled/item:text-fg-disabled">{text.slice(start, end)}</span>
          </Fragment>
        );
      })}
      {text.slice(at)}
    </span>
  );
});
Marked.displayName = "Marked";

export const Highlight = forwardRef<HTMLSpanElement, HighlightProps>(function Highlight({ text, query }, ref) {
  const marks = query.trim() ? marksIn({ label: text }, searchFor(query)) : [];
  // Found by something else the row says, or by letters far apart: nothing in it is worth more than the rest.
  return marks.length ? <Marked ref={ref} text={text} marks={marks} /> : <span ref={ref}>{text}</span>;
});
Highlight.displayName = "Highlight";
