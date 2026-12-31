import { queryOptions } from "@tanstack/react-query";
import { api, data } from "../client";
import type { AnnouncementsView, InstanceAnnouncementsView } from "../generated/types";
import { locale } from "~/i18n";

export const announcementsQuery = queryOptions({
  queryKey: ["me", "announcements"],
  queryFn: async (): Promise<AnnouncementsView> => data(await api.GET("/platform/v1/me/announcements", { params: { query: { locale: locale() } } })),
});

export const instanceAnnouncementsQuery = queryOptions({
  queryKey: ["instance", "announcements"],
  queryFn: async (): Promise<InstanceAnnouncementsView> => data(await api.GET("/platform/v1/instance/announcements")),
  staleTime: 60_000,
});
