import type { ReactNode } from "react";

export function Status({
  mark,
  title,
  description,
  actions,
  note,
  alert = false,
}: {
  mark: ReactNode;
  title: string;
  description: string;
  actions: ReactNode;
  note?: ReactNode;
  alert?: boolean;
}) {
  return (
    <main className="flex min-h-dvh flex-col bg-panel px-24 text-fg">
      <div role={alert ? "alert" : "status"} className="optical-centre flex min-h-full flex-1 flex-col items-center py-32 text-center">
        <span aria-hidden className="flex size-72 items-center justify-center rounded-frame bg-fill-1 text-fg-secondary">
          {mark}
        </span>
        <h1 className="mt-20 max-w-480 text-title-lg font-semibold text-balance wrap-anywhere">{title}</h1>
        <p className="mt-8 max-w-400 text-body-lg text-pretty text-fg-secondary wrap-anywhere">{description}</p>
        <div className="mt-28 flex flex-wrap items-center justify-center gap-8">{actions}</div>
        {note !== undefined && <p className="mt-16 text-small text-fg-secondary">{note}</p>}
      </div>
    </main>
  );
}
