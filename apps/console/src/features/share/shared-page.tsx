import { useQuery } from "@tanstack/react-query";
import { Button, Skeleton, icons } from "@logicplanes/kaeso-ui";
import { isApiError } from "~/api/errors";
import type { SharedView } from "~/api/generated/types";
import { sharedViewQuery } from "~/api/queries/shared-links";
import { t } from "~/i18n";
import { saveCsv } from "~/kaeso/csv";
import { useTypeIn } from "~/kaeso/tiles/word-width";
import { PublicPage } from "~/shell/public-page";
import { usePageTitle } from "~/shell/title";
import { useLate } from "~/shell/use-loading";
import { usePhone } from "~/shell/use-phone";
import { SharedBody } from "./shared-body";
import { csvName, csvOf } from "./shared-view";

// What the gateway says of a link that worked once (crates/kaeso-server/src/platform/share/mod.rs).
export const EXPIRED = "This shared link has expired; ask whoever sent it for a new one.";
export const REVOKED = "This shared link was turned off; ask whoever sent it for a new one.";

// How long the page waits for its typeface, in milliseconds: with it the lines break, and with them the board moves.
const TOO_LONG = 3000;

export function SharedPage({ token }: { token: string }) {
  const view = useQuery(sharedViewQuery(token));
  usePageTitle(view.data?.title ?? t("kaeso.share.pageTitle", "Shared usage"));
  const typeless = !useTypeIn();
  const waits = !useLate(typeless, TOO_LONG) && typeless;
  if (view.isPending || (waits && !view.isError)) return <Loading />;
  if (view.isError) return <Closed token={token} error={view.error} />;
  return <Opened token={token} v={view.data} />;
}

function Opened({ token, v }: { token: string; v: SharedView }) {
  const phone = usePhone();
  const actions = [
    { icon: icons.download, word: "CSV", label: t("kaeso.share.csv", "Download as CSV"), run: () => saveCsv(csvName(v), csvOf(v)) },
    // Browsers inside other apps often can't print, and then have no such function.
    ...(typeof window.print === "function"
      ? [{ icon: icons.pdf, word: t("kaeso.share.printWord", "Print"), label: t("kaeso.share.print", "Print or save as PDF"), run: () => window.print() }]
      : []),
  ];
  return (
    <main>
      <SharedBody
        v={v}
        picture={`/platform/v1/share/${encodeURIComponent(token)}/picture`}
        actions={actions.map(({ icon, word, label, run }) =>
          phone ? (
            <Button key={label} size="sm" variant="quiet" icon={icon} aria-label={label} onClick={run} />
          ) : (
            <Button key={label} size="sm" variant="quiet" leadingIcon={icon} onClick={run}>
              {word}
            </Button>
          ),
        )}
      />
    </main>
  );
}

function Loading() {
  return (
    <main>
      <div className="shared-page" data-stage="screen">
        <div className="shared-top">
          <Skeleton shape="circle" />
          <Skeleton shape="line" className="w-240" />
        </div>
        <div className="shared-head">
          <Skeleton announce shape="line" className="w-320" />
        </div>
        <Skeleton className="shared-stage" />
        <div className="shared-foot" />
      </div>
    </main>
  );
}

function Closed({ token, error }: { token: string; error: Error }) {
  const { status, said } = isApiError(error) ? error : { status: 0, said: null };
  const signIn = (label: string) => (
    <Button size="xl" variant="primary" fullWidth href={`/sign-in?next=${encodeURIComponent(`/share/${token}`)}`}>
      {label}
    </Button>
  );
  if (status === 401)
    return (
      <PublicPage
        title={t("kaeso.share.membersOnly", "This page is for members")}
        description={t("kaeso.share.membersOnlyHint", "Sign in with your account in the organization that shared it.")}
      >
        {signIn(t("kaeso.share.signIn", "Sign in"))}
      </PublicPage>
    );
  if (status === 403)
    return (
      <PublicPage title={t("kaeso.share.signInRules", "Your sign-in doesn't open this organization")} description={error.message}>
        {signIn(t("kaeso.share.signInAgain", "Sign in again"))}
      </PublicPage>
    );
  if (said === EXPIRED)
    return (
      <PublicPage
        title={t("kaeso.share.expired", "This link has expired")}
        description={t("kaeso.share.expiredHint", "It worked for a set time, which is over. Ask whoever sent it to you for a new one.")}
      />
    );
  if (said === REVOKED)
    return (
      <PublicPage
        title={t("kaeso.share.revoked", "This link was turned off")}
        description={t("kaeso.share.revokedHint", "Whoever shared it, or an admin, has ended it. Ask them if you still need the numbers.")}
      />
    );
  if (status === 404)
    return (
      <PublicPage
        title={t("kaeso.share.gone", "This link doesn't work")}
        description={t("kaeso.share.goneHint", "Check that the address is whole, or ask whoever sent it to you for a new one.")}
      />
    );
  return (
    <PublicPage title={t("kaeso.share.failed", "The numbers couldn't load")} description={error.message}>
      <Button size="xl" variant="primary" fullWidth onClick={() => window.location.reload()}>
        {t("kaeso.share.again", "Try again")}
      </Button>
    </PublicPage>
  );
}
