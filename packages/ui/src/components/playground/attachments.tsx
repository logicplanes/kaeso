import { forwardRef, type MouseEvent } from "react";
import { cn } from "../../utils/cn.js";
import { icons } from "../../icons/vocabulary.js";
import { useUiText } from "../../i18n/context.js";
import { Button } from "../button/button.js";
import { Icon } from "../icon/icon.js";
import { TruncatedText } from "../text/truncated.js";
import { Thumbnail } from "../thumbnail/thumbnail.js";

/** A file sent with a prompt: an image shows as a picture, anything else by its name and its kind. */
export interface Attachment {
  id: string;
  name: string;
  /** The file's media type, such as `image/png` or `application/pdf`. */
  type: string;
  /** Where the image can be drawn from: a `blob:` or `data:` URL. */
  src?: string | undefined;
}

/** @deprecated The next minor release removes it with `Attachments`. */
export const KAESO_ATTACHMENTS_VARIANTS = {
  align: {
    start: { classes: "justify-start", description: "At the start of the line: in the composer, above the prompt (default)" },
    end: { classes: "justify-end", description: "At the end of the line: above a sent prompt's bubble" },
  },
} as const;
/** @deprecated The next minor release removes it with `Attachments`. */
export const KAESO_ATTACHMENTS_DEFAULT_VARIANTS = { align: "start" } as const;

const isImage = (a: Attachment) => a.type.startsWith("image/") && !!a.src;

/** What the file is, in the letters people know it by: its ending, or for a recording without one its media type's. */
const kindOf = ({ name, type }: Attachment) => (/\.(\w{1,5})$/.exec(name)?.[1] ?? type.split(/[/;]/)[1] ?? "").toUpperCase();

export interface AttachmentsProps {
  items: readonly Attachment[];
  onRemove?: ((id: string) => void) | undefined;
  align?: keyof typeof KAESO_ATTACHMENTS_VARIANTS.align | undefined;
  "aria-label"?: string | undefined;
  className?: string | undefined;
}

/** @deprecated The next minor release removes it from the package; give `attachments` to `Composer` or to `UserMessage`, which draw it. */
export const Attachments = forwardRef<HTMLUListElement, AttachmentsProps>(function Attachments(
  { items, onRemove, align = "start", "aria-label": ariaLabel, className },
  ref,
) {
  const t = useUiText();
  if (items.length === 0) return null;
  const remove = (e: MouseEvent<HTMLElement>, id: string) => {
    // Pressed by keyboard, the button goes with its file: the next file's takes the focus, after the last one the text box.
    if (e.detail === 0) {
      const at = e.currentTarget.closest("li");
      const beside = (at?.nextElementSibling ?? at?.previousElementSibling)?.querySelector<HTMLElement>("button");
      (beside ?? at?.closest("form")?.querySelector("textarea"))?.focus();
    }
    onRemove?.(id);
  };
  return (
    <ul
      ref={ref}
      aria-label={ariaLabel ?? t("attachments.label", "Attachments")}
      className={cn("flex min-w-0 flex-wrap items-center gap-8", KAESO_ATTACHMENTS_VARIANTS.align[align].classes, className)}
    >
      {items.map((a) => (
        <li key={a.id} className="relative flex max-w-full min-w-0">
          {isImage(a) ? (
            <Thumbnail src={a.src ?? ""} alt={a.name} size="sm" />
          ) : (
            <div className={cn("flex h-64 max-w-240 min-w-0 items-center gap-8 rounded-well px-12 text-small shadow-ring", onRemove && "pe-32")}>
              <Icon icon={a.type === "application/pdf" ? icons.pdf : a.type.startsWith("audio/") ? icons.audio : icons.file} className="text-fg-secondary" />
              <div className="flex min-w-0 flex-col">
                <TruncatedText className="font-medium text-fg">{a.name}</TruncatedText>
                <span className="text-fg-secondary">{kindOf(a)}</span>
              </div>
            </div>
          )}
          {onRemove && (
            <Button
              size="xs"
              variant={isImage(a) ? "secondary" : "quiet"}
              icon={icons.close}
              aria-label={t("attachments.remove", "Remove {name}", { name: a.name })}
              onClick={(e) => remove(e, a.id)}
              className={cn("absolute end-4 top-4", isImage(a) && "controls-on-picture")}
            />
          )}
        </li>
      ))}
    </ul>
  );
});
Attachments.displayName = "Attachments";
