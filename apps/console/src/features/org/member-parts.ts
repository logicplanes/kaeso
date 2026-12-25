import { onPress } from "~/shell/on-press";

// What the Members page opens with a press: its code comes then, or a moment before (`Reach`).
export const InviteDialog = onPress(
  () => import("./invite-dialog"),
  (m) => m.InviteDialog,
);
export const CreateGroupDialog = onPress(
  () => import("./group-dialog"),
  (m) => m.CreateGroupDialog,
);
export const RoleDialog = onPress(
  () => import("./role-dialog"),
  (m) => m.RoleDialog,
);
