import { useEffect, useState } from "react";
import { Late } from "~/shell/late";
import { lazyReady } from "./lazy-ready";

const FeedbackDialog = lazyReady(() => import("./late-windows").then(async (late) => (await late.feedbackDialog()).default));

let show: (() => void) | null = null;
let asked = false;

export function openFeedback(): void {
  if (show) show();
  else asked = true;
}

// Among the shell's late listeners, so the first load names none of the dialog's chunks, and outside the sidebar, so the
// dialog stays open when the phone's navigation sheet that offered it closes. A click that came before it mounted counts.
export function FeedbackHost() {
  const [open, setOpen] = useState<boolean | null>(null);
  useEffect(() => {
    const fn = () => setOpen(true);
    show = fn;
    if (asked) {
      asked = false;
      fn();
    }
    return () => {
      show = null;
    };
  }, []);
  if (open === null) return null;
  return (
    <Late asked={open} onFail={() => setOpen(false)}>
      <FeedbackDialog open={open} onClose={() => setOpen(false)} />
    </Late>
  );
}
