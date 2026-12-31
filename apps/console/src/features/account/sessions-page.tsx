import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { AlertDialog, Badge, Button, DialogScope, SettingsGroup, SettingsRow, Section } from "@logicplanes/kaeso-ui";
import { toast } from "~/shell/toast";
import { formatRelative } from "@logicplanes/kaeso-ui/format";
import { api, data } from "~/api/client";
import type { SessionListItem } from "~/api/generated/types";
import { mySessionsQuery } from "~/api/queries/me";
import { useApiMutation } from "~/auth/mutation";
import { LoadFailed } from "~/features/org/load-failed";
import { sessionMethodLabel } from "~/format/labels";
import { describeUserAgent } from "~/format/user-agent";
import { SettingsLoading, SettingsPage } from "~/shell/settings-page";
import { t } from "~/i18n";
import { Pieces } from "~/kaeso/pieces";
import { deviceIcon } from "./device-icon";

export function SessionsPage() {
  const sessions = useQuery(mySessionsQuery);
  const [ending, setEnding] = useState<SessionListItem | null>(null);
  const [endOpen, setEndOpen] = useState(false);
  const [all, setAll] = useState(false);
  const end = (s: SessionListItem) => {
    setEnding(s);
    setEndOpen(true);
  };
  const list = [...(sessions.data ?? [])].sort(
    (a, b) => Date.parse(b.last_used_at) - Date.parse(a.last_used_at) || Date.parse(b.signed_in_at) - Date.parse(a.signed_in_at),
  );
  const here = list.find((s) => s.current);
  const others = list.filter((s) => !s.current);
  const row = (s: SessionListItem) => (
    <SettingsRow
      key={s.id}
      icon={deviceIcon(s.user_agent)}
      title={
        <span className="flex flex-wrap items-center gap-8">
          {describeUserAgent(s.user_agent)}
          <Badge>{sessionMethodLabel(s.method)}</Badge>
          {s.second_factor && <Badge>{t("account.twoFactorBadge", "Two-factor")}</Badge>}
        </span>
      }
      description={
        <Pieces>
          {t("account.sessionDetail", "{address} · used {used} · signed in {signedIn}", {
            address: s.ip ?? t("account.unknownAddress", "Unknown address"),
            used: formatRelative(s.last_used_at),
            signedIn: formatRelative(s.signed_in_at),
          })}
        </Pieces>
      }
      control={
        s.current ? undefined : (
          <Button size="sm" variant="ghost" onClick={() => end(s)}>
            {t("account.endSession", "End session")}
          </Button>
        )
      }
    />
  );
  return (
    <SettingsPage title={t("account.sessions", "Sessions")} context={t("account.title", "Account")}>
      {sessions.isError ? (
        <LoadFailed query={sessions} title={t("account.sessionsFailed", "Your sessions couldn't load")} />
      ) : sessions.isPending ? (
        <SettingsLoading
          sections={[
            { title: t("account.thisDevice", "This device"), rows: 1 },
            { title: t("account.otherSessions", "Other sessions"), rows: 2 },
          ]}
        />
      ) : (
        <>
          {here && (
            <Section spacing="settings" title={t("account.thisDevice", "This device")}>
              <SettingsGroup>{row(here)}</SettingsGroup>
            </Section>
          )}
          {others.length > 0 && (
            <Section
              spacing="settings"
              title={t("account.otherSessions", "Other sessions")}
              actions={
                <Button size="sm" onClick={() => setAll(true)}>
                  {t("account.signOutAll", "Sign out all")}
                </Button>
              }
            >
              <SettingsGroup>{others.map(row)}</SettingsGroup>
            </Section>
          )}
        </>
      )}
      {ending && (
        <DialogScope open={endOpen}>
          <EndSessionDialog session={ending} open={endOpen} onOpenChange={setEndOpen} />
        </DialogScope>
      )}
      <DialogScope open={all}>
        <SignOutEverywhereDialog others={others.length} open={all} onOpenChange={setAll} />
      </DialogScope>
    </SettingsPage>
  );
}

function EndSessionDialog({ session, open, onOpenChange }: { session: SessionListItem; open: boolean; onOpenChange: (open: boolean) => void }) {
  const end = useApiMutation({
    mutationFn: async () => {
      await api.DELETE("/platform/v1/me/sessions/{session}", { params: { path: { session: session.id } } });
    },
    invalidates: [["me", "sessions"]],
    onSuccess: () => {
      onOpenChange(false);
      toast(t("account.sessionEnded", "Session ended"));
    },
  });
  return (
    <AlertDialog
      open={open}
      onOpenChange={onOpenChange}
      tone="warning"
      title={t("account.endSessionConfirm", "End this session?")}
      description={t("account.endSessionConfirmHint", "{device} is signed out at once.", { device: describeUserAgent(session.user_agent) })}
      confirmLabel={t("account.endSession", "End session")}
      loading={end.isPending}
      onConfirm={() => end.mutateAsync()}
    />
  );
}

function SignOutEverywhereDialog({ others, open, onOpenChange }: { others: number; open: boolean; onOpenChange: (open: boolean) => void }) {
  const revokeAll = useApiMutation({
    mutationFn: async () => data(await api.POST("/platform/v1/me/sessions/revoke-all")),
    invalidates: [["me", "sessions"]],
    onSuccess: (r) => {
      onOpenChange(false);
      toast(t("account.signedOutOthers", "{count, plural, one {Signed out of # other session} other {Signed out of # other sessions}}", { count: r.revoked }));
    },
  });
  return (
    <AlertDialog
      open={open}
      onOpenChange={onOpenChange}
      tone="warning"
      title={t("account.signOutEverywhereConfirm", "Sign out everywhere else?")}
      description={t(
        "account.signOutEverywhereConfirmHint",
        "{count, plural, one {# other session ends} other {# other sessions end}}; this one stays signed in.",
        { count: others },
      )}
      confirmLabel={t("account.signOutAll", "Sign out all")}
      loading={revokeAll.isPending}
      onConfirm={() => revokeAll.mutateAsync()}
    />
  );
}
