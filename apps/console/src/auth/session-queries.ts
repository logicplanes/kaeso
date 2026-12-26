import { queryOptions } from "@tanstack/react-query";
import { api, data } from "~/api/client";
import { isApiError } from "~/api/errors";
import type { MyMembership, WhoAmI } from "~/api/generated/types";
import { forgetNotes, ownNotes } from "./user-data";
import { sessionAs, viewingAs } from "./view-as";

// Every page asks who is signed in before it shows anything, the sign-in too.
const ended = (error: unknown): never => {
  if (isApiError(error) && error.type === "authentication") forgetNotes();
  throw error;
};

export const sessionQuery = queryOptions({
  queryKey: ["session"],
  queryFn: async (): Promise<WhoAmI> => {
    const [who, { setFormatTimeZone }] = await Promise.all([
      api.GET("/platform/v1/auth/session").then(data).catch(ended),
      import("@logicplanes/kaeso-ui/format"),
    ]);
    setFormatTimeZone(who.timezone);
    ownNotes(who.user.id);
    return sessionAs(who);
  },
  staleTime: 60_000,
});

export const membershipsQuery = queryOptions({
  queryKey: ["me", "memberships"],
  queryFn: async (): Promise<MyMembership[]> => {
    const view = viewingAs();
    const all = data(await api.GET("/platform/v1/me/memberships")).data;
    return view ? all.filter((m) => m.org_id === view.org) : all;
  },
});
