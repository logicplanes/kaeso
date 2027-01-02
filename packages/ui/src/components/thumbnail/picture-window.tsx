import { forwardRef } from "react";
import { cn } from "@logicplanes/taso/utils";
import { icons } from "../../icons/vocabulary.js";
import { useUiText } from "@logicplanes/taso/i18n";
import { Button } from "@logicplanes/taso/button";
import { Dialog } from "@logicplanes/taso/dialog";

interface PictureWindowProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  src: string;
  label: string;
  alt: string;
  detail: string | undefined;
  tall: boolean;
  href: string;
  filename: string;
}

/** The whole of a picture, over the page. */
export const PictureWindow = forwardRef<HTMLDivElement, PictureWindowProps>(function PictureWindow(
  { open, onOpenChange, src, label, alt, detail, tall, href, filename },
  ref,
) {
  const t = useUiText();
  return (
    <Dialog
      ref={ref}
      open={open}
      onOpenChange={onOpenChange}
      size="fit"
      title={label}
      description={detail}
      footer={
        <Button leadingIcon={icons.download} href={href} download={filename}>
          {t("mediaView.download", "Download")}
        </Button>
      }
    >
      {/* The focus goes to the picture: it is read out, the arrow keys scroll a tall one, and a second Enter saves nothing. */}
      <img
        src={src}
        alt={alt}
        tabIndex={-1}
        data-autofocus=""
        className={cn("mx-auto max-w-full rounded-well bg-scan image-outline", !tall && "picture-limits")}
      />
    </Dialog>
  );
});
PictureWindow.displayName = "PictureWindow";
