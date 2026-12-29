import { fetched } from "~/shell/route-file";

type InApp = typeof import("~/features/sign-in/in-app");

let part: InApp | undefined;

export const loadedInApp = (): InApp | undefined => part;

/** What the sign-in page needs only in the Kaeso app. Its route waits for this there, so the first frame is whole; a browser never asks for it. */
export const loadInApp = (): Promise<InApp> => fetched(() => import("~/features/sign-in/in-app")).then((m) => (part = m));
