import { useEffect, useState } from "react";
import { onRecentSignInChange, settleRecentSignIn } from "./recent-sign-in-store";
import { Late } from "~/shell/late";
import { lazyReady } from "~/shell/lazy-ready";

const RecentSignInDialog = lazyReady(() => import("./recent-sign-in-dialog").then((m) => m.default));

export function RecentSignInHost() {
  const [open, setOpen] = useState(false);
  useEffect(() => {
    const stop = onRecentSignInChange(setOpen);
    return () => {
      stop();
      settleRecentSignIn(false);
    };
  }, []);
  if (!open) return null;
  return (
    <Late onFail={() => settleRecentSignIn(false)}>
      <RecentSignInDialog />
    </Late>
  );
}
