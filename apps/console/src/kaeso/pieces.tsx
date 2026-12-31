/**
 * Pieces a line sets apart with dots ("203.0.113.7 · signed in 2 days ago"). A line that is too long breaks before a whole
 * piece, and the dot between the two shows at neither line's end.
 */
export function Pieces({ children }: { children: string }) {
  return (
    <span className="block overflow-x-clip">
      <span className="-ms-12 flex flex-wrap">
        {children.split(/\s·\s/).map((piece, i) => (
          <span key={i} className="flex min-w-0">
            <span className="w-12 shrink-0 text-center">{i > 0 && " · "}</span>
            <span className="min-w-0">{piece}</span>
          </span>
        ))}
      </span>
    </span>
  );
}
