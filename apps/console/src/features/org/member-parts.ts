import { lazyModule } from "@logicplanes/kaeso-ui/utils";
import { onPress } from "~/shell/on-press";

// What the Members page opens with a press: its code comes then, or a moment before (`Reach`).
export const InviteDialog = onPress(
  lazyModule(() => import("./invite-dialog"), { base: () => import.meta.url }),
  (m) => m.InviteDialog,
);
export const CreateGroupDialog = onPress(
  lazyModule(() => import("./group-dialog"), { base: () => import.meta.url }),
  (m) => m.CreateGroupDialog,
);
export const RoleDialog = onPress(
  lazyModule(() => import("./role-dialog"), { base: () => import.meta.url }),
  (m) => m.RoleDialog,
);
