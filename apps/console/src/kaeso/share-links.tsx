import { useState, type ReactNode } from "react";
import { AlertDialog, Button, DialogScope, Menu, Tooltip, icons } from "@logicplanes/kaeso-ui";
import { formatDate, formatRelative } from "@logicplanes/kaeso-ui/format";
import { api, data } from "~/api/client";
import type { SharedLinkView } from "~/api/generated/types";
import { sharedLinksKey } from "~/api/queries/shared-links";
import { useApiMutation } from "~/auth/mutation";
import { useSession } from "~/auth/session";
import { t } from "~/i18n";
import { tRich } from "~/i18n/rich";
import { toast } from "~/shell/toast";
import { Named } from "./named";
import { copyLater, useCopied } from "./share-copy";
import { gains } from "./share-parts";

export const audienceLabel = (l: Pick<SharedLinkView, "audience">) =>
  l.audience === "anyone" ? t("kaeso.share.anyone", "Anyone with the link") : t("kaeso.share.onlyMembers", "Only members");

export const endLabel = (l: Pick<SharedLinkView, "expires_at">) =>
  l.expires_at ? t("kaeso.share.until", "Until {date}", { date: formatDate(l.expires_at) }) : t("kaeso.share.noEnd", "No end date");

export const openedLabel = (l: Pick<SharedLinkView, "views" | "last_opened_at">) =>
  l.last_opened_at
    ? t("kaeso.share.opened", "{count, plural, one {Opened once, {when}} other {Opened # times, last {when}}}", {
        count: l.views,
        when: formatRelative(l.last_opened_at),
      })
    : t("kaeso.share.notOpened", "Not opened yet");

/**
 * What can be done with a link that is made: copy it in one press, change it, give it a new address, turn it off. A link from
 * before addresses were kept offers a new one in place of the copy. `onAddress` hears of a link's new address, `null` once it is off.
 */
export function useLinkActions(
  org: string,
  onChange: (link: SharedLinkView) => void,
  onAddress?: (link: SharedLinkView, url: string | null) => void,
): { of: (link: SharedLinkView, compact?: boolean) => ReactNode; dialogs: ReactNode } {
  const { demo } = useSession();
  const [copied, say] = useCopied();
  const [renewing, setRenewing] = useState<SharedLinkView | null>(null);
  const [revoking, setRevoking] = useState<SharedLinkView | null>(null);
  const copy = useApiMutation({
    mutationFn: async (link: SharedLinkView): Promise<string> =>
      data(await api.POST("/platform/v1/orgs/{org}/shared-links/{link}/copy", { params: { path: { org, link: link.id } } })).url,
  });
  const press = (link: SharedLinkView) =>
    copyLater(copy.mutateAsync(link)).then(
      (done) => (done ? say(link.id) : toast.error(t("kaeso.share.notCopied", "The link wasn't copied; try again."))),
      () => undefined,
    );
  return {
    // A read-only demo refuses each of them.
    of: (link, compact) =>
      !demo && (
        <span className="flex items-center gap-4">
          {link.can_copy && (
            <Button
              size="sm"
              variant="ghost"
              icon={copied === link.id ? icons.check : icons.copy}
              aria-label={
                copied === link.id ? t("kaeso.share.linkCopied", "Link copied") : t("kaeso.share.copyNamed", "Copy the link {title}", { title: link.title })
              }
              onClick={() => void press(link)}
            />
          )}
          {!link.can_copy && (
            <Tooltip content={t("kaeso.share.notKept", "From before Kaeso kept addresses; a new one can be copied again")}>
              {compact ? (
                <Button
                  size="sm"
                  variant="ghost"
                  icon={icons.refresh}
                  tooltip={false}
                  aria-label={t("kaeso.share.renewNamed", "New address for {title}", { title: link.title })}
                  onClick={() => setRenewing(link)}
                />
              ) : (
                <Button size="sm" variant="quiet" onClick={() => setRenewing(link)}>
                  {t("kaeso.share.renew", "New address")}
                </Button>
              )}
            </Tooltip>
          )}
          <Menu>
            <Menu.Trigger>
              <Button size="sm" variant="ghost" icon={icons.more} aria-label={t("kaeso.share.actions", "Actions for {title}", { title: link.title })} />
            </Menu.Trigger>
            <Menu.Content align="end">
              <Menu.Item icon={icons.edit} onClick={() => onChange(link)}>
                {t("kaeso.share.edit", "Change")}
              </Menu.Item>
              {link.can_copy && (
                <Menu.Item icon={icons.refresh} onClick={() => setRenewing(link)}>
                  {t("kaeso.share.renew", "New address")}
                </Menu.Item>
              )}
              <Menu.Item icon={icons.blocked} variant="danger" onClick={() => setRevoking(link)}>
                {t("kaeso.share.revoke", "Revoke")}
              </Menu.Item>
            </Menu.Content>
          </Menu>
        </span>
      ),
    dialogs: (
      <>
        <DialogScope open={!!renewing}>{renewing && <Renew org={org} link={renewing} onAddress={onAddress} onClose={() => setRenewing(null)} />}</DialogScope>
        <DialogScope open={!!revoking}>{revoking && <Revoke org={org} link={revoking} onAddress={onAddress} onClose={() => setRevoking(null)} />}</DialogScope>
      </>
    ),
  };
}

interface LinkDialog {
  org: string;
  link: SharedLinkView;
  onAddress: ((link: SharedLinkView, url: string | null) => void) | undefined;
  onClose: () => void;
}

function Renew({ org, link, onAddress, onClose }: LinkDialog) {
  // One with fixed numbers from before never held more, and stays as it is.
  const more = link.live ? gains(link, link.leave_out) : undefined;
  const renew = useApiMutation({
    mutationFn: async (): Promise<string> =>
      data(await api.POST("/platform/v1/orgs/{org}/shared-links/{link}/renew", { params: { path: { org, link: link.id } } })).url,
    invalidates: [sharedLinksKey(org)],
    onSuccess: (url) => onAddress?.(link, url),
  });
  return (
    <AlertDialog
      open
      onOpenChange={(o) => !o && onClose()}
      tone="warning"
      title={t("kaeso.share.renewTitle", "Give it a new address?")}
      description={
        <>
          {tRich("kaeso.share.renewHint", "The old address of {title} stops working at once; send the new one to whoever should have it.", {
            title: <Named>{link.title}</Named>,
          })}
          {more && ` ${t("kaeso.share.renewShows", "The page then also shows {what}.", { what: more })}`}
        </>
      }
      confirmLabel={t("kaeso.share.renewCopy", "Copy new address")}
      loading={renew.isPending}
      onConfirm={async () => {
        const url = renew.mutateAsync();
        if (await copyLater(url)) toast.success(t("kaeso.share.renewed", "New address copied; the old one no longer works"));
        else toast(t("kaeso.share.renewedOnly", "The address is new; copy it from the list"));
      }}
    />
  );
}

function Revoke({ org, link, onAddress, onClose }: LinkDialog) {
  const revoke = useApiMutation({
    mutationFn: async () => {
      await api.DELETE("/platform/v1/orgs/{org}/shared-links/{link}", { params: { path: { org, link: link.id } } });
    },
    invalidates: [sharedLinksKey(org)],
    onSuccess: () => {
      onAddress?.(link, null);
      toast(t("org.shared.revoked", "{title} no longer works", { title: link.title }));
    },
  });
  return (
    <AlertDialog
      open
      onOpenChange={(o) => !o && onClose()}
      tone="danger"
      title={t("org.shared.revokeTitle", "Revoke link?")}
      description={tRich(
        "org.shared.revokeHint",
        "{title} stops opening at once; {count, plural, =0 {nobody has opened it yet} one {it was opened once} other {it was opened # times}}.",
        { title: <Named>{link.title}</Named>, count: link.views },
      )}
      confirmLabel={t("org.shared.revokeLink", "Revoke link")}
      loading={revoke.isPending}
      onConfirm={() => revoke.mutateAsync()}
    />
  );
}
