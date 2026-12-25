import { CellInset, DashboardCell, Skeleton } from "@logicplanes/kaeso-ui";

export const LEAD_ROWS = 6;

/** The room of a glance's first list while its code loads, of as many `rows` as it will have where that is known; the list itself would weigh on the first load it waits behind. */
export function GlancePending({ className, rows = LEAD_ROWS }: { className: string; rows?: number }) {
  return (
    <DashboardCell className={className} title={" "}>
      <CellInset>
        <div aria-busy className="mt-12 flex flex-col gap-24">
          {Array.from({ length: rows }, (_, i) => (
            <Skeleton key={i} shape="line" className={i % 2 ? "w-120" : "w-160"} />
          ))}
        </div>
      </CellInset>
    </DashboardCell>
  );
}
