import { forwardRef, useState } from "react";
import { useHydrating } from "../../hooks/use-hydrating.js";
import { useUiText } from "../../i18n/context.js";
import { cn } from "../../utils/cn.js";
import { icons } from "../../icons/vocabulary.js";
import { Button } from "../button/button.js";
import { Icon } from "../icon/icon.js";
import { TruncatedText } from "../text/truncated.js";
import { PictureButton } from "./picture.js";

export const KAESO_MEDIA_VIEW_VARIANTS = {
  kind: {
    image: { classes: "", description: "The whole picture on a plate; pressed, it opens in a window (default)" },
    audio: { classes: "col-span-full", description: "The browser's audio player" },
    video: { classes: "col-span-full", description: "The browser's video player on a 16:9 plate" },
    file: { classes: "col-span-full", description: "Nothing to show or play: a plate with the file's mark, its name and what it is" },
  },
  size: {
    md: { classes: "", description: "240px for a picture, 480px for the others: a file among others, such as one sent with a message (default)" },
    lg: { classes: "", description: "As wide as its place, a picture square: a file somebody came for, such as what a model made" },
  },
} as const;
export const KAESO_MEDIA_VIEW_DEFAULT_VARIANTS = { kind: "image", size: "md" } as const;

export interface MediaViewProps {
  /** Without an address there is only the file's name and what it was, such as for one that wasn't kept. */
  src?: string | undefined;
  label: string;
  alt?: string | undefined;
  kind?: keyof typeof KAESO_MEDIA_VIEW_VARIANTS.kind | undefined;
  size?: keyof typeof KAESO_MEDIA_VIEW_VARIANTS.size | undefined;
  detail?: string | undefined;
  filename?: string | undefined;
  download?: string | undefined;
  className?: string | undefined;
}

const MARKS = { image: icons.vision, audio: icons.audio, video: icons.file, file: icons.file } as const;

export const MediaView = forwardRef<HTMLElement, MediaViewProps>(function MediaView(
  { src, label, alt, kind = "image", size = "md", detail, filename, download, className },
  ref,
) {
  const t = useUiText();
  const [failedSrc, setFailedSrc] = useState<string>();
  const hydrating = useHydrating();
  const failed = !!src && src === failedSrc;
  const shown = src && !failed ? kind : "file";
  const says = [detail, failed && t("mediaView.failed", "Can't be opened here")].filter(Boolean).join(" · ");
  const large = size === "lg";
  const loads = {
    src,
    onError: () => setFailedSrc(src),
    // One that failed before hydration fired its error event before React listened for it.
    ref: (el: HTMLImageElement | HTMLMediaElement | null) => {
      if (hydrating && el && ("naturalWidth" in el ? el.complete && el.naturalWidth === 0 : el.error)) setFailedSrc(src);
    },
  };
  return (
    <figure
      ref={ref}
      className={cn(
        "flex w-full min-w-0 text-small",
        shown === "file" ? "min-h-56 items-center gap-8 rounded-group bg-fill-1 px-12 py-8" : "flex-col gap-8",
        !large && (shown === "image" ? "max-w-240" : "max-w-480"),
        KAESO_MEDIA_VIEW_VARIANTS.kind[shown].classes,
        className,
      )}
    >
      {shown === "file" && <Icon icon={/\.pdf$/i.test(filename ?? label) ? icons.pdf : MARKS[kind]} className="text-fg-secondary" />}
      {shown === "image" && src && (
        <PictureButton
          src={src}
          label={label}
          alt={alt}
          detail={detail}
          filename={filename}
          download={download}
          className={cn("relative w-full rounded-group bg-fill-1 hover:bg-fill-2 active:bg-fill-3", large ? "aspect-square" : "h-160")}
        >
          {/* Placed, so that its height is one a share can be taken of: WebKit takes none of a height that comes from a ratio. */}
          <span className="absolute inset-8 flex items-center justify-center">
            <img {...loads} alt={alt ?? label} decoding="async" className="max-h-full max-w-full rounded-well bg-scan image-outline" />
          </span>
        </PictureButton>
      )}
      {shown === "audio" && <audio {...loads} controls preload="metadata" aria-label={label} className="h-40 w-full" />}
      {shown === "video" && (
        <video {...loads} controls preload="metadata" playsInline aria-label={label} className="aspect-16/9 w-full rounded-group bg-fill-1 object-contain" />
      )}
      <figcaption data-line-end="" className={cn("flex min-w-0 gap-8", shown === "file" ? "flex-1 items-center" : "items-start px-12")}>
        <span className="flex min-w-0 flex-1 flex-wrap gap-x-8 py-3">
          <TruncatedText className="max-w-full font-medium text-fg">{label}</TruncatedText>
          {says && <span className="text-fg-secondary">{says}</span>}
        </span>
        {src && (
          <Button
            size="xs"
            variant="quiet"
            icon={icons.download}
            aria-label={t("mediaResponse.download", "Download {name}", { name: label })}
            href={download ?? src}
            download={filename ?? ""}
          />
        )}
      </figcaption>
    </figure>
  );
});
MediaView.displayName = "MediaView";
