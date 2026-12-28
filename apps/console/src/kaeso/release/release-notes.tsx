import { useQuery } from "@tanstack/react-query";
import { Button, DialogScope, Sheet, Text, icons } from "@logicplanes/kaeso-ui";
import { formatDate } from "@logicplanes/kaeso-ui/format";
import { Markdown } from "@logicplanes/kaeso-ui/markdown";
import { whatsNewQuery } from "~/api/queries/whats-new";
import { httpsHref } from "~/format/links";
import { t } from "~/i18n";
import { showWhatsNew } from "~/shell/whats-new-request";
import { ReleaseBadges } from "./release-badges";

export interface ReleaseToRead {
  version: string;
  notes: string;
  url: string;
  published_at?: string | null;
  prerelease: boolean;
  major?: boolean;
}

function OnGitHub({ url }: { url: string }) {
  const href = httpsHref(url);
  return (
    href && (
      <Button size="sm" variant="ghost" href={href} target="_blank" rel="noopener noreferrer" trailingIcon={icons.externalLink}>
        {t("instance.updates.onGitHub", "On GitHub")}
      </Button>
    )
  );
}

interface NotesProps {
  releases: ReleaseToRead[];
  open: boolean;
  onClose: () => void;
}

function Notes({ releases, open, onClose }: NotesProps) {
  const [first] = releases;
  const several = releases.length > 1;
  const running = useQuery(whatsNewQuery).data?.running.version;
  return (
    <Sheet
      open={open}
      onOpenChange={(next) => !next && onClose()}
      size="md"
      title={
        several || !first ? t("instance.updates.releaseNotes", "Release notes") : t("instance.updates.release", "Kaeso {version}", { version: first.version })
      }
      {...(!several && first
        ? {
            actions: (
              <>
                {first.version === running && (
                  <Button
                    size="sm"
                    variant="ghost"
                    onClick={() => {
                      onClose();
                      showWhatsNew();
                    }}
                  >
                    {t("instance.updates.whatsNew", "What's new")}
                  </Button>
                )}
                <OnGitHub url={first.url} />
              </>
            ),
          }
        : {})}
    >
      <div className="flex flex-col gap-40">
        {releases.map((r) => (
          <section key={r.version} aria-label={t("instance.updates.notesOf", "Release notes of {version}", { version: r.version })}>
            <div className="mb-12 flex flex-wrap items-center gap-8">
              {several && (
                <Text as="h3" variant="title-sm" weight="semibold">
                  {r.version}
                </Text>
              )}
              {r.published_at && <Text tone="secondary">{t("instance.updates.published", "Published {date}", { date: formatDate(r.published_at) })}</Text>}
              <ReleaseBadges release={r} />
              {several && (
                <span className="ms-auto">
                  <OnGitHub url={r.url} />
                </span>
              )}
            </div>
            {r.notes.trim() ? (
              <Markdown text={r.notes} headingLevel={several ? 4 : 3} />
            ) : (
              <Text tone="secondary">{t("instance.updates.noNotes", "This release has no notes.")}</Text>
            )}
          </section>
        ))}
      </div>
    </Sheet>
  );
}

/** The notes of one release, or of every release on the way, newest first, each under its version. */
export function ReleaseNotes(props: NotesProps) {
  return (
    <DialogScope open={props.open}>
      <Notes {...props} />
    </DialogScope>
  );
}
