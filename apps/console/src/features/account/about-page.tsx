import { useState, type ReactNode } from "react";
import { useQuery } from "@tanstack/react-query";
import { AboutHeader, AppFrame, Button, Dialog, KeyValue, Link, PageHeader, Skeleton, Text, TextAction, icons, useCopy } from "@logicplanes/kaeso-ui";
import { version as consoleVersion } from "../../../package.json";
import { LogicplanesWordmark } from "./logicplanes-wordmark";
import type { UpdatesView } from "~/api/generated/types";
import { updatesQuery } from "~/api/queries/instance";
import { whatsNewQuery } from "~/api/queries/whats-new";
import { useSession } from "~/auth/session";
import { browserInfo } from "~/format/browser";
import { locale, t } from "~/i18n";
import { OnAsk } from "~/kaeso/on-ask";
import { lazyReady } from "~/shell/lazy-ready";
import { usePageTitle } from "~/shell/title";
import { useBar } from "~/shell/use-phone";

const ReleaseNotes = lazyReady(() => import("~/kaeso/release/release-notes").then((m) => m.ReleaseNotes));

const REPOSITORY = "https://github.com/logicplanes/kaeso";
// Kaeso's licence as of the release the console was built from, with the notices of everyone else's work below it.
const LICENSE = `${REPOSITORY}/blob/v${consoleVersion}/NOTICE.md#kaesos-licence-and-what-it-covers`;

// Not ~/format/docs: a module the overviews share splits into a file of its own once this lazy page imports it too, which
// every page's first load then names.
const docs = () => `https://docs.kaeso.app${locale() === "en" ? "" : `/${locale()}`}/`;

// The last page of a book: the name, a sentence, a line of words that lead on, and who made it at the foot. By design it
// has neither the first line nor the left edge of the other settings pages, and fills the window without scrolling.
export function AboutPage() {
  const title = t("shell.settings.about", "About");
  const bar = useBar();
  usePageTitle(title);
  const admin = useSession().can_administer_instance;
  // The shell keeps this answer for good; a report needs the version running now, after an update without a reload too.
  const news = useQuery({ ...whatsNewQuery, refetchOnMount: "always" });
  const updates = useQuery({ ...updatesQuery, enabled: admin });
  const [reading, setReading] = useState(false);
  const [reporting, setReporting] = useState(false);
  const running = news.data?.running;
  // Without the gateway's answer, the version this page was built with.
  const version = t("account.about.version", "Version {version}", { version: running?.version ?? consoleVersion });
  return (
    <>
      {bar && <PageHeader start={<AppFrame.MenuButton />} title={title} />}
      <AppFrame.Body>
        {!bar && <AppFrame.MenuButton floating />}
        {!bar && <h1 className="sr-only">{title}</h1>}
        <div className="mx-auto flex min-h-full w-full max-w-settings flex-col">
          {/* The middle stands a little above the window's own, where the eye looks for it, until the window is too low for that. */}
          <div className="mt-48 flex-1 basis-0" />
          <Text as="div" tone="secondary" className="mx-gutter flex flex-col items-center gap-20 text-center">
            <AboutHeader tagline={t("account.about.tagline", "The open-source AI gateway you run yourself")} />
            <Words>
              <Words>
                {news.isPending ? (
                  <Skeleton shape="word" announce className="w-80" />
                ) : running?.notes.trim() ? (
                  <TextAction quiet onClick={() => setReading(true)}>
                    {version}
                  </TextAction>
                ) : (
                  <span>{version}</span>
                )}
                <Out href={LICENSE}>{t("account.about.license", "MIT License")}</Out>
              </Words>
              <Words>
                <Out href={docs()}>{t("account.about.docs", "Documentation")}</Out>
                <Out href={REPOSITORY}>{t("account.about.source", "Source code")}</Out>
                <TextAction quiet aria-haspopup="dialog" onClick={() => setReporting(true)}>
                  {t("account.about.report", "Report a problem")}
                </TextAction>
              </Words>
            </Words>
            {running && running.version !== consoleVersion && (
              <p>
                {t("account.about.differs", "This page is still {old}. Reload it to get the console of {version}.", {
                  old: consoleVersion,
                  version: running.version,
                })}
              </p>
            )}
          </Text>
          <Text as="footer" variant="small" tone="tertiary" className="mt-64 mb-48 flex flex-1 basis-0 flex-col items-center justify-end gap-14">
            <LogicplanesWordmark />
            <span translate="no">{AUTHOR}</span>
          </Text>
        </div>
      </AppFrame.Body>
      {running && (
        <OnAsk open={reading} onFail={() => setReading(false)}>
          <ReleaseNotes releases={[running]} open={reading} onClose={() => setReading(false)} />
        </OnAsk>
      )}
      <Report open={reporting} onOpenChange={setReporting} running={running?.version} installedWith={updates.data?.installed_with ?? null} />
    </>
  );
}

const AUTHOR = "Devin Oldenburg";
const COMPOSE = "Docker Compose";

// Two of them in a third make one line where there is room, and a line each on a phone.
const Words = ({ children }: { children: ReactNode }) => <div className="flex flex-wrap justify-center gap-x-20 gap-y-14 sm:gap-x-28">{children}</div>;

const Out = ({ href, children }: { href: string; children: ReactNode }) => (
  <Link href={href} variant="quiet" mark={false}>
    {children}
  </Link>
);

interface ReportProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  running: string | undefined;
  installedWith: UpdatesView["installed_with"] | null;
}

function Report({ open, onOpenChange, running, installedWith }: ReportProps) {
  const { copied, copy } = useCopy(2000);
  const { browser, system } = browserInfo(navigator.userAgent, navigator.maxTouchPoints);
  const install =
    installedWith &&
    { compose: COMPOSE, helm: t("account.about.helm", "Helm on Kubernetes"), local: t("account.about.local", "The Kaeso app or kaeso up") }[installedWith];
  const client = browser && system ? t("account.about.browserOn", "{browser} on {system}", { browser, system }) : (browser ?? system);
  const items = [
    running && { label: t("account.about.kaesoVersion", "Version"), value: running },
    { label: t("account.about.console", "Console"), value: consoleVersion },
    install && { label: t("account.about.installedWith", "Installed with"), value: install },
    client && { label: t("account.about.browser", "Browser"), value: client },
  ].filter((item) => !!item);
  // The form's own fields, .github/ISSUE_TEMPLATE/bug_report.yml, in the language reports are read in.
  const form = new URLSearchParams({
    template: "bug_report.yml",
    version: !running || running === consoleVersion ? consoleVersion : `${running}, console ${consoleVersion}`,
    environment: [
      installedWith && { compose: COMPOSE, helm: "Helm on Kubernetes", local: "The Kaeso app or kaeso up" }[installedWith],
      [browser, system].filter(Boolean).join(" on "),
    ]
      .filter(Boolean)
      .join(", "),
  });
  const copyLabel = t("account.about.copy", "Copy details");
  const copiedLabel = t("account.about.copied", "Copied");
  return (
    <Dialog
      open={open}
      onOpenChange={onOpenChange}
      size="sm"
      title={t("account.about.report", "Report a problem")}
      description={t("account.about.reportHint", "GitHub opens with these details filled in; without an account, copy them for whoever runs Kaeso.")}
      footer={
        <>
          <Button
            leadingIcon={copied ? icons.check : icons.copy}
            reserveLabels={[copyLabel, copiedLabel]}
            onClick={() => void copy(items.map(({ label, value }) => t("account.about.detailLine", "{label}: {value}", { label, value })).join("\n"))}
          >
            {copied ? copiedLabel : copyLabel}
          </Button>
          <Button variant="primary" href={`${REPOSITORY}/issues/new?${form}`} target="_blank" rel="noopener noreferrer" trailingIcon={icons.externalLink}>
            {t("account.about.openGitHub", "Open GitHub")}
          </Button>
        </>
      }
    >
      <KeyValue items={items} />
      <span role="status" className="sr-only">
        {copied ? t("account.about.copiedAll", "Details copied") : ""}
      </span>
    </Dialog>
  );
}
