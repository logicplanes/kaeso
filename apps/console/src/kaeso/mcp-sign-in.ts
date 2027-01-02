import { useEffect, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { safeHref } from "@logicplanes/kaeso-ui/markdown";
import { api, data } from "~/api/client";
import type { McpConnectionView, McpServerView } from "~/api/generated/types";
import { mcpServerQuery } from "~/api/queries/mcp-servers";
import { useApiMutation } from "~/auth/mutation";
import { t } from "~/i18n";
import { toast } from "~/shell/toast";
import { openSignInTab, type SignInTab } from "./sign-in-tab";

export const POLL_MS = 2000;
// The sign-in address Kaeso hands out is valid for 10 minutes.
export const SIGN_IN_MS = 10 * 60_000;

// The address comes from the server's metadata, so the console leaves only for a web page.
export function signInPage(url: string): string | null {
  const href = safeHref(url);
  if (href && /^https?:/.test(href)) return href;
  toast.error(t("orgHome.mcp.signInAddress", "The sign-in address can't be opened; check the server."));
  return null;
}

/** Whether a sign-in begun when the connection was last changed at `since` has ended in one. */
export const signedInSince = (connection: McpConnectionView | null | undefined, since: string | null): boolean =>
  !!connection && !connection.signed_out && connection.updated_at !== since;

type Begin = { tab: SignInTab; ensure: () => Promise<string> };
type Waiting = { server: string; since: string | null };

export function useMcpSignIn(org: string) {
  const [waiting, setWaiting] = useState<Waiting | null>(null);
  const [link, setLink] = useState<string | null>(null);
  const [expired, setExpired] = useState(false);
  const [server, setServer] = useState<McpServerView | null>(null);
  const watched = useQuery({
    ...mcpServerQuery(org, waiting?.server ?? ""),
    enabled: !!waiting,
    refetchInterval: waiting ? POLL_MS : false,
  });
  const seen = watched.data;
  const connected = waiting && seen && signedInSince(seen.connection, waiting.since) ? seen : null;
  if (connected) {
    setServer(connected);
    setWaiting(null);
    setLink(null);
  }
  useEffect(() => {
    if (!waiting) return;
    const end = window.setTimeout(() => {
      setWaiting(null);
      setExpired(true);
    }, SIGN_IN_MS);
    return () => window.clearTimeout(end);
  }, [waiting]);
  const begin = useApiMutation({
    mutationFn: async ({ ensure }: Begin) => {
      const id = await ensure();
      return data(await api.POST("/platform/v1/orgs/{org}/mcp-servers/{server}/connection", { params: { path: { org, server: id } }, body: { oauth: {} } }));
    },
    invalidates: [["orgs", org, "mcp-servers"]],
    onSuccess: (answer, { tab }) => {
      setExpired(false);
      setServer(null);
      const url = answer.redirect_url ? signInPage(answer.redirect_url) : null;
      if (answer.redirect_url && !url) {
        tab.close();
        setLink(null);
        return;
      }
      setWaiting({ server: answer.server.id, since: answer.server.connection?.updated_at ?? null });
      if (url) tab.show(url);
      else tab.close();
      setLink(tab.blocked ? url : null);
    },
    onError: (_error, { tab }) => tab.close(),
  });
  return {
    start: (ensure: () => Promise<string>) => begin.mutate({ tab: openSignInTab(), ensure }),
    starting: begin.isPending,
    waiting: !!waiting,
    link,
    expired,
    server,
  };
}
