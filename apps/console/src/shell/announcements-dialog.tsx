import { useCallback, useEffect, useRef, useState } from "react";
import { Button, Dialog, DialogScope, Text, icons } from "@logicplanes/kaeso-ui";
import { Markdown } from "@logicplanes/kaeso-ui/markdown";
import { api } from "~/api/client";
import type { AnnouncementView } from "~/api/generated/types";
import { httpsHref } from "~/format/links";
import { t } from "~/i18n";
import { picturesNow } from "./announcement-pictures";

export default function Announcements({ announcements }: { announcements: AnnouncementView[] }) {
  const [open, setOpen] = useState(true);
  return (
    <DialogScope open={open}>
      <AnnouncementsDialog announcements={announcements} open={open} onClose={() => setOpen(false)} />
    </DialogScope>
  );
}

function AnnouncementsDialog({ announcements, open, onClose }: { announcements: AnnouncementView[]; open: boolean; onClose: () => void }) {
  const [index, setIndex] = useState(0);
  const shown = announcements[index] as AnnouncementView;
  const last = index >= announcements.length - 1;
  const link = shown.button && httpsHref(shown.button.url);
  const [address, setAddress] = useState(picturesNow);
  const inText = useCallback((href: string) => (href.startsWith("picture:") ? address(href.slice("picture:".length)) : undefined), [address]);
  const picture = shown.picture && address(shown.picture);
  // Whoever answers has seen it; whoever closes the tab instead, or whose answer doesn't arrive, gets it again.
  const seen = () => void api.POST("/platform/v1/me/announcements/{id}/seen", { params: { path: { id: shown.id } }, keepalive: true }).catch(() => undefined);
  // Each one is read from its beginning.
  const dialog = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (index === 0) return;
    const text = dialog.current?.querySelector<HTMLElement>("[data-dialog-body]");
    text?.scrollTo(0, 0);
    text?.focus({ preventScroll: true });
  }, [index]);
  const go = () => {
    if (last) return onClose();
    setAddress(picturesNow);
    setIndex(index + 1);
  };
  const answer = () => {
    seen();
    go();
  };
  return (
    <Dialog
      ref={dialog}
      open={open}
      onOpenChange={() => {
        seen();
        onClose();
      }}
      size={picture ? "md" : "sm"}
      title={shown.title}
      {...(picture ? { picture: { src: picture, alt: shown.picture_description ?? "" } } : {})}
      hideClose
      reading
      footerStart={
        announcements.length > 1 && (
          <Text tone="secondary" tabular>
            {t("shell.announcements.count", "{current} of {count}", { current: index + 1, count: announcements.length })}
          </Text>
        )
      }
      footer={
        <>
          {last && (
            <Button
              variant={link ? "secondary" : "primary"}
              // The second click of two on Next answers nothing.
              onClick={(e) => e.detail < 2 && answer()}
            >
              {t("shell.announcements.close", "Close")}
            </Button>
          )}
          {shown.button && link && (
            <Button
              key={shown.id}
              variant={last ? "primary" : "secondary"}
              href={link}
              target="_blank"
              rel="noopener noreferrer"
              trailingIcon={icons.externalLink}
              // The browser follows the link after this: by then it mustn't be the next one's.
              onClick={() => {
                seen();
                setTimeout(go);
              }}
            >
              {shown.button.label}
            </Button>
          )}
          {!last && (
            <Button variant="primary" onClick={answer}>
              {t("shell.announcements.next", "Next")}
            </Button>
          )}
        </>
      }
    >
      <Markdown key={shown.id} text={shown.text} tone="secondary" headingLevel={3} pictures={inText} />
    </Dialog>
  );
}
