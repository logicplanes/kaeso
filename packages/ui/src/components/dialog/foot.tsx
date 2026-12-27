import { useState } from "react";
import { cn } from "../../utils/cn.js";

/** The dialog's two answers, which stay on one line whatever stands before them. */
export const DIALOG_ANSWERS = "ms-auto max-w-full dialog-actions foot:contents";

/** The reason Enter was answered with while the main button is off, until the reason is another one. `refuse` gives it, if there is one. */
export function useRefused(blocked: string | null | undefined): readonly [refused: string | null, refuse: () => boolean] {
  const [refused, setRefused] = useState<string | null>(null);
  if (refused && refused !== blocked) setRefused(null);
  return [
    refused,
    () => {
      if (blocked) setRefused(blocked);
      return !!blocked;
    },
  ];
}

/** The reason beside the dialog's two answers, where there is room, so nothing moves; over them on a phone, or where something
    else has that room (`taken`). */
export const refusal = (reason: string | null, taken: boolean) =>
  reason && (
    <p
      role="alert"
      data-dialog-refused=""
      className={cn("min-w-0 flex-1 foot:min-h-0 text-small text-fg-secondary text-balance wrap-anywhere", taken ? "order-first basis-full" : "basis-120 pe-8")}
    >
      {reason}
    </p>
  );
