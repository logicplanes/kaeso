import { useEffect, useState } from "react";
import { Late } from "~/shell/late";
import { lazyReady } from "./lazy-ready";

const CreateOrgDialog = lazyReady(() => import("./create-org-dialog").then((m) => m.default));

const listeners = new Set<() => void>();

export function openCreateOrg(): void {
  for (const l of listeners) l();
}

// Outside the sidebar, so the dialog stays open when the phone's navigation sheet that offered it closes.
export function CreateOrgHost() {
  const [open, setOpen] = useState(false);
  useEffect(() => {
    const show = () => setOpen(true);
    listeners.add(show);
    return () => void listeners.delete(show);
  }, []);
  if (!open) return null;
  return (
    <Late onFail={() => setOpen(false)}>
      <CreateOrgDialog onClose={() => setOpen(false)} />
    </Late>
  );
}
