import { forwardRef } from "react";
import { cn } from "@logicplanes/taso/utils";
import { icons } from "../../icons/vocabulary.js";
import { Icon } from "@logicplanes/taso/icon";
import { BrandPicture, coversEdge, fitting, tileFor, useBrandMark } from "./brand-mark.js";
import type { ClientMark } from "./client-marks.js";

export const KAESO_CLIENT_LOGO_VARIANTS = {} as const;
export const KAESO_CLIENT_LOGO_DEFAULT_VARIANTS = {} as const;

// A symbol comes out as large as the 16px icons of the buttons beside it, and a file with its clear space built in fills the circle.
const TILE = 22;

export interface ClientLogoProps {
  client: ClientMark;
  className?: string | undefined;
}

/** An agent client's own logo, for the `icon` of a round `Button` whose `aria-label` says what it does for the client. */
export const ClientLogo = forwardRef<HTMLSpanElement, ClientLogoProps>(function ClientLogo({ client, className }, ref) {
  const { mark: found, pending, onError } = useBrandMark("client", client);
  const mark = fitting(found, TILE);
  const { className: ground, style, ...theme } = tileFor(mark);
  return (
    <span
      ref={ref}
      aria-hidden
      data-client={client}
      {...theme}
      style={{ width: TILE, height: TILE, ...style }}
      className={cn("inline-flex shrink-0 items-center justify-center rounded-avatar", (coversEdge(mark) || mark?.alone) && ground, className)}
    >
      {mark ? <BrandPicture mark={mark} tile={TILE} onError={onError} /> : pending ? null : <Icon icon={icons.agent} />}
    </span>
  );
});
ClientLogo.displayName = "ClientLogo";
