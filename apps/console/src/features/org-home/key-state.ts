import type { CredentialView } from "~/api/generated/types";
import { t } from "~/i18n";

/** Why the provider answers no request with the key, in a word or two. */
export const stopped = (k: CredentialView): string | null =>
  k.auth_error === "signed_out"
    ? t("orgHome.signedOut", "Signed out")
    : k.auth_error
      ? t("orgHome.noApiAccess", "No API access")
      : k.refused_at
        ? t("orgHome.refused", "Refused")
        : null;
