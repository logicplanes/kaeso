import { forwardRef, useState, type ReactNode } from "react";
import { cn, lazyModule } from "@logicplanes/taso/utils";
import { useUiText } from "@logicplanes/taso/i18n";
import { useLazyModuleRetried } from "@logicplanes/taso/parts";

// A picture is there before anybody opens it, and most places for one are empty.
const pictureWindow = lazyModule(() => import("./picture-window.js"), { base: () => import.meta.url });

/** From this many times as high as wide, a picture is read from top to bottom instead of seen whole. */
const TALL = 3;

interface PictureButtonProps {
  src: string;
  label: string;
  alt?: string | undefined;
  detail?: string | undefined;
  filename?: string | undefined;
  download?: string | undefined;
  className?: string | undefined;
  children: ReactNode;
}

/** A small picture that opens to the whole of it in a window. */
export const PictureButton = forwardRef<HTMLButtonElement, PictureButtonProps>(function PictureButton(
  { src, label, alt, detail, filename, download, className, children },
  ref,
) {
  const t = useUiText();
  const [open, setOpen] = useState(false);
  const [tall, setTall] = useState(false);
  const [loaded, retry] = useLazyModuleRetried(pictureWindow, true);
  return (
    <>
      <button
        ref={ref}
        type="button"
        aria-haspopup="dialog"
        aria-label={t("mediaView.enlarge", "View larger: {label}", { label: alt ?? label })}
        onClick={(e) => {
          const img = e.currentTarget.querySelector("img");
          setTall(!!img && img.naturalHeight > TALL * img.naturalWidth);
          retry();
          setOpen(true);
        }}
        className={cn("cursor-pointer transition-control focus-ring", className)}
      >
        {children}
      </button>
      {loaded && (
        <loaded.PictureWindow
          open={open}
          onOpenChange={setOpen}
          src={src}
          label={label}
          alt={alt ?? label}
          detail={detail}
          tall={tall}
          href={download ?? src}
          filename={filename ?? ""}
        />
      )}
    </>
  );
});
PictureButton.displayName = "PictureButton";
