import { forwardRef, type Ref } from "react";
import { Button } from "../button/button.js";
import { ClientLogo } from "./client-logo.js";
import { CLIENT_MARK_COLORS, CLIENT_MARKS, useHasClientLogo, type ClientMark } from "./client-marks.js";

export { CLIENT_MARK_COLORS, CLIENT_MARKS, type ClientMark };

/** @deprecated The next minor release removes it with `ClientButton`; a `Button` has `KAESO_BUTTON_VARIANTS`. */
export const KAESO_CLIENT_BUTTON_VARIANTS = {} as const;
/** @deprecated The next minor release removes it with `ClientButton`; a `Button` has `KAESO_BUTTON_DEFAULT_VARIANTS`. */
export const KAESO_CLIENT_BUTTON_DEFAULT_VARIANTS = {} as const;

/** @deprecated The next minor release removes it with `ClientButton`; use `ButtonProps`. */
export interface ClientButtonProps {
  client: ClientMark;
  "aria-label": string;
  /** The client's name, which the button shows in place of a logo Kaeso doesn't show; its label by default. */
  name?: string | undefined;
  onClick?: (() => void) | undefined;
  className?: string | undefined;
  "data-force"?: string | undefined;
}

/**
 * An agent client's logo in a round button that opens how to connect it, or its name where Kaeso doesn't show the logo.
 *
 * @deprecated The next minor release removes it; use `<Button size="sm" icon={<ClientLogo client="claude" />} aria-label="Add to Claude" />`, or a `Button` with
 * the client's name where `useHasClientLogo` says there is no logo.
 */
export const ClientButton = forwardRef<HTMLButtonElement, ClientButtonProps>(function ClientButton({ client, name, onClick, ...rest }, ref) {
  const hasLogo = useHasClientLogo();
  const button = {
    ...rest,
    size: "sm",
    "data-client": client,
    onClick: onClick && (() => onClick()),
    ref: ref as Ref<HTMLButtonElement | HTMLAnchorElement>,
  } as const;
  return hasLogo(client) ? <Button {...button} icon={<ClientLogo client={client} />} /> : <Button {...button}>{name ?? rest["aria-label"]}</Button>;
});
ClientButton.displayName = "ClientButton";
