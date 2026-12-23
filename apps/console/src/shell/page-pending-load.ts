import { lazyPending } from "./lazy-pending";

export const PagePending = lazyPending(() => import("./page-pending").then((m) => m.PagePending));
