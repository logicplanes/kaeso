import { forwardRef } from "react";
import { cn } from "../../utils/cn.js";
import { Tooltip } from "../tooltip/tooltip.js";
import { CLIENT_MARK_COLORS, CLIENT_MARKS, type ClientMark } from "./client-marks.js";

export { CLIENT_MARK_COLORS, CLIENT_MARKS, type ClientMark };

export const KAESO_CLIENT_BUTTON_VARIANTS = {} as const;
export const KAESO_CLIENT_BUTTON_DEFAULT_VARIANTS = {} as const;

export interface ClientButtonProps {
  client: ClientMark;
  "aria-label": string;
  /** The client's name, which the button shows in place of a mark Kaeso may not show. */
  name?: string | undefined;
  onClick?: (() => void) | undefined;
  className?: string | undefined;
  "data-force"?: string | undefined;
}

/**
 * An agent client's mark in a raised circle, as a button that opens how to connect it; its tooltip is its label. A client
 * whose mark Kaeso may not show gets a pill of the same height with its name.
 */
export const ClientButton = forwardRef<HTMLButtonElement, ClientButtonProps>(function ClientButton(
  { client, "aria-label": label, name, onClick, className, "data-force": force },
  ref,
) {
  const mark = CLIENT_MARKS[client];
  const button = (
    <button
      ref={ref}
      type="button"
      aria-label={label}
      data-client={client}
      {...(force ? { "data-force": force } : {})}
      onClick={onClick}
      className={cn(
        "relative inline-flex h-32 shrink-0 items-center justify-center rounded-pill text-fg material-secondary transition-control focus-ring tap-target",
        mark ? "w-32" : "px-12 text-small",
        className,
      )}
    >
      {mark ? (
        <svg viewBox="0 0 24 24" fill="currentColor" fillRule="evenodd" aria-hidden focusable="false" className={cn("size-16", CLIENT_MARK_COLORS[client])}>
          <path d={mark} />
        </svg>
      ) : (
        (name ?? label)
      )}
    </button>
  );
  return mark ? <Tooltip content={label}>{button}</Tooltip> : button;
});
ClientButton.displayName = "ClientButton";
