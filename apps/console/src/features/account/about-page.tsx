import { useId, useState, type ReactNode } from "react";
import { useQuery, type UseQueryResult } from "@tanstack/react-query";
import {
  AboutHeader,
  AppFrame,
  Badge,
  Button,
  Empty,
  PageHeader,
  KeyValue,
  Link,
  Skeleton,
  Text,
  VisuallyHidden,
  icons,
  useCopy,
  type KeyValueItem,
} from "@logicplanes/kaeso-ui";
import { formatDate } from "@logicplanes/kaeso-ui/format";
import license from "../../../../../LICENSE?raw";
import { version as consoleVersion } from "../../../package.json";
import { isApiError } from "~/api/errors";
import type { UpdatesView, WhatsNewView } from "~/api/generated/types";
import { updatesQuery } from "~/api/queries/instance";
import { whatsNewQuery } from "~/api/queries/whats-new";
import { useSession } from "~/auth/session";
import { browserInfo } from "~/format/browser";
import { locale, t } from "~/i18n";
import { usePageTitle } from "~/shell/title";
import { useBar } from "~/shell/use-phone";
import { showWhatsNew } from "~/shell/whats-new-request";
import { installsByItself, manual, updaterInstalls, waitsForAdmin } from "~/features/instance/update-status";

const REPOSITORY = "https://github.com/logicplanes/kaeso";
// The copyright line is the license's own, so the two never disagree.
const COPYRIGHT = license.replace(/^[\s\S]*?Copyright \(c\) ([^\n]+)[\s\S]*$/, "© $1");

// kaeso.app and docs.kaeso.app in the console's language. Not ~/format/docs or LoadFailed: modules the overviews share
// split into files of their own once this lazy page imports them too, which every page's first load then names.
function site(host: string, path: string): string {
  const current = locale();
  return `https://${host}${current === "en" ? "" : `/${current}`}${path}`;
}

function Failed({ title, query, size }: { title: string; query: UseQueryResult<unknown>; size?: "sm" }) {
  return (
    <Empty
      size={size ?? "lg"}
      tone="error"
      icon={icons.warning}
      title={title}
      description={isApiError(query.error) ? query.error.message : t("common.unreachable", "Can't reach the gateway; try again.")}
      actions={
        <Button size="sm" leadingIcon={icons.retry} loading={query.isFetching} onClick={() => void query.refetch()}>
          {t("common.tryAgain", "Try again")}
        </Button>
      }
    />
  );
}

// The console's license and notices as of the release it was built from.
const sourceFile = (file: string) => `${REPOSITORY}/blob/v${consoleVersion}/${file}`;

export function AboutPage() {
  const title = t("shell.settings.about", "About");
  const bar = useBar();
  usePageTitle(title);
  const session = useSession();
  // The shell keeps this answer for good; a bug report needs the version running now, after an update without a reload too.
  const news = useQuery({ ...whatsNewQuery, refetchOnMount: "always" });
  const admin = session.can_administer_instance;
  const updates = useQuery({ ...updatesQuery, enabled: admin });
  // The page waits here, not in a route loader, which every page's route tree would carry. Only the first answers
  // count: a refetch never takes the page back to its waiting frame.
  const [answered, setAnswered] = useState(false);
  if (!answered && !news.isPending && (!admin || !updates.isPending)) setAnswered(true);
  return (
    // AppFrame.Settings' header would stand above the wordmark; beside the sidebar the page keeps its h1 for assistive technology only.
    <>
      {bar && <PageHeader start={<AppFrame.MenuButton />} title={title} />}
      <AppFrame.Body padding="page" className="relative">
        {!bar && <AppFrame.MenuButton className="absolute top-10 left-gutter z-10" />}
        {!bar && <h1 className="sr-only">{title}</h1>}
        <div className="mx-auto mb-48 flex w-full max-w-560 flex-col">
          <Identity news={answered ? news.data : undefined} />
          {!answered ? (
            <Skeleton shape="line" announce className="mx-auto mt-56 w-120" />
          ) : (
            <>
              {!news.data && <Failed query={news} title={t("account.about.failed", "The running version couldn't load")} />}
              <Details news={news.data} installedWith={admin ? (updates.data?.installed_with ?? null) : undefined} />
              {admin && <Updates query={updates} />}
              <Colophon />
            </>
          )}
        </div>
      </AppFrame.Body>
    </>
  );
}

function Identity({ news }: { news: WhatsNewView | undefined }) {
  const running = news?.running;
  return (
    <AboutHeader
      className="mt-48 sm:mt-72 lg:mt-120"
      tagline={t("account.about.tagline", "The open-source AI gateway you run yourself")}
      {...(running
        ? {
            versionLabel: t("account.about.kaesoVersion", "Version"),
            version: running.version,
            badge: running.prerelease && <Badge>{t("instance.updates.prerelease", "Pre-release")}</Badge>,
            meta: running.published_at && t("shell.whatsNew.published", "Published {date}", { date: formatDate(running.published_at) }),
            actions: <Button onClick={showWhatsNew}>{t("shell.whatsNew.title", "What's new in Kaeso")}</Button>,
          }
        : {})}
    />
  );
}

interface Detail {
  label: string;
  value: string;
}

function installedWithText(how: UpdatesView["installed_with"]): string {
  return how === "helm" ? t("account.about.helm", "Helm on Kubernetes") : "Docker Compose";
}

function browserText(): string | null {
  const { browser, system } = browserInfo(navigator.userAgent, navigator.maxTouchPoints);
  if (browser && system) return t("account.about.browserOn", "{browser} on {system}", { browser, system });
  return browser ?? system;
}

function details(news: WhatsNewView | undefined, installedWith: UpdatesView["installed_with"] | null | undefined): Detail[] {
  const list: Detail[] = [];
  if (news) list.push({ label: t("account.about.kaesoVersion", "Version"), value: news.running.version });
  list.push({ label: t("account.about.console", "Console"), value: consoleVersion });
  if (installedWith) list.push({ label: t("account.about.installedWith", "Installed with"), value: installedWithText(installedWith) });
  const browser = browserText();
  if (browser) list.push({ label: t("account.about.browser", "Browser"), value: browser });
  return list;
}

function SectionHead({ id, title, action }: { id: string; title: string; action?: ReactNode }) {
  return (
    <div className="flex items-center justify-between gap-16">
      <Text as="h2" id={id} variant="caption" tone="tertiary">
        {title}
      </Text>
      {action}
    </div>
  );
}

function Details({ news, installedWith }: { news: WhatsNewView | undefined; installedWith: UpdatesView["installed_with"] | null | undefined }) {
  const heading = useId();
  const { copied, copy } = useCopy(2000);
  const list = details(news, installedWith);
  const copyLabel = t("account.about.copy", "Copy details");
  const copiedLabel = t("account.about.copied", "Copied");
  const items: KeyValueItem[] = list.map((d) => ({ ...d, wrap: true }));
  return (
    <section aria-labelledby={heading} className="mt-80">
      <SectionHead
        id={heading}
        title={t("account.about.details", "Details for a bug report")}
        action={
          <Button
            size="sm"
            variant="quiet"
            className="-me-12"
            leadingIcon={copied ? icons.check : icons.copy}
            reserveLabels={[copyLabel, copiedLabel]}
            onClick={() => void copy(list.map((d) => t("account.about.detailLine", "{label}: {value}", { label: d.label, value: d.value })).join("\n"))}
          >
            {copied ? copiedLabel : copyLabel}
          </Button>
        }
      />
      <KeyValue className="mt-8" items={items} />
      <Text as="p" variant="small" tone="secondary" className="mt-16">
        <Link href={`${REPOSITORY}/issues/new/choose`} variant="quiet" external>
          {t("account.about.report", "Report a problem")}
        </Link>
      </Text>
      <VisuallyHidden role="status">{copied ? t("account.about.copiedAll", "Details copied") : ""}</VisuallyHidden>
    </section>
  );
}

function updateTitle(u: UpdatesView): string {
  if (u.job?.state === "running") return t("instance.updates.runningTitle", "Updating to Kaeso {version}", { version: u.job.to });
  if (u.latest && waitsForAdmin(u)) return t("account.about.updateAvailable", "Kaeso {version} is available", { version: u.latest.version });
  if (u.latest) return t("account.about.installsNext", "Kaeso {version} installs in the next update window", { version: u.latest.version });
  if (u.state === "up_to_date") return t("account.about.upToDate", "Kaeso is up to date");
  return t("account.about.notChecked", "Kaeso hasn't looked for releases yet");
}

function updateItems(u: UpdatesView): KeyValueItem[] {
  const next = u.settings.next_auto_update_at;
  return [
    {
      label: t("account.about.status", "Status"),
      wrap: true,
      value: (
        <>
          {updateTitle(u)}
          {waitsForAdmin(u) && (
            <>
              {" "}
              <Badge tone="info" className="ms-4">
                {t("shell.settings.updateNew", "New")}
              </Badge>
            </>
          )}
        </>
      ),
    },
    ...(updaterInstalls(u)
      ? [
          {
            label: t("instance.updates.mode", "How updates install"),
            value: manual(u) ? t("instance.updates.manual", "Manually") : t("instance.updates.automatic", "Automatically"),
          },
        ]
      : []),
    ...(u.updated_at ? [{ label: t("account.about.updatedAt", "Last updated"), value: formatDate(u.updated_at, { time: true }) }] : []),
    ...(next && installsByItself(u) ? [{ label: t("account.about.nextWindow", "Next update window"), value: formatDate(next, { time: true }) }] : []),
  ];
}

function Updates({ query }: { query: UseQueryResult<UpdatesView> }) {
  const heading = useId();
  const u = query.data;
  return (
    <section aria-labelledby={heading} className="mt-56">
      <SectionHead
        id={heading}
        title={t("shell.settings.updates", "Updates")}
        action={
          u &&
          manual(u) &&
          u.can_apply &&
          waitsForAdmin(u) && (
            <Button size="sm" variant="quiet" href="/settings/instance/updates" trailingIcon={icons.chevronRight} className="-me-12">
              {t("account.about.openUpdates", "Open Updates")}
            </Button>
          )
        }
      />
      {!u ? (
        <Failed size="sm" query={query} title={t("instance.updates.failed", "The update status couldn't load")} />
      ) : (
        <KeyValue className="mt-8" items={updateItems(u)} />
      )}
    </section>
  );
}

function Colophon() {
  const links = [
    { href: site("kaeso.app", ""), title: t("account.about.website", "Website") },
    { href: site("docs.kaeso.app", "/"), title: t("account.about.docs", "Documentation") },
    { href: site("kaeso.app", "/changelog"), title: t("account.about.changelog", "Changelog") },
    { href: REPOSITORY, title: t("account.about.source", "Source code") },
  ];
  return (
    <footer className="mt-96 flex flex-col items-center gap-32 text-center">
      <Text
        as="nav"
        variant="small"
        aria-label={t("account.about.more", "More about Kaeso")}
        className="grid grid-cols-2 justify-items-center gap-x-24 gap-y-12 sm:flex sm:flex-wrap sm:justify-center"
      >
        {links.map((l) => (
          <Link key={l.href} href={l.href} variant="quiet" external>
            {l.title}
          </Link>
        ))}
      </Text>
      <div className="flex flex-col items-center gap-4">
        <Text as="p" variant="small" tone="tertiary" className="text-balance">
          {t("account.about.licensed", "Kaeso is open-source software under the MIT License.")}
        </Text>
        <Text as="p" variant="small" tone="tertiary" className="text-balance">
          {t("account.about.typeset", "Set in Inter and Geist Mono, with icons drawn for Kaeso.")}
        </Text>
        <Text as="p" variant="small" tone="tertiary">
          {COPYRIGHT}
        </Text>
      </div>
      <Text as="nav" variant="small" aria-label={t("account.about.legal", "License and notices")} className="flex flex-wrap justify-center gap-x-24 gap-y-8">
        <Link href={sourceFile("LICENSE")} variant="quiet" external>
          {t("account.about.license", "MIT License")}
        </Link>
        <Link href={sourceFile("NOTICE.md")} variant="quiet" external>
          {t("account.about.notices", "Notices")}
        </Link>
        <Link href={`${REPOSITORY}/security/policy`} variant="quiet" external>
          {t("account.about.security", "Security policy")}
        </Link>
      </Text>
    </footer>
  );
}
