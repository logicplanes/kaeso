import { forwardRef } from "react";
import { cn } from "../../utils/cn.js";
import { BrandPicture, fitting, tileFor, useBrandMark } from "./brand-mark.js";
import { CLIENT_MARK_COLORS, CLIENT_MARKS, type ClientMark } from "./client-marks.js";

export { CLIENT_MARK_COLORS, CLIENT_MARKS, type ClientMark };

export const KAESO_CLIENT_BUTTON_VARIANTS = {} as const;
export const KAESO_CLIENT_BUTTON_DEFAULT_VARIANTS = {} as const;

export interface ClientButtonProps {
  client: ClientMark;
  "aria-label": string;
  /** The client's name, which the button shows beside its mark; its label by default. */
  name?: string | undefined;
  onClick?: (() => void) | undefined;
  className?: string | undefined;
  "data-force"?: string | undefined;
}

/** An agent client as a pill that opens how to connect it: its owner's mark, where Kaeso shows it, and its name. */
export const ClientButton = forwardRef<HTMLButtonElement, ClientButtonProps>(function ClientButton(
  { client, "aria-label": label, name, onClick, className, "data-force": force },
  ref,
) {
  const { mark: found, pending, onError } = useBrandMark("client", client);
  const mark = fitting(found, 20);
  // The mark's place is kept while it loads, so the button doesn't grow.
  const room = !!mark || pending;
  const { className: corners, ...theme } = tileFor(mark);
  return (
    <button
      ref={ref}
      type="button"
      aria-label={label}
      data-client={client}
      {...(force ? { "data-force": force } : {})}
      onClick={onClick}
      className={cn(
        "relative inline-flex h-32 shrink-0 items-center justify-center gap-6 rounded-pill px-12 text-small text-fg material-secondary transition-control focus-ring tap-target",
        room && "pl-8",
        className,
      )}
    >
      {room && (
        <span
          aria-hidden
          {...theme}
          className={cn("inline-flex size-20 shrink-0 items-center justify-center rounded-avatar", mark?.on && "bg-raised", corners)}
        >
          {mark && <BrandPicture mark={mark} tile={20} onError={onError} />}
        </span>
      )}
      {name ?? label}
    </button>
  );
});
ClientButton.displayName = "ClientButton";
