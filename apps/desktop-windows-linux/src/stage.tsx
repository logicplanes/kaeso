import type { ReactNode } from "react";
import { Icon, Logo, cn, icons } from "@logicplanes/kaeso-ui";

export type Mark = "kaeso" | keyof typeof icons;

// One idea a page: a mark, what it is about, and what to do next, always at the same height, so that nothing jumps from one
// step to the next.
export function Stage({
  mark = "kaeso",
  title,
  hint,
  alert = false,
  busy = false,
  wide = false,
  children,
  foot,
}: {
  mark?: Mark;
  title: string;
  hint?: ReactNode;
  alert?: boolean;
  busy?: boolean;
  wide?: boolean;
  children?: ReactNode;
  foot?: ReactNode;
}) {
  return (
    <main aria-busy={busy || undefined} className="stage flex min-h-dvh flex-col items-center bg-panel px-24 text-fg">
      <div className="flex w-full flex-1 flex-col items-center">
        <span aria-hidden className="stage-mark">
          {mark === "kaeso" ? (
            <Logo.Icon decorative className="h-64" />
          ) : (
            <span className="flex size-64 items-center justify-center rounded-frame bg-fill-1 text-fg-secondary">
              <Icon icon={icons[mark]} size="lg" />
            </span>
          )}
        </span>
        <div role={alert ? "alert" : "status"} className="flex w-full flex-col items-center text-center">
          <h1 className="max-w-560 text-title-lg font-semibold text-balance wrap-anywhere">{title}</h1>
          {hint !== undefined && <p className="mt-8 w-full max-w-480 text-body-lg text-pretty whitespace-pre-line text-fg-secondary wrap-anywhere">{hint}</p>}
        </div>
        <div className={cn("mt-28 flex w-full flex-col", wide ? "max-w-480" : "max-w-360")}>{children}</div>
      </div>
      {foot !== undefined && <div className="flex justify-center pt-24 pb-20">{foot}</div>}
    </main>
  );
}

export function Quiet({ children }: { children: ReactNode }) {
  return <div className="mt-12 flex flex-wrap items-center justify-center gap-4">{children}</div>;
}
