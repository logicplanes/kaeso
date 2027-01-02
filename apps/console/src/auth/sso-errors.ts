import { t } from "~/i18n";
import { toast } from "~/shell/toast";

const MESSAGES: Record<string, (provider?: string) => string> = {
  no_sso: () => t("signIn.ssoError.noSso", "No organization uses single sign-on for this sign-in; sign in another way."),
  invalid_link: () => t("signIn.ssoError.invalidLink", "This sign-in link isn't valid; start again from the sign-in page."),
  expired: () => t("signIn.ssoError.expired", "The sign-in expired or began in another browser; start again."),
  incomplete: () => t("signIn.ssoError.incomplete", "The identity provider's answer was incomplete; start again."),
  provider_refused: () => t("signIn.ssoError.providerRefused", "The identity provider refused the sign-in."),
  provider_unreachable: () => t("signIn.ssoError.providerUnreachable", "The identity provider couldn't be reached; try again shortly."),
  answer_unverified: () => t("signIn.ssoError.answerUnverified", "The identity provider's answer couldn't be verified; start again."),
  provider_incompatible: () =>
    t("signIn.ssoError.providerIncompatible", "The single sign-on connection doesn't work with this identity provider; tell an admin."),
  email_unverified: () => t("signIn.ssoError.emailUnverified", "The identity provider didn't confirm that your email address is verified."),
  invalid_email: () => t("signIn.ssoError.invalidEmail", "The identity provider sent an email address that isn't valid."),
  domain_not_allowed: () => t("signIn.ssoError.domain", "This organization's single sign-on doesn't sign in addresses at your domain."),
  no_verified_domain: () => t("signIn.ssoError.noVerifiedDomain", "This organization hasn't verified an email domain for single sign-on yet; ask an admin."),
  deactivated: () => t("signIn.ssoError.deactivated", "This account is deactivated."),
  no_access: () => t("signIn.ssoError.noAccess", "You have no access to this organization yet; ask an admin to invite you."),
  accept_invite: () => t("signIn.ssoError.acceptInvite", "You already have an account; sign in another way to accept the invitation."),
  link_required: () =>
    t("signIn.ssoError.linkRequired", "Your account isn't linked to this single sign-on; sign in another way and link it under Settings › Account › Security."),
  linked_elsewhere: () => t("signIn.ssoError.linkedElsewhere", "This identity is already linked to another Kaeso account."),
  other_account: () => t("signIn.ssoError.otherAccount", "You signed in at the identity provider as someone else; sign in there as yourself."),
  signed_in_as_other: () =>
    t("signIn.ssoError.signedInAsOther", "This browser is signed in to another account, which stays signed in; sign out first to switch."),
  cannot_confirm: (provider) =>
    provider
      ? t("signIn.ssoError.cannotConfirmNamed", "{provider} can't confirm a recent sign-in; use your password or an email link.", { provider })
      : t("signIn.ssoError.cannotConfirm", "The identity provider can't confirm a recent sign-in; use your password or an email link."),
  not_asked_again: () =>
    t(
      "signIn.ssoError.notAskedAgain",
      "The identity provider didn't ask you to sign in again; enter your address on Kaeso's sign-in page, or sign out at the provider first.",
    ),
  link_needs_sign_in: () => t("signIn.ssoError.linkNeedsSignIn", "Linking needs a new sign-in at the identity provider; sign out there, then link again."),
  other_address: () => t("signIn.ssoError.otherAddress", "The identity provider answered for another address; sign out there, or enter that one."),
  org_scheduled: () => t("signIn.ssoError.orgScheduled", "This organization is scheduled for deletion."),
  throttled: () => t("signIn.ssoError.throttled", "Too many sign-in attempts; try again in a few minutes."),
};

export function ssoErrorMessage(code: string, provider?: string): string {
  const message = Object.hasOwn(MESSAGES, code) ? MESSAGES[code] : undefined;
  return message ? message(provider) : t("signIn.ssoError.failed", "Single sign-on didn't work; try again.");
}

export function showSsoError(code: string, id = "sso-error", provider?: string): void {
  toast.error(ssoErrorMessage(code, provider), { id });
}
