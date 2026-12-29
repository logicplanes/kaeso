import { useId, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { Button, CopyButton, Dialog, List, Section, StepDialog, Text, icons } from "@logicplanes/kaeso-ui";
import { api, data } from "~/api/client";
import type { SharedLinkSecret, SharedLinkUpdate, SharedLinkView, SharedView } from "~/api/generated/types";
import { sharedLinksKey, sharedLinksQuery, sharePreviewQuery } from "~/api/queries/shared-links";
import { useApiMutation } from "~/auth/mutation";
import { useMembership, useSession } from "~/auth/session";
import { periodWords } from "~/features/share/shared-view";
import { daysBetween } from "~/format/period";
import { common } from "~/i18n/common";
import { t } from "~/i18n";
import { toast } from "~/shell/toast";
import { usePhone } from "~/shell/use-phone";
import { NEVER, type ShareKind, type ShareTarget } from "./share-button";
import { choicesOf, flags, ShareChoices, shownBy, titleOf, untilLabel, type Choices } from "./share-choices";
import { gains } from "./share-parts";
import { copyLater, useCopied } from "./share-copy";
import { audienceLabel, endLabel, openedLabel, useLinkActions } from "./share-links";
import { ShareMiniature } from "./share-miniature";
import { useEdited } from "./unsaved";

const LONGEST = 400;
// More links than these to one page wait behind a press, so the choices stay in view.
const FEW = 3;

const intoView = (el: HTMLElement | null) => el?.scrollIntoView({ block: "nearest" });

interface Policy {
  anyone: boolean;
  maxDays: number | null;
}

const sameView = (l: SharedLinkView, target: ShareTarget) => l.kind === target.kind && l.project == target.project && l.member == target.member;

export default function ShareDialog({
  org,
  target,
  onClose,
  ...policy
}: Policy & {
  org: string;
  target: ShareTarget & { scope: string };
  onClose: () => void;
}) {
  const session = useSession();
  const phone = usePhone();
  const readOnly = useId();
  const picture = useMembership(org)?.org_avatar_url ?? undefined;
  const days = Math.min(LONGEST, daysBetween(target.from, target.to).length);
  const about = {
    kind: target.kind,
    ...(target.project ? { project: target.project } : {}),
    ...(target.member ? { member: target.member } : {}),
  };
  const [choices, setChoices] = useState<Choices>({
    title: null,
    live: true,
    costs: false,
    hidden: [],
    left: [],
    audience: "members",
    expires: Math.min(30, policy.maxDays ?? 30),
  });
  const [changing, setChanging] = useState<SharedLinkView | null>(null);
  const [made, setMade] = useState<{ of: string; id: string; url: string } | null>(null);
  const [byHand, setByHand] = useState(false);
  const [every, setEvery] = useState(false);
  const [copied, say] = useCopied();
  const title = titleOf(choices, target.kind, !!target.project, target.scope);
  const preview = useQuery(
    sharePreviewQuery(org, { body: { ...about, live: true, days, show_costs: target.costs, expires_in_days: Math.min(1, policy.maxDays ?? 1) } }),
  );
  const links = useQuery(sharedLinksQuery(org));
  const here = (links.data ?? []).filter((l) => sameView(l, target));
  const now = JSON.stringify([choices, title]);
  const create = useApiMutation({
    mutationFn: async (): Promise<SharedLinkSecret> =>
      data(
        await api.POST("/platform/v1/orgs/{org}/shared-links", {
          params: { path: { org } },
          body: {
            ...about,
            title: title.trim(),
            live: choices.live,
            ...(choices.live ? { days } : { from: target.from, to: target.to }),
            ...flags(choices),
            ...(typeof choices.expires === "number" ? { expires_in_days: choices.expires } : {}),
          },
        }),
      ),
    invalidates: [sharedLinksKey(org)],
    onSuccess: (r) => setMade({ of: now, id: r.link.id, url: r.url }),
  });
  // The same choices are the same link: pressing again, or sending it after copying it, makes no second one.
  const address = () => (made?.of === now ? Promise.resolve(made.url) : create.mutateAsync().then((r) => r.url));
  const ready = !session.demo && !!title.trim() && !create.isPending;
  const copy = () => {
    const url = address();
    void copyLater(url).then(
      (done) => (done ? say("link") : setByHand(true)),
      () => undefined,
    );
  };
  const mail = () =>
    void address().then(
      (url) => {
        const lines = [
          title,
          ...(preview.data && target.kind !== "budget" ? [periodWords(preview.data)] : []),
          ...(choices.expires === NEVER ? [] : [untilLabel(choices.expires, null)]),
          ...(choices.audience === "members" ? [t("kaeso.share.mailMembers", "Sign in to Kaeso with your account to see it.")] : []),
          "",
          url,
          "",
        ];
        // RFC 6068 has a body's lines end like an email's.
        window.location.assign(`mailto:?subject=${encodeURIComponent(title)}&body=${encodeURIComponent(lines.join("\r\n"))}`);
      },
      () => undefined,
    );
  // A browser opens its share menu only shortly after a press, which making the link can outlast: then the address is shown, and
  // the next press has it at once. A menu somebody closed again is no failure.
  const send = () =>
    void address().then(
      (url) =>
        navigator.share({ title, url }).then(
          () => setByHand(false),
          (e: unknown) => setByHand(!(e instanceof DOMException && e.name === "AbortError")),
        ),
      () => undefined,
    );
  // The address in hand is that of a link the list below can change too: it follows its new address, and is let go when the link
  // ends or shows something else.
  const moved = (link: SharedLinkView, url: string | null) => setMade((m) => (m?.id !== link.id ? m : url ? { ...m, url } : null));
  const actions = useLinkActions(org, setChanging, moved);
  const change = useChange(org, changing, policy, picture, (saved) => {
    if (saved) moved(saved, null);
    setChanging(null);
  });
  return (
    <>
      <StepDialog
        open
        size="lg"
        title={t("kaeso.share.title", "Share a read-only page")}
        onOpenChange={(o) => !o && onClose()}
        counted={false}
        step={changing ? "change" : "share"}
        onStepChange={() => setChanging(null)}
        submitting={create.isPending || change.saving}
        unsaved={change.unsaved}
        onSubmit={() => (changing ? change.save() : ready && copy())}
        {...(changing ? { submitLabel: common.save() } : {})}
        steps={[
          {
            id: "share",
            content: (
              <div className="flex flex-col gap-24">
                <div className="grid gap-20 sm:grid-cols-2 lg:grid-cols-5">
                  <div className="min-w-0 lg:col-span-3">
                    <ShareMiniature v={preview.data && shownBy(preview.data, choices, title)} picture={picture} failed={preview.isError} />
                  </div>
                  <div className="min-w-0 lg:col-span-2">
                    <ShareChoices
                      kind={target.kind}
                      project={!!target.project}
                      choices={choices}
                      onChange={setChoices}
                      title={title}
                      days={days}
                      costs={target.costs}
                      {...policy}
                    />
                  </div>
                </div>
                {byHand && made?.of === now && (
                  <div ref={intoView} className="flex">
                    <CopyButton display="field" value={made.url} label={t("kaeso.share.copy", "Copy link")} className="flex-1" />
                  </div>
                )}
                {here.length > 0 && (
                  <Section
                    spacing="none"
                    title={t("kaeso.share.already", "Links to this page")}
                    actions={
                      here.length > FEW && (
                        <Button size="sm" variant="quiet" aria-expanded={every} onClick={() => setEvery(!every)}>
                          {every ? t("kaeso.share.fewer", "Show fewer") : t("kaeso.share.all", "Show all {count}", { count: here.length })}
                        </Button>
                      )
                    }
                  >
                    <List
                      aria-label={t("kaeso.share.already", "Links to this page")}
                      density="comfortable"
                      wrapSubtitle
                      items={(every ? here : here.slice(0, FEW)).map((l) => ({
                        id: l.id,
                        textValue: l.title,
                        title: audienceLabel(l),
                        subtitle: [
                          l.title === title ? "" : l.title,
                          endLabel(l),
                          openedLabel(l),
                          l.created_by === session.user.id ? "" : t("kaeso.share.others", "Made by someone else"),
                        ]
                          .filter(Boolean)
                          .join(" · "),
                        ...(phone ? { actions: actions.of(l, true) } : { meta: actions.of(l) }),
                      }))}
                    />
                  </Section>
                )}
              </div>
            ),
            footerStart:
              // A demo makes no links: it says so where the ways to send one would stand.
              session.demo ? (
                <Text variant="small" tone="secondary" id={readOnly} className="min-w-0 text-balance">
                  {t("kaeso.share.demo", "This demo is read-only; install Kaeso to share a page")}
                </Text>
              ) : (
                <>
                  <Button variant="quiet" leadingIcon={icons.mail} disabled={!ready} onClick={mail}>
                    {t("kaeso.share.mail", "Email")}
                  </Button>
                  {typeof navigator.share === "function" && (
                    <Button variant="quiet" icon={icons.upload} aria-label={t("kaeso.share.send", "Send with another app")} disabled={!ready} onClick={send} />
                  )}
                </>
              ),
            actions: (
              // Behind the empty place the dialog keeps for its own two answers, which would push it from the edge.
              <Button
                className="order-last"
                variant="primary"
                leadingIcon={copied ? icons.check : icons.alias}
                loading={create.isPending}
                disabled={session.demo || !title.trim()}
                aria-describedby={session.demo ? readOnly : undefined}
                {...(session.demo || title.trim() ? {} : { disabledReason: t("kaeso.share.nameIt", "Give the link a title") })}
                reserveLabels={[t("kaeso.share.copy", "Copy link"), t("kaeso.share.linkCopied", "Link copied")]}
                onClick={copy}
              >
                {copied ? t("kaeso.share.linkCopied", "Link copied") : t("kaeso.share.copy", "Copy link")}
              </Button>
            ),
          },
          ...(changing ? [{ id: "change", ...change.layer }] : []),
        ]}
      />
      {actions.dialogs}
      <span role="status" className="sr-only">
        {copied ? t("kaeso.share.linkCopied", "Link copied") : ""}
      </span>
    </>
  );
}

const scopeOf = (v: SharedView | undefined, l: SharedLinkView) => (l.kind === "member" ? v?.member : l.project ? v?.project : v?.organization) ?? "";

/** The layer that changes a link that is made; its address stays. */
function useChange(org: string, link: SharedLinkView | null, policy: Policy, picture: string | undefined, onDone: (saved?: SharedLinkView) => void) {
  const id = link?.id ?? "";
  const [edited, setEdited] = useState<{ id: string; choices: Choices } | null>(null);
  const choices = link && edited?.id === link.id ? edited.choices : link ? choicesOf(link) : null;
  const preview = useQuery({ ...sharePreviewQuery(org, { link: id }), enabled: !!link });
  const kind = (link?.kind ?? "analytics") as ShareKind;
  const project = !!link?.project;
  const scope = link ? scopeOf(preview.data, link) : "";
  const before = link && choicesOf(link);
  // A title nobody typed follows the names the link shows, as it did when the link was made.
  const auto = !!before && !!scope && before.title === titleOf({ ...before, title: null }, kind, project, scope);
  const title = link && choices ? titleOf(auto && choices.title === link.title ? { ...choices, title: null } : choices, kind, project, scope) : "";
  const changed = !!choices && JSON.stringify([choices, title]) !== JSON.stringify([before, link?.title]);
  const save = useApiMutation({
    mutationFn: async (body: SharedLinkUpdate) =>
      data(await api.PATCH("/platform/v1/orgs/{org}/shared-links/{link}", { params: { path: { org, link: id } }, body })),
    invalidates: [sharedLinksKey(org)],
    onSuccess: (saved) => {
      setEdited(null);
      toast.success(t("kaeso.share.changed", "Link changed; its address is the same"));
      onDone(saved);
    },
  });
  // A link from before shows more with any change, so whoever makes one reads it first. One that keeps its fixed numbers doesn't:
  // they never held it, which only its page can tell.
  const holds = link?.live || choices?.live || !preview.data || preview.data.splits.length > 0;
  const more = link && choices && holds ? gains(link, choices.left) : undefined;
  const news = more && t("kaeso.share.changeShows", "Once you save a change, the page also shows {what}.", { what: more });
  const days = link?.days ?? (preview.data ? daysBetween(preview.data.from, preview.data.to).length : 30);
  const submit = () => {
    if (!link || !choices || !changed) return onDone();
    // Only what was changed here goes along, so what somebody else changed meanwhile stays; so does the figure it charts.
    const had: Record<string, unknown> = flags(choicesOf(link));
    save.mutate({
      ...(title.trim() === link.title ? {} : { title: title.trim() }),
      ...Object.fromEntries(Object.entries(flags(choices)).filter(([field, value]) => JSON.stringify(had[field]) !== JSON.stringify(value))),
      ...(choices.live === link.live
        ? {}
        : choices.live
          ? { live: true, days }
          : { live: false, ...(preview.data && { from: preview.data.from, to: preview.data.to }) }),
      ...(choices.expires === "kept" ? {} : { expires_in_days: choices.expires === NEVER ? null : choices.expires }),
    });
  };
  const unsaved = useEdited(changed);
  return {
    save: submit,
    saving: save.isPending,
    unsaved: changed ? unsaved : null,
    layer: {
      title: t("kaeso.share.changeTitle", "Change the link"),
      content: link && choices && (
        <div className="grid gap-20 sm:grid-cols-2 lg:grid-cols-5">
          <div className="min-w-0 lg:col-span-3">
            <ShareMiniature
              v={preview.data && shownBy(preview.data, choices, title, choices.costs === link.show_costs ? link.metric : undefined)}
              picture={picture}
              failed={preview.isError}
              note={news}
            />
          </div>
          <div className="min-w-0 lg:col-span-2">
            <ShareChoices
              kind={kind}
              project={project}
              choices={choices}
              onChange={(next) => setEdited({ id: link.id, choices: next })}
              title={title}
              days={days}
              costs={!!preview.data?.costs}
              kept={link.expires_at ?? null}
              {...policy}
            />
          </div>
        </div>
      ),
      blockedReason: title.trim() ? undefined : t("kaeso.share.nameIt", "Give the link a title"),
    },
  };
}

/** The same window for a link of the list, where there is no page to share. */
export function ChangeLinkDialog({ org, link, onClose, ...policy }: Policy & { org: string; link: SharedLinkView; onClose: () => void }) {
  const picture = useMembership(org)?.org_avatar_url ?? undefined;
  const change = useChange(org, link, policy, picture, () => onClose());
  return (
    <Dialog
      open
      size="lg"
      onOpenChange={(o) => !o && onClose()}
      busy={change.saving}
      unsaved={change.unsaved}
      onSubmit={change.save}
      submitLabel={common.save()}
      blockedReason={change.layer.blockedReason}
      title={change.layer.title}
    >
      {change.layer.content}
    </Dialog>
  );
}
