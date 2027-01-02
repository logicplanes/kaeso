import { Skeleton } from "@logicplanes/kaeso-ui";

const PLATE = "min-w-0 rounded-panel bg-fill-1";
const line = (className: string) => <Skeleton shape="line" className={className} />;

/** A whole overview that is on its way, `under` a release's banner where one stood at the last visit. */
export const OverviewWaits = ({ under }: { under: boolean }) => (
  <div className="today-page flex min-h-full flex-col gap-8 px-gutter pt-8 pb-24">
    {under && <div className="h-44 shrink-0 rounded-panel shadow-ring" />}
    <Waiting />
  </div>
);

/** The board's own shape while its figures are on their way: the dial's face, and lines where words will stand. index.html draws the same before any code is in. */
export function Waiting() {
  return (
    <div className="today-board" aria-busy>
      <section className={`today-dial relative ${PLATE} [grid-area:dial]`}>
        <svg viewBox="0 0 200 200" className="absolute inset-0 m-auto h-4/5 w-4/5" aria-hidden>
          <circle className="today-face" cx={100} cy={100} r={92} pathLength={96} />
        </svg>
      </section>
      <section className={`${PLATE} p-20 [grid-area:need]`}>{line("w-3/5")}</section>
      <section className={`today-small ${PLATE} p-20 [grid-area:one]`}>{line("w-3/5")}</section>
      <section className={`today-small ${PLATE} p-20 [grid-area:two]`}>{line("w-3/5")}</section>
      <div className="today-low">
        <section className={`today-month ${PLATE} p-20 [grid-area:month]`}>{line("w-2/5")}</section>
        <section className={`${PLATE} p-20 [grid-area:hours]`}>{line("w-2/5")}</section>
      </div>
    </div>
  );
}
