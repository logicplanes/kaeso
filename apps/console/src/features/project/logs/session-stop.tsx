import { useState } from "react";
import { queryOptions, useQuery } from "@tanstack/react-query";
import { Badge, Button, Dialog, DialogScope, Select, Text } from "@logicplanes/kaeso-ui";
import { formatDate } from "@logicplanes/kaeso-ui/format";
import { api, data } from "~/api/client";
import type { HeldSessionView } from "~/api/generated/types";
import { useApiMutation } from "~/auth/mutation";
import { useProjectRights } from "~/auth/rights";
import { toast } from "~/shell/toast";
import { t } from "~/i18n";

const heldKey = (org: string, project: string) => ["orgs", org, "projects", project, "sessions", "held"];

// Another gateway's stop reaches this one within seconds; a page that shows a session asks again as often.
export const heldSessionsQuery = (org: string, project: string) =>
  queryOptions({
    queryKey: heldKey(org, project),
    staleTime: 10_000,
    refetchInterval: 15_000,
    queryFn: async (): Promise<HeldSessionView[]> =>
      data(await api.GET("/platform/v1/orgs/{org}/projects/{project}/sessions/held", { params: { path: { org, project } } })).data,
  });

const RULES: Record<string, () => string> = {
  repeats: () => t("limits.protection.repeats", "Repeated steps"),
  errors: () => t("limits.protection.errors", "Repeated errors"),
  stalls: () => t("limits.protection.stalls", "Replies that add nothing"),
  bursts: () => t("limits.protection.bursts", "Bursts"),
};

/** Who or what holds a session, and until when, in a few words. */
export function heldLabel(h: HeldSessionView): string {
  const by =
    h.by === "person"
      ? h.stopped_by
        ? t("logs.stop.byPerson", "{name} stopped it", { name: h.stopped_by })
        : t("logs.stop.bySomeone", "Someone stopped it")
      : t("logs.stop.byRule", "{rule} tripped", { rule: (RULES[h.rule ?? ""] ?? (() => h.rule ?? ""))() });
  return h.until && h.timed ? t("logs.stop.until", "{by}, until {time}", { by, time: formatDate(h.until, { time: true }) }) : by;
}

const FOR = (): { value: string; label: string }[] => [
  { value: "resumed", label: t("logs.stop.untilResumed", "Until someone resumes it, at most 7 days") },
  { value: "15", label: t("logs.stop.minutes", "For {count, plural, one {# minute} other {# minutes}}", { count: 15 }) },
  { value: "60", label: t("logs.stop.hours", "For {count, plural, one {# hour} other {# hours}}", { count: 1 }) },
  { value: "1440", label: t("logs.stop.days", "For {count, plural, one {# day} other {# days}}", { count: 1 }) },
];

function StopDialog({ org, project, session, onClose }: { org: string; project: string; session: string; onClose: () => void }) {
  const [minutes, setMinutes] = useState("resumed");
  const stop = useApiMutation({
    mutationFn: async (m: string): Promise<HeldSessionView> =>
      data(
        await api.POST("/platform/v1/orgs/{org}/projects/{project}/sessions/{session}/stop", {
          params: { path: { org, project, session } },
          body: m === "resumed" ? {} : { minutes: Number(m) },
        }),
      ),
    invalidates: [heldKey(org, project)],
    onSuccess: () => {
      onClose();
      toast.success(t("logs.stop.stopped", "Session stopped"));
    },
  });
  return (
    <Dialog
      open
      busy={stop.isPending}
      onOpenChange={(o) => !o && onClose()}
      size="sm"
      title={t("logs.stop.title", "Stop this session?")}
      description={t("logs.stop.description", "Its running requests end now, and later ones are refused with your name. Other sessions go on.")}
      onSubmit={() => stop.mutate(minutes)}
      footer={
        <>
          <Dialog.Close>
            <Button>{t("common.cancel", "Cancel")}</Button>
          </Dialog.Close>
          <Button variant="danger" loading={stop.isPending} onClick={() => stop.mutate(minutes)}>
            {t("logs.stop.stop", "Stop session")}
          </Button>
        </>
      }
    >
      <Select label={t("logs.stop.for", "How long")} fullWidth value={minutes} onValueChange={setMinutes} options={FOR()} />
    </Dialog>
  );
}

/**
 * Stops a session of the project, or lets a stopped or slowed one go on; with its state beside it. Shows nothing to someone
 * who may neither stop sessions nor see that one is held.
 */
export function SessionStop({ org, project, session, size = "sm" }: { org: string; project: string; session: string; size?: "sm" | "md" }) {
  const rights = useProjectRights(org, project);
  const canStop = rights.has("sessions.stop");
  const held = useQuery(heldSessionsQuery(org, project));
  // A person's stop refuses the session's requests whatever a rule does, so it shows first.
  const holds = held.data?.filter((h) => h.session_id === session) ?? [];
  const hold = holds.find((h) => h.by === "person") ?? holds[0];
  const [stopping, setStopping] = useState(false);
  const resume = useApiMutation({
    mutationFn: async () =>
      data(
        await api.POST("/platform/v1/orgs/{org}/projects/{project}/sessions/{session}/resume", {
          params: { path: { org, project, session } },
        }),
      ),
    invalidates: [heldKey(org, project)],
    onSuccess: () => toast.success(t("logs.stop.resumed", "Session goes on")),
    // Already gone elsewhere: show what holds it now.
    onError: () => void held.refetch(),
  });
  if (!hold && !canStop) return null;
  return (
    <span className="flex min-w-0 flex-wrap items-center gap-8">
      {hold && (
        <>
          <Badge tone={hold.action === "stop" ? "danger" : "warning"}>
            {hold.action === "stop" ? t("logs.stop.badgeStopped", "Stopped") : t("logs.stop.badgeSlowed", "Slowed down")}
          </Badge>
          <Text variant="small" tone="secondary" className="min-w-0 truncate">
            {heldLabel(hold)}
          </Text>
        </>
      )}
      {canStop &&
        (hold ? (
          <Button size={size} loading={resume.isPending} onClick={() => resume.mutate()}>
            {t("logs.stop.resume", "Resume")}
          </Button>
        ) : (
          <Button size={size} variant="danger" onClick={() => setStopping(true)}>
            {t("logs.stop.stop", "Stop session")}
          </Button>
        ))}
      <DialogScope open={stopping}>{stopping && <StopDialog org={org} project={project} session={session} onClose={() => setStopping(false)} />}</DialogScope>
    </span>
  );
}
