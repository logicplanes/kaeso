import { forwardRef, useState, type ReactNode } from "react";
import { cn } from "../../utils/cn.js";
import { icons } from "../../icons/vocabulary.js";
import { useUiText } from "../../i18n/context.js";
import { Button } from "../button/button.js";
import { Dialog } from "../dialog/dialog.js";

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
          setOpen(true);
        }}
        className={cn("cursor-pointer transition-control focus-ring", className)}
      >
        {children}
      </button>
      <Dialog
        open={open}
        onOpenChange={setOpen}
        size="fit"
        title={label}
        description={detail}
        footer={
          <Button leadingIcon={icons.download} href={download ?? src} download={filename ?? ""}>
            {t("mediaView.download", "Download")}
          </Button>
        }
      >
        {/* The focus goes to the picture: it is read out, the arrow keys scroll a tall one, and a second Enter saves nothing. */}
        <img
          src={src}
          alt={alt ?? label}
          tabIndex={-1}
          data-autofocus=""
          className={cn("mx-auto max-w-full rounded-well bg-scan image-outline", !tall && "picture-limits")}
        />
      </Dialog>
    </>
  );
});
PictureButton.displayName = "PictureButton";
