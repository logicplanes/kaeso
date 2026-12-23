import { lazyPending } from "./lazy-pending";

export const SessionPending = lazyPending(() => import("./pending").then((m) => m.SessionPending));
