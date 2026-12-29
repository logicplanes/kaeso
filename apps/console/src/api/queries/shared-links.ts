import { queryOptions } from "@tanstack/react-query";
import { api, data } from "../client";
import type { SharedLinkCreate, SharedLinkView, SharedView } from "../generated/types";

export const sharedLinksKey = (org: string) => ["orgs", org, "shared-links"];

export const sharedLinksQuery = (org: string) =>
  queryOptions({
    queryKey: sharedLinksKey(org),
    queryFn: async (): Promise<SharedLinkView[]> => data(await api.GET("/platform/v1/orgs/{org}/shared-links", { params: { path: { org } } })).data,
  });

/** What a link would show, or one that is made: everything its maker sees, for the window to show each choice of what to hide at once. */
export const sharePreviewQuery = (org: string, of: { link: string } | { body: SharedLinkCreate }) =>
  queryOptions({
    queryKey: [...sharedLinksKey(org), "preview", of],
    retry: false,
    staleTime: 60_000,
    refetchOnWindowFocus: false,
    meta: { quiet: true },
    queryFn: async (): Promise<SharedView> =>
      "link" in of
        ? data(await api.GET("/platform/v1/orgs/{org}/shared-links/{link}/preview", { params: { path: { org, link: of.link } } }))
        : data(await api.POST("/platform/v1/orgs/{org}/shared-links/preview", { params: { path: { org } }, body: of.body })),
  });

export const sharedViewQuery = (token: string) =>
  queryOptions({
    queryKey: ["share", token],
    retry: false,
    refetchOnWindowFocus: false,
    // Somebody reads these numbers; they change on opening the page anew, as it says when they were counted.
    refetchOnReconnect: false,
    meta: { quiet: true },
    queryFn: async (): Promise<SharedView> => data(await api.GET("/platform/v1/share/{token}", { params: { path: { token } } })),
  });
