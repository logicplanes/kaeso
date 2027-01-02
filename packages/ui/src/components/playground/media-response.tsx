import { forwardRef, useEffect, useId, useState, type ReactNode } from "react";
import { cn } from "@logicplanes/taso/utils";
import { icons } from "../../icons/vocabulary.js";
import { useUiText } from "@logicplanes/taso/i18n";
import { useFormatters } from "../../i18n/formatters.js";
import { Button } from "@logicplanes/taso/button";
import { Progress } from "@logicplanes/taso/meter";
import { MediaView } from "../thumbnail/media-view.js";
import { ReplyFailure, ReplyFoot, keepingFocus, useEndAnnouncement } from "./reply-parts.js";

export const KAESO_MEDIA_RESPONSE_VARIANTS = {
  kind: {
    image: { classes: "", description: "Images on square plates, two across, each with its name and Download (default)" },
    audio: { classes: "", description: "An audio player a row tall, with its name and Download" },
    video: { classes: "", description: "A 16:9 video player with its name and Download; while the job runs, its progress and Cancel" },
  },
} as const;
export const KAESO_MEDIA_RESPONSE_DEFAULT_VARIANTS = { kind: "image" } as const;

export type MediaKind = keyof typeof KAESO_MEDIA_RESPONSE_VARIANTS.kind;
export type MediaStatus = "pending" | "running" | "done" | "stopped" | "error";

/** One file a model made: where to play or show it from, the name it downloads under, and what people read. */
export interface MediaItem {
  src: string;
  /** The file name it downloads under, such as `image-1.png`. */
  name: string;
  /** What screen readers and Download say, in the reader's language, such as "Image 1"; the file name when absent. */
  label?: string | undefined;
  /** What it shows, for an image: read by screen readers. */
  alt?: string | undefined;
}

export interface MediaResponseProps {
  kind?: MediaKind | undefined;
  status?: MediaStatus | undefined;
  items?: readonly MediaItem[] | undefined;
  expected?: number | undefined;
  progress?: number | null | undefined;
  onCancel?: (() => void) | undefined;
  error?: string | undefined;
  onRetry?: (() => void) | undefined;
  actions?: ReactNode | undefined;
  footer?: ReactNode | undefined;
  "aria-label"?: string | undefined;
  className?: string | undefined;
}

const PLACE = "rounded-group bg-fill-1";
const WAITING = "animate-pulse-quiet reduced:animate-none";

function useElapsed(running: boolean) {
  const [seconds, setSeconds] = useState(0);
  useEffect(() => {
    if (!running) return;
    const started = Date.now();
    setSeconds(0);
    const id = setInterval(() => setSeconds(Math.floor((Date.now() - started) / 1000)), 1000);
    return () => clearInterval(id);
  }, [running]);
  return seconds;
}

/** Used inside Kaeso; no component to choose. */
export const MediaResponse = forwardRef<HTMLElement, MediaResponseProps>(function MediaResponse(
  { kind = "image", status = "done", items = [], expected = 1, progress, onCancel, error, onRetry, actions, footer, "aria-label": ariaLabelProp, className },
  ref,
) {
  const t = useUiText();
  const { formatNumber } = useFormatters();
  const ariaLabel = ariaLabelProp ?? t("responseView.response", "Response");
  const waiting = status === "pending" || status === "running";
  const said = useId();
  const elapsed = useElapsed(waiting && kind === "video");
  const announced = useEndAnnouncement(waiting, status === "done" ? t("responseView.endedDone", "{label} finished", { label: ariaLabel }) : "");
  const percent = typeof progress === "number" && Number.isFinite(progress) ? Math.max(0, Math.min(100, progress)) : null;
  const making =
    kind === "image"
      ? t("mediaResponse.makingImages", "Making the image")
      : kind === "audio"
        ? t("mediaResponse.makingAudio", "Making the audio")
        : status === "pending" || percent === null || percent === 0
          ? t("mediaResponse.queued", "Waiting for the provider to start the video")
          : t("mediaResponse.makingVideo", "Making the video, {percent}% done", { percent: formatNumber(Math.round(percent)) });
  const retryLabel = t("responseView.retry", "Retry");
  const count = waiting ? Math.max(1, kind === "image" ? expected : 1) : items.length;
  const again = status === "done" && onRetry;
  const more = status === "error" ? undefined : actions;
  return (
    <article
      ref={ref}
      aria-label={ariaLabel}
      aria-busy={waiting || undefined}
      {...(waiting ? { "aria-describedby": said } : {})}
      tabIndex={-1}
      className={cn("flex min-w-0 flex-col gap-8 outline-none", className)}
    >
      {(waiting || items.length > 0) && (
        <ul className={cn("grid gap-16", count > 1 ? "grid-cols-2" : "grid-cols-1", kind === "image" && count === 1 && "max-w-480")}>
          {Array.from({ length: count }, (_, i) => {
            const item = waiting ? undefined : items[i];
            if (item)
              return (
                <li key={`${i} ${item.src}`} className="min-w-0">
                  <MediaView size="lg" kind={kind} src={item.src} label={item.label ?? item.name} alt={item.alt} filename={item.name} />
                </li>
              );
            return (
              <li key={i} className="flex min-w-0 flex-col gap-8">
                {kind === "video" ? (
                  <div className={cn(PLACE, "flex aspect-16/9 flex-col items-center justify-center gap-12 px-24")}>
                    <Progress aria-label={making} value={percent === null ? undefined : percent / 100} className="max-w-240" />
                    {onCancel && (
                      <Button size="sm" variant="secondary" onClick={keepingFocus(onCancel)}>
                        {t("mediaResponse.cancel", "Cancel")}
                      </Button>
                    )}
                  </div>
                ) : (
                  <div aria-hidden className={cn(kind === "image" ? cn(PLACE, "aspect-square") : "h-40 rounded-pill bg-fill-1", WAITING)} />
                )}
                {/* On the line where the file's name will stand, so nothing moves as it comes. */}
                <p {...(i === 0 ? { id: said } : {})} className="flex min-h-24 items-center gap-8 px-12 text-small text-fg-secondary tabular">
                  {i === 0 && <span className="min-w-0 truncate">{making}</span>}
                  {kind === "video" && elapsed > 0 && <span>{t("format.seconds", "{s} s", { s: formatNumber(elapsed) })}</span>}
                </p>
              </li>
            );
          })}
        </ul>
      )}
      {status === "done" && items.length === 0 && (
        <span className="px-12 text-small text-fg-secondary">{t("mediaResponse.nothing", "The model returned nothing to show")}</span>
      )}
      {status === "stopped" && (
        <div className="flex min-h-32 flex-wrap items-center gap-x-12 gap-y-4 px-12">
          <span className="text-small text-fg-secondary">{t("mediaResponse.stopped", "Stopped before it finished")}</span>
          {onRetry && (
            <Button size="sm" variant="secondary" onClick={keepingFocus(onRetry)}>
              {retryLabel}
            </Button>
          )}
        </div>
      )}
      {status === "error" && <ReplyFailure title={t("responseView.noResponse", "No response")} error={error} actions={actions} onRetry={onRetry} />}
      <ReplyFoot
        actions={
          again || more ? (
            <>
              {again && <Button size="sm" variant="quiet" icon={icons.retry} aria-label={retryLabel} onClick={keepingFocus(onRetry)} />}
              {more}
            </>
          ) : undefined
        }
      >
        {footer}
      </ReplyFoot>
      <span role="status" className="sr-only">
        {announced}
      </span>
    </article>
  );
});
MediaResponse.displayName = "MediaResponse";
