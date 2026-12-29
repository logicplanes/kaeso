import type { RefObject } from "react";
import { Button, icons } from "@logicplanes/kaeso-ui";
import { t } from "~/i18n";

export interface PasswordKeyProps {
  field: RefObject<HTMLInputElement | null>;
  size: "sm" | "md";
  className?: string | undefined;
}

/**
 * The button in a sign-in field for the system's saved passwords, for where `savedPasswords()` says the app can open them. The
 * app opens them on a press; what is chosen there replaces what the field holds.
 */
export function PasswordKey({ field, ...look }: PasswordKeyProps) {
  const takeCursor = () => {
    field.current?.focus();
    field.current?.select();
  };
  return (
    <Button
      data-shell-password-key=""
      variant="quiet"
      icon={icons.key}
      aria-label={t("signIn.savedPasswords", "Saved passwords")}
      onMouseDown={(e) => e.preventDefault()}
      onClick={takeCursor}
      {...look}
    />
  );
}
