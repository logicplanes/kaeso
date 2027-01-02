import { formatDate, formatNumber } from "@logicplanes/kaeso-ui/format";
import { locale, t } from "~/i18n";
import english from "~/i18n/locales/en/errors.json";

type Values = Record<string, string>;
type Convert = "limit" | "who" | "whoList" | "number" | "date" | "codeList" | "codeChoice" | "codeOr" | "toolChoice" | "timeoutStage" | "wait";

type ErrorKey = keyof typeof english;

interface Rule {
  key: ErrorKey;
  text: (values: Values) => string;
  convert?: Readonly<Record<string, Convert>>;
}

interface Compiled extends Rule {
  english: string;
  head: string;
  tail: string;
  pattern?: RegExp;
}

const rule = (key: ErrorKey, text: (values: Values) => string, convert?: Readonly<Record<string, Convert>>): Rule =>
  convert ? { key, text, convert } : { key, text };

const messages = (): Rule[] => [
  rule("errors.modelTokenNeedsOidc", () =>
    t("errors.modelTokenNeedsOidc", "Connect your organization's OIDC identity provider first; token entries use its issuer."),
  ),
  rule("errors.modelTokenAudienceTaken", () => t("errors.modelTokenAudienceTaken", "This audience already has a token entry in the project.")),
  rule("errors.modelTokenInvalid", () => t("errors.modelTokenInvalid", "The identity provider token or project is invalid.")),
  rule("errors.modelTokenAmbiguous", () => t("errors.modelTokenAmbiguous", "Several projects take this token; name one in `x-kaeso-project`.")),
  rule("errors.modelTokenMember", () => t("errors.modelTokenMember", "Sign in to Kaeso through SSO and ask a project admin for model access.")),
  rule("errors.modelTokenClient", () =>
    t("errors.modelTokenClient", "This app may not use identity provider tokens here; ask a project admin to add its client ID."),
  ),
  rule("errors.modelTokenClientsTooMany", () => t("errors.modelTokenClientsTooMany", "`clients` takes at most 20 client IDs.")),
  rule("errors.modelTokenClientsInvalid", () =>
    t("errors.modelTokenClientsInvalid", "Every entry of `clients` must be a client ID of 1 to 255 visible characters."),
  ),
  rule("errors.modelTokenAudienceShared", () =>
    t("errors.modelTokenAudienceShared", "Tokens for every app hold this audience; use one of Kaeso's own or list the client apps."),
  ),
  rule("errors.modelTokenUnavailable", () => t("errors.modelTokenUnavailable", "Kaeso cannot check identity provider tokens right now. Try again shortly.")),
  rule("errors.keyDisabledByPerson", () =>
    t("errors.keyDisabledByPerson", "A person disabled this key, so only a person can enable it; use a console session."),
  ),
  rule("errors.keyDisabledBySomeoneElse", () =>
    t("errors.keyDisabledBySomeoneElse", "Someone else disabled this key; ask a holder of `keys.all.manage` to enable it."),
  ),
  rule("errors.keysCantMintPlatformKeys", () => t("errors.keysCantMintPlatformKeys", "Keys can't create keys with platform access; use a console session.")),
  rule("errors.keysBeyondTheirOwnLimits", () =>
    t("errors.keysBeyondTheirOwnLimits", "A key can only create or rotate keys within its own limits; use a console session."),
  ),
  rule("errors.keysCantWidenTheirOwn", (v) => t("errors.keysCantWidenTheirOwn", "A key can't widen `{field}` beyond its own; use a console session.", v)),
  rule("errors.signInFirst", () => t("errors.signInFirst", "Sign in first.")),
  rule("errors.sessionEnded", () => t("errors.sessionEnded", "Your session has ended; sign in again.")),
  rule("errors.recentSignIn", () => t("errors.recentSignIn", "This action needs a sign-in from the last 15 minutes; sign in again.")),
  rule("errors.consoleSessionOnly", () => t("errors.consoleSessionOnly", "This needs a console session; API keys cannot manage accounts or the instance.")),
  rule("errors.instanceAdminsOnly", () => t("errors.instanceAdminsOnly", "Only instance admins can do this.")),
  rule("errors.signUpInvitationOnly", () =>
    t("errors.signUpInvitationOnly", "Accounts on this install are by invitation only; ask an administrator to invite you."),
  ),
  rule("errors.signUpDomainNotAllowed", () =>
    t("errors.signUpDomainNotAllowed", "This email address can't create an account here; ask an administrator to invite you."),
  ),
  rule("errors.orgCreationDomainNotAllowed", () =>
    t("errors.orgCreationDomainNotAllowed", "Your email address can't create organizations here; ask an instance admin."),
  ),
  rule("errors.orgCreationInstanceAdminsOnly", () =>
    t("errors.orgCreationInstanceAdminsOnly", "Only instance admins can create organizations on this install."),
  ),
  rule("errors.missingRightOrg", (v) => t("errors.missingRightOrg", "You need the right `{right}` in this organization; ask one of its admins for it.", v)),
  rule("errors.missingRightProject", (v) => t("errors.missingRightProject", "You need the right `{right}` in this project; ask one of its admins for it.", v)),
  rule("errors.bearerKey", () => t("errors.bearerKey", "Send the key as `Authorization: Bearer <key>`.")),
  rule("errors.keyNoPlatformAccess", () => t("errors.keyNoPlatformAccess", "This key has no Platform API access; use a key with platform access.")),
  rule("errors.keyNoToolAccess", () => t("errors.keyNoToolAccess", "This key has no tool access; use a key with tool access to call tools.")),
  rule("errors.keyCallsNoModels", () => t("errors.keyCallsNoModels", "This key can't call models; use one that can to run evals.")),
  // An older gateway says it with these words.
  rule("errors.keyNoInferenceAccess", () =>
    t("errors.keyNoInferenceAccess", "This key has no inference access; use a key with inference access to run evals."),
  ),
  rule("errors.crossSiteOrigin", (v) => t("errors.crossSiteOrigin", "Open Kaeso at {expected}; it refuses requests from pages at other addresses.", v)),
  rule("errors.projectKeyOwnProject", () => t("errors.projectKeyOwnProject", "Project API keys work only in their own project; use an org platform key.")),
  rule("errors.orgRequiresSso", () => t("errors.orgRequiresSso", "This organization requires signing in with SSO.")),
  rule("errors.otherSignIn", () => t("errors.otherSignIn", "You signed in with SSO; sign in with your password or a sign-in link to do this.")),
  rule("errors.sessionOnly", () => t("errors.sessionOnly", "Only a console session can do this; API keys and agents can't.")),
  rule("errors.orgRefusesAgents", () => t("errors.orgRefusesAgents", "This organization doesn't allow agents; ask one of its admins.")),
  rule("errors.instanceRefusesAgents", () => t("errors.instanceRefusesAgents", "This Kaeso install doesn't allow agents; ask an instance admin.")),
  rule("errors.agentUnknownRight", (v) => t("errors.agentUnknownRight", "`{name}` is not a right an agent can be given.", v)),
  rule("errors.agentPolicyRefuses", (v) => t("errors.agentPolicyRefuses", "The agent policy here doesn't allow `{right}`; leave it out.", v)),
  rule("errors.agentOrgClosed", () => t("errors.agentOrgClosed", "An organization you chose doesn't allow agents; leave it out.")),
  rule("errors.agentNeverGrantable", (v) => t("errors.agentNeverGrantable", "`{right}` can't be given to agents.", v)),
  rule("errors.agentProjectTwice", () => t("errors.agentProjectTwice", "Each project can be listed only once.")),
  rule("errors.agentOrgTwice", () => t("errors.agentOrgTwice", "Each organization can be listed only once.")),
  rule("errors.agentPreset", () => t("errors.agentPreset", "`preset` must be `observer`, `builder`, `operator` or `full`.")),
  rule("errors.agentInstanceRights", () => t("errors.agentInstanceRights", "Only instance admins can give an agent instance rights.")),
  rule("errors.agentRequestEnded", () => t("errors.agentRequestEnded", "This sign-in request has ended or was used; connect the agent again.")),
  rule("errors.orgAgentMax", () => t("errors.orgAgentMax", "`max` must be `observer`, `builder`, `operator` or `full`.")),
  rule("errors.instanceAgentMax", () => t("errors.instanceAgentMax", "`max` must be `none`, `read`, `configure` or `admin`.")),
  rule("errors.ssoOnly", () => t("errors.ssoOnly", "Your organization requires single sign-on; continue with its identity provider.")),
  rule("errors.managedAddress", () => t("errors.managedAddress", "Your organization manages this address; change it at its identity provider.")),
  rule("errors.managedName", () => t("errors.managedName", "Your organization manages this name; change it at its identity provider.")),
  rule("errors.adminSsoNoConnection", () => t("errors.adminSsoNoConnection", "This organization has no SSO connection; connect one first.")),
  rule("errors.orgRequires2fa", () => t("errors.orgRequires2fa", "This organization requires two-factor authentication; set it up, then sign in again.")),
  rule("errors.orgReadOnly", () => t("errors.orgReadOnly", "This organization is scheduled for deletion; nothing in it can be changed.")),
  rule("errors.internal", (v) => t("errors.internal", "Something went wrong in the gateway; report request {request} to your admin.", v)),
  rule("errors.databaseDiskFull", () => t("errors.databaseDiskFull", "Kaeso's database has no room left on its disk; ask your admin to make room.")),
  rule("errors.databaseUnavailable", () => t("errors.databaseUnavailable", "Kaeso cannot reach its database right now; try again shortly.")),
  rule("errors.somethingWrong", () => t("errors.somethingWrong", "Something went wrong; try again.")),
  rule("errors.noEndpoint", () => t("errors.noEndpoint", "No such endpoint in the Platform API.")),
  rule("errors.methodNotAllowed", (v) => t("errors.methodNotAllowed", "This endpoint does not accept `{method}` requests.", v)),
  rule("errors.notFound.organization", () => t("errors.notFound.organization", "No such organization, or you cannot see it.")),
  rule("errors.notFound.project", () => t("errors.notFound.project", "No such project, or you cannot see it.")),
  rule("errors.notFound.member", () => t("errors.notFound.member", "No such member, or you cannot see it.")),
  rule("errors.notFound.projectMember", () => t("errors.notFound.projectMember", "No such project member, or you cannot see it.")),
  rule("errors.notFound.membership", () => t("errors.notFound.membership", "No such membership, or you cannot see it.")),
  rule("errors.notFound.user", () => t("errors.notFound.user", "No such user, or you cannot see it.")),
  rule("errors.notFound.invite", () => t("errors.notFound.invite", "No such invite, or you cannot see it.")),
  rule("errors.notFound.pendingInvite", () => t("errors.notFound.pendingInvite", "No such pending invite, or you cannot see it.")),
  rule("errors.notFound.role", () => t("errors.notFound.role", "No such role, or you cannot see it.")),
  rule("errors.notFound.dataset", () => t("errors.notFound.dataset", "No such dataset, or you cannot see it.")),
  rule("errors.notFound.item", () => t("errors.notFound.item", "No such item, or you cannot see it.")),
  rule("errors.notFound.prompt", () => t("errors.notFound.prompt", "No such prompt, or you cannot see it.")),
  rule("errors.notFound.version", () => t("errors.notFound.version", "No such version, or you cannot see it.")),
  rule("errors.notFound.label", () => t("errors.notFound.label", "No such label, or you cannot see it.")),
  rule("errors.notFound.orgRight", () => t("errors.notFound.orgRight", "No such org right, or you cannot see it.")),
  rule("errors.notFound.projectRight", () => t("errors.notFound.projectRight", "No such project right, or you cannot see it.")),
  rule("errors.notFound.key", () => t("errors.notFound.key", "No such key, or you cannot see it.")),
  rule("errors.notFound.agent", () => t("errors.notFound.agent", "No such agent, or you cannot see it.")),
  rule("errors.notFound.platformKey", () => t("errors.notFound.platformKey", "No such platform key, or you cannot see it.")),
  rule("errors.notFound.credential", () => t("errors.notFound.credential", "No such credential, or you cannot see it.")),
  rule("errors.notFound.customProvider", () => t("errors.notFound.customProvider", "No such custom provider, or you cannot see it.")),
  rule("errors.notFound.serviceAccount", () => t("errors.notFound.serviceAccount", "No such service account, or you cannot see it.")),
  rule("errors.notFound.activeServiceAccount", () => t("errors.notFound.activeServiceAccount", "No such active service account, or you cannot see it.")),
  rule("errors.notFound.alias", () => t("errors.notFound.alias", "No such alias, or you cannot see it.")),
  rule("errors.notFound.catalogueModel", () => t("errors.notFound.catalogueModel", "No such catalogue model, or you cannot see it.")),
  rule("errors.notFound.limit", () => t("errors.notFound.limit", "No such limit, or you cannot see it.")),
  rule("errors.stale.catalogueModel", () => t("errors.stale.catalogueModel", "This catalogue model was changed since you loaded it; reload it and try again.")),
  rule("errors.stale.limit", () => t("errors.stale.limit", "This limit was changed since you loaded it; reload it and try again.")),
  rule("errors.stale.agentProtection", () =>
    t("errors.stale.agentProtection", "This agent protection was changed since you loaded it; reload it and try again."),
  ),
  rule("errors.protection.inARow", (v) => t("errors.protection.inARow", "`{field}` is 3 to 1000 requests in a row.", v)),
  rule("errors.protection.perMinute", () => t("errors.protection.perMinute", "`bursts.per_minute` is 10 to 100000.")),
  rule("errors.protection.factor", () => t("errors.protection.factor", "`bursts.factor` is 2 to 100.")),
  rule("errors.protection.slowSeconds", () => t("errors.protection.slowSeconds", "`slow_seconds` is 1 to 60.")),
  rule("errors.protection.actions", () => t("errors.protection.actions", "Use `off`, `alert`, `slow` or `stop`.")),
  rule("errors.protection.rules", () => t("errors.protection.rules", "Use `repeats`, `errors`, `stalls` or `bursts`.")),
  rule("errors.protection.archived", () => t("errors.protection.archived", "The project is archived; its agent protection cannot change.")),
  rule(
    "errors.sessionStopped.repeats",
    (v) => t("errors.sessionStopped.repeats", "Session stopped: it repeated the same tool calls {count} times; start a new session.", v),
    { count: "number" },
  ),
  rule(
    "errors.sessionStopped.errors",
    (v) => t("errors.sessionStopped.errors", "Session stopped: it got the same error {count} times in a row; start a new session.", v),
    { count: "number" },
  ),
  rule(
    "errors.sessionStopped.stalls",
    (v) => t("errors.sessionStopped.stalls", "Session stopped: {count} replies in a row added nothing; start a new session.", v),
    {
      count: "number",
    },
  ),
  rule(
    "errors.sessionStopped.bursts",
    (v) => t("errors.sessionStopped.bursts", "Session stopped: it sent {count} requests in a minute; start a new session.", v),
    {
      count: "number",
    },
  ),
  rule("errors.stale.customProvider", () => t("errors.stale.customProvider", "This custom provider was changed since you loaded it; reload it and try again.")),
  rule("errors.notFound.logEntry", () => t("errors.notFound.logEntry", "No such log entry, or you cannot see it.")),
  rule("errors.notFound.auditEvent", () => t("errors.notFound.auditEvent", "No such audit event, or you cannot see it.")),
  rule("errors.notFound.picture", () => t("errors.notFound.picture", "No such picture, or you cannot see it.")),
  rule("errors.notFound.session", () => t("errors.notFound.session", "No such session, or you cannot see it.")),
  rule("errors.notFound.ssoConnection", () => t("errors.notFound.ssoConnection", "No such SSO connection, or you cannot see it.")),
  rule("errors.notFound.link", () => t("errors.notFound.link", "No such link, or you cannot see it.")),
  rule("errors.notFound.totpSetup", () => t("errors.notFound.totpSetup", "No such TOTP setup, or you cannot see it.")),
  rule("errors.wrongCredentials", () => t("errors.wrongCredentials", "The email or password is wrong.")),
  rule("errors.tooManySignIns", (v) => t("errors.tooManySignIns", "Too many failed sign-ins; try again in {wait} or use a sign-in link.", v), { wait: "wait" }),
  rule("errors.signInUnavailable", () => t("errors.signInUnavailable", "Signing in is unavailable right now; try again shortly.")),
  rule("errors.deviceCodeUnknown", () => t("errors.deviceCodeUnknown", "No sign-in is waiting for this code; check it or start the sign-in again.")),
  rule("errors.deviceCodesThrottled", (v) => t("errors.deviceCodesThrottled", "Too many codes tried; try again in {wait}.", v), { wait: "wait" }),
  rule("errors.tooManyAttempts", (v) => t("errors.tooManyAttempts", "Too many attempts from your address; try again in {wait}.", v), { wait: "wait" }),
  rule("errors.passwordSignInOff", () => t("errors.passwordSignInOff", "Password sign-in is turned off on this install.")),
  rule("errors.magicLinkOff", () => t("errors.magicLinkOff", "Sign-in links are turned off on this install.")),
  rule("errors.noMailSignIn", () => t("errors.noMailSignIn", "This install sends no email; ask its operator for a sign-in link.")),
  rule("errors.noMailPassword", () => t("errors.noMailPassword", "This install sends no email; ask its operator for a link to set a new password.")),
  rule("errors.noMailSignUp", () => t("errors.noMailSignUp", "This install sends no email; ask an administrator to invite you.")),
  rule("errors.noMailNewAddress", () => t("errors.noMailNewAddress", "This install can't email a new address to confirm it; its operator can set up SMTP.")),
  rule("errors.noMailTest", () => t("errors.noMailTest", "This install sends no email; set KAESO_MAIL_TRANSPORT to smtp and KAESO_SMTP_HOST first.")),
  rule("errors.demoReadOnly", () => t("errors.demoReadOnly", "This demo is read-only; install Kaeso to change it.")),
  rule("errors.demoNoProviders", () => t("errors.demoNoProviders", "This demo calls no providers; install Kaeso to connect your own.")),
  rule("errors.noDemo", () => t("errors.noDemo", "This install has no demo.")),
  rule("errors.accountDeactivated", () => t("errors.accountDeactivated", "This account is deactivated.")),
  rule("errors.accountDeactivatedContact", () => t("errors.accountDeactivatedContact", "This account is deactivated; contact your Kaeso administrator.")),
  rule("errors.signInExpired", () => t("errors.signInExpired", "The sign-in has expired; enter your email and password again.")),
  rule("errors.codeOrRecoveryCode", () => t("errors.codeOrRecoveryCode", "Send either `code` or `recovery_code`.")),
  rule("errors.codeInvalidOrUsed", () => t("errors.codeInvalidOrUsed", "That code isn't valid or was already used.")),
  rule("errors.challengeCodesUsedUp", () => t("errors.challengeCodesUsedUp", "Too many wrong codes for this sign-in; start signing in again.")),
  rule("errors.codesLocked", () => t("errors.codesLocked", "Too many wrong codes in a row; sign in with a recovery code or reset your password.")),
  rule("errors.appCodesLocked", () => t("errors.appCodesLocked", "Codes from your app are locked after too many wrong ones; use a recovery code.")),
  rule("errors.enterSecondFactor", () => t("errors.enterSecondFactor", "Enter a code from your authenticator app or a recovery code.")),
  rule("errors.emailCancelLinkInvalid", () => t("errors.emailCancelLinkInvalid", "This link is invalid, used or expired; the change may already be done.")),
  rule("errors.signInLinkInvalid", () => t("errors.signInLinkInvalid", "This sign-in link is invalid, used or expired; request a new one.")),
  rule("errors.appSignInEnded", () => t("errors.appSignInEnded", "This sign-in has expired or was already used; start again from the app.")),
  rule("errors.appSignInChallenge", () => t("errors.appSignInChallenge", "`code_challenge` must be 43 base64url characters.")),
  rule("errors.tooManyAppSignIns", (v) => t("errors.tooManyAppSignIns", "Too many app sign-ins; try again in {wait}.", v), { wait: "wait" }),
  rule("errors.appSignInOtherAccount", (v) =>
    t("errors.appSignInOtherAccount", "Your browser is signed in to another account; sign in there as {name} and try again.", v),
  ),
  rule("errors.resetLinkInvalid", () => t("errors.resetLinkInvalid", "This reset link is invalid, used or expired; request a new one.")),
  rule("errors.signupLinkInvalid", () => t("errors.signupLinkInvalid", "This signup link is invalid, used or expired; request a new one.")),
  rule("errors.confirmLinkInvalid", () => t("errors.confirmLinkInvalid", "This confirmation link is invalid, used or expired.")),
  rule("errors.accountExistsSignIn", () => t("errors.accountExistsSignIn", "An account with this address exists; sign in instead.")),
  rule("errors.alreadySetUp", () => t("errors.alreadySetUp", "Kaeso is already set up; sign in instead.")),
  rule("errors.setupLinkInvalid", () => t("errors.setupLinkInvalid", "The setup link is invalid or expired; run `kaeso-instance setup-link` for a new one.")),
  rule("errors.inviteInvalidAskNew", () => t("errors.inviteInvalidAskNew", "This invitation is no longer valid; ask for a new one.")),
  rule("errors.inviteInvalid", () => t("errors.inviteInvalid", "This invitation is no longer valid.")),
  rule("errors.inviteForOther", (v) => t("errors.inviteForOther", "This invitation is for {email}; sign in with that address to accept it.", v)),
  rule("errors.inviteAccountExists", (v) => t("errors.inviteAccountExists", "An account with {email} exists; sign in to accept the invitation.", v)),
  rule("errors.ssoNoOrg", () => t("errors.ssoNoOrg", "No organization uses SSO for this sign-in; use another way to sign in.")),
  rule("errors.ssoOrgOrEmail", () => t("errors.ssoOrgOrEmail", "Send either `org` or `email`.")),
  rule("errors.ssoEnterEmail", () => t("errors.ssoEnterEmail", "Enter your email to sign in with single sign-on.")),
  rule("errors.nextPath", () => t("errors.nextPath", "`next` must be a console path on this install, starting with one `/`.")),
  rule("errors.setupPasswordOff", () => t("errors.setupPasswordOff", "Password sign-in is turned off on this install; leave `password` out.")),
  rule("errors.idpRefused", () => t("errors.idpRefused", "The identity provider refused the sign-in.")),
  rule("errors.idpIncomplete", () => t("errors.idpIncomplete", "The identity provider's answer is incomplete.")),
  rule("errors.idpInvalidEmail", () => t("errors.idpInvalidEmail", "The identity provider sent an invalid email address.")),
  rule("errors.idpUnreachable", () => t("errors.idpUnreachable", "The identity provider could not be reached.")),
  rule("errors.idpUnverified", () => t("errors.idpUnverified", "The identity provider's answer could not be verified.")),
  rule("errors.idpIncompatible", () => t("errors.idpIncompatible", "The SSO connection doesn't work with this identity provider.")),
  rule("errors.ssoExpired", () => t("errors.ssoExpired", "The SSO sign-in expired or began in another browser; start again.")),
  rule("errors.ssoDomains", (v) => t("errors.ssoDomains", "This organization's SSO only signs in addresses of {domains}.", v)),
  rule("errors.idpEmailUnverified", () => t("errors.idpEmailUnverified", "The identity provider didn't confirm that the email address is verified.")),
  rule("errors.ssoSecretAgain", () => t("errors.ssoSecretAgain", "Send `client_secret` again when you change `issuer` or `client_id`.")),
  rule("errors.issuerPlain", () => t("errors.issuerPlain", "`issuer` takes no query, fragment or credentials.")),
  rule("errors.ssoLinkRequired", () => t("errors.ssoLinkRequired", "Your account isn't linked to this SSO; sign in another way and link it under Account.")),
  rule("errors.ssoLinkedElsewhere", () => t("errors.ssoLinkedElsewhere", "This SSO identity is already linked to another Kaeso account.")),
  rule("errors.ssoSignedInAsOther", () => t("errors.ssoSignedInAsOther", "This browser is signed in to another account; sign out first, then sign in again.")),
  rule("errors.ssoOtherAccount", () => t("errors.ssoOtherAccount", "You signed in at the identity provider as someone else; sign in there as yourself.")),
  rule("errors.ssoCannotConfirm", () =>
    t("errors.ssoCannotConfirm", "The identity provider can't confirm a recent sign-in; use your password or an email link."),
  ),
  rule("errors.ssoNotAskedAgain", () =>
    t("errors.ssoNotAskedAgain", "The identity provider didn't ask you again; sign out there or enter your address in Kaeso."),
  ),
  rule("errors.ssoLinkNeedsSignIn", () =>
    t("errors.ssoLinkNeedsSignIn", "Linking needs a new sign-in at the identity provider; sign out there, then link again."),
  ),
  rule("errors.ssoOtherAddress", () => t("errors.ssoOtherAddress", "The identity provider answered for another address; sign out there, or enter that one.")),
  rule("errors.noOrgAccess", () => t("errors.noOrgAccess", "You have no access to this organization yet; ask an admin to invite you.")),
  rule("errors.sent.signInLink", () => t("errors.sent.signInLink", "If an account exists for this address, we sent it a sign-in link.")),
  rule("errors.sent.resetLink", () => t("errors.sent.resetLink", "If an account exists for this address, we sent it a password reset link.")),
  rule("errors.sent.signupLink", (v) => t("errors.sent.signupLink", "Open the link we sent to {email} to continue.", v)),
  rule("errors.sent.confirmEmail", (v) => t("errors.sent.confirmEmail", "Open the link we sent to {email} to confirm the change.", v)),
  rule("errors.passwordTooShort", (v) => t("errors.passwordTooShort", "Passwords need at least {min} characters.", v)),
  rule("errors.passwordTooLong", (v) => t("errors.passwordTooLong", "Passwords can have at most {max} characters.", v)),
  rule("errors.currentPasswordWrong", () => t("errors.currentPasswordWrong", "The current password is wrong.")),
  rule("errors.enterCurrentPassword", () => t("errors.enterCurrentPassword", "Enter your current password.")),
  rule("errors.twoFactorAlreadyOn", () => t("errors.twoFactorAlreadyOn", "Two-factor authentication is already on; turn it off to set it up again.")),
  rule("errors.codeServerClock", () => t("errors.codeServerClock", "That code isn't valid; this server's clock is wrong, so ask your admin to set it.")),
  rule("errors.codeInvalidClock", () => t("errors.codeInvalidClock", "That code isn't valid; check your device's clock and try the next one.")),
  rule("errors.orgRequires2faCannotOff", (v) =>
    t("errors.orgRequires2faCannotOff", "The organization {org} requires two-factor authentication, so it cannot be turned off.", v),
  ),
  rule("errors.turnOn2faFirst", () => t("errors.turnOn2faFirst", "Turn on two-factor authentication first.")),
  rule("errors.addressInUse", () => t("errors.addressInUse", "Another account uses this address.")),
  rule("errors.addressInUseNow", () => t("errors.addressInUseNow", "Another account uses this address now.")),
  rule("errors.tooManyEmails", () => t("errors.tooManyEmails", "Too many emails to this address; try again later.")),
  rule("errors.tooManyRunningWatchers", () =>
    t("errors.tooManyRunningWatchers", "Too many consoles are watching running requests on this gateway; try again in a minute."),
  ),
  rule("errors.transferBeforeDeleteAccount", (v) => t("errors.transferBeforeDeleteAccount", "Transfer ownership of {orgs} before you delete the account.", v)),
  rule("errors.lastOwnerLeaving", () => t("errors.lastOwnerLeaving", "You are this organization's last owner; transfer ownership before leaving.")),
  rule("errors.invalidEmail", (v) => t("errors.invalidEmail", "`{value}` is not a valid email address.", v)),
  rule("errors.pictureNotBase64", () => t("errors.pictureNotBase64", "The picture isn't valid base64.")),
  rule("errors.pictureEmpty", () => t("errors.pictureEmpty", "The picture is empty.")),
  rule("errors.pictureTooLarge", () => t("errors.pictureTooLarge", "The picture is larger than 512 KiB.")),
  rule("errors.pictureType", () => t("errors.pictureType", "The picture must be a PNG, JPEG or WebP image.")),
  rule("errors.pictureMismatch", (v) => t("errors.pictureMismatch", "The picture is {actual}, not {declared}.", v)),
  rule("errors.onlyOwnersInviteOwners", () => t("errors.onlyOwnersInviteOwners", "Only owners can invite owners.")),
  rule("errors.onlyOwnersMakeOwners", () => t("errors.onlyOwnersMakeOwners", "Only owners can make someone an owner or change an owner's role.")),
  rule("errors.onlyOwnersRemoveOwners", () => t("errors.onlyOwnersRemoveOwners", "Only owners can remove an owner.")),
  rule("errors.lastOwnerMakeAnother", () => t("errors.lastOwnerMakeAnother", "This is the organization's last owner; make someone else an owner first.")),
  rule("errors.lastOwnerTransfer", () => t("errors.lastOwnerTransfer", "This is the organization's last owner; transfer ownership first.")),
  rule("errors.alreadyOrgMember", (v) => t("errors.alreadyOrgMember", "{email} is already a member of this organization.", v)),
  rule("errors.projectNeedsRole", () => t("errors.projectNeedsRole", "Each project needs a `role`.")),
  rule("errors.noActiveProject", () => t("errors.noActiveProject", "No such active project in this organization.")),
  rule("errors.chooseAnotherMember", () => t("errors.chooseAnotherMember", "Choose another member.")),
  rule("errors.newOwnerActiveMember", () => t("errors.newOwnerActiveMember", "The new owner must be an active member of the organization.")),
  rule("errors.memberHoldsMoreRights", () => t("errors.memberHoldsMoreRights", "You can't change a member who holds rights you don't hold.")),
  rule("errors.serviceAccountHoldsMoreRights", () =>
    t("errors.serviceAccountHoldsMoreRights", "You can't change a service account that holds rights you don't hold."),
  ),
  rule("errors.orgAlreadyScheduled", () => t("errors.orgAlreadyScheduled", "The organization is already scheduled for deletion.")),
  rule("errors.orgNotScheduled", () => t("errors.orgNotScheduled", "The organization is not scheduled for deletion.")),
  rule("errors.orgPastRestore", () => t("errors.orgPastRestore", "The organization is being deleted for good and can no longer be restored.")),
  rule("errors.onlyScheduledDeleteNow", () => t("errors.onlyScheduledDeleteNow", "Only an organization scheduled for deletion can be deleted now.")),
  rule("errors.noOrgDeletion", () => t("errors.noOrgDeletion", "This instance doesn't allow deleting organizations.")),
  rule("errors.restoreBeforeOwner", () => t("errors.restoreBeforeOwner", "Restore the organization before appointing an owner.")),
  rule("errors.ownerActiveUser", () => t("errors.ownerActiveUser", "The owner must be an active user.")),
  rule("errors.newOwnerActiveUser", () => t("errors.newOwnerActiveUser", "The new owner must be an active user.")),
  rule("errors.rolePresetOldName", () => t("errors.rolePresetOldName", "Send `role` only; `preset` is its old name.")),
  rule("errors.roleNotRoleId", () => t("errors.roleNotRoleId", "`role` is not a role id.")),
  rule("errors.noSuchRole", () => t("errors.noSuchRole", "No such role in this organization; see its roles.")),
  rule("errors.projectRoleGiven", () => t("errors.projectRoleGiven", "This is a project role; choose an org role.")),
  rule("errors.orgRoleGiven", () => t("errors.orgRoleGiven", "This is an org role; choose a project role.")),
  rule("errors.scopeOrgOrProject", () => t("errors.scopeOrgOrProject", "`scope` must be org or project.")),
  rule("errors.projectRightsOrgOnly", () => t("errors.projectRightsOrgOnly", "Only org roles have `project_rights`.")),
  rule("errors.roleHoldsMoreRights", () => t("errors.roleHoldsMoreRights", "You can't change a role with rights you don't hold.")),
  rule("errors.roleNameLength", () => t("errors.roleNameLength", "`name` must be 1 to 50 characters.")),
  rule("errors.builtinRoleName", () => t("errors.builtinRoleName", "That's the name of a built-in role; choose another.")),
  rule("errors.roleDescriptionLength", () => t("errors.roleDescriptionLength", "`description` must be at most 200 characters.")),
  rule("errors.roleNameTaken", () => t("errors.roleNameTaken", "A custom role with this name already exists.")),
  rule("errors.maxCustomRoles", (v) => t("errors.maxCustomRoles", "An organization can have at most {max} custom roles.", v)),
  rule("errors.maxGroups", (v) => t("errors.maxGroups", "An organization can have at most {max} groups.", v)),
  rule("errors.groupScimManaged", () => t("errors.groupScimManaged", "Your identity provider manages this group through SCIM; change it there.")),
  rule("errors.groupFromSignIns", () => t("errors.groupFromSignIns", "Sign-ins set this group's members; add people to the group in your identity provider.")),
  rule("errors.groupExternalIdTaken", () => t("errors.groupExternalIdTaken", "Another group has this identity provider id.")),
  rule("errors.groupNameTaken", () => t("errors.groupNameTaken", "Another group has this name.")),
  rule("errors.groupNoOwners", () => t("errors.groupNoOwners", "A group can't make owners; choose another role.")),
  rule("errors.groupMaxProjects", (v) => t("errors.groupMaxProjects", "A group gives a role in at most {max} projects.", v)),
  rule("errors.projectMemberOnlyGroups", () => t("errors.projectMemberOnlyGroups", "Only their groups make them a member here; change the groups instead.")),
  rule("errors.groupManualNoExternalId", () => t("errors.groupManualNoExternalId", "A group made in Kaeso takes no identity provider id.")),
  rule("errors.builtinRolesFixed", () => t("errors.builtinRolesFixed", "Built-in roles can't be changed; create a custom role instead.")),
  rule("errors.roleHasHolders", (v) => t("errors.roleHasHolders", "{holders} members, service accounts, invites or groups hold this role; reassign first.", v)),
  rule("errors.roleIsSsoDefault", () => t("errors.roleIsSsoDefault", "This role is the default role of SSO sign-ins; choose another one first.")),
  rule("errors.grantExceedsOne", (v) => t("errors.grantExceedsOne", "You can't grant `{right}`: you don't hold it yourself.", v)),
  rule("errors.grantExceedsTwo", (v) => t("errors.grantExceedsTwo", "You can't grant `{right}` and 1 more right: you don't hold them yourself.", v)),
  rule("errors.grantExceedsMany", (v) => t("errors.grantExceedsMany", "You can't grant `{right}` and {more} more rights: you don't hold them yourself.", v)),
  rule("errors.rightNeeds", (v) => t("errors.rightNeeds", "`{right}` needs `{needs}`.", v)),
  rule("errors.rightNeedsRemoved", (v) => t("errors.rightNeedsRemoved", "`{right}` needs `{needs}`; remove `{right}` too.", v)),
  rule("errors.ownerOnlyRightAdded", (v) => t("errors.ownerOnlyRightAdded", "`{right}` is held only by owners; make the member an owner instead.", v)),
  rule("errors.ownerOnlyRightInRole", (v) => t("errors.ownerOnlyRightInRole", "`{right}` is held only by owners, so a role can't include it.", v)),
  rule("errors.roleHoldersNeed", (v) => t("errors.roleHoldersNeed", "`{right}` needs `{needs}` for {count} of this role's holders; keep it in the role.", v), {
    count: "number",
  }),
  rule("errors.roleHoldersLack", (v) => t("errors.roleHoldersLack", "`{right}` needs `{needs}`, removed from {count} of this role's holders; restore it.", v), {
    count: "number",
  }),
  rule("errors.notARight", (v) => t("errors.notARight", "`{value}` is not a right; see the rights catalogue.", v)),
  rule("errors.notAPreset", (v) => t("errors.notAPreset", "`{value}` is not a preset.", v)),
  rule("errors.issuerUrl", () => t("errors.issuerUrl", "`issuer` must be a URL.")),
  rule("errors.issuerHttps", () => t("errors.issuerHttps", "`issuer` must be an https URL.")),
  rule("errors.clientSecretRequired", () => t("errors.clientSecretRequired", "`client_secret` is required for a new connection.")),
  rule("errors.notADomain", (v) => t("errors.notADomain", "`{domain}` is not a domain.", v)),
  rule("errors.notADomainExample", (v) => t("errors.notADomainExample", "`{domain}` isn't a domain; use example.com or *.example.com.", v)),
  rule("errors.ssoNeedsDomain", () => t("errors.ssoNeedsDomain", "Name at least one email domain whose users sign in through this provider.")),
  rule("errors.ssoNoOwners", () => t("errors.ssoNoOwners", "SSO can't make owners; choose another role.")),
  rule("errors.domainTaken", (v) => t("errors.domainTaken", "The domain {domain} is verified by another organization.", v)),
  rule("errors.ssoPublicMail", (v) => t("errors.ssoPublicMail", "{domain} is a public mail domain; name your organization's own domains.", v)),
  rule("errors.ssoNoVerifiedDomain", () =>
    t("errors.ssoNoVerifiedDomain", "This organization's SSO has no verified email domain yet; ask an admin to verify one."),
  ),
  rule("errors.dnsUnreadable", () => t("errors.dnsUnreadable", "The domain's DNS records couldn't be read; try again shortly.")),
  rule("errors.ssoRequiredStopFirst", () => t("errors.ssoRequiredStopFirst", "SSO is required in this organization; stop requiring it first.")),
  rule("errors.setUpSsoFirst", () => t("errors.setUpSsoFirst", "Set up an SSO connection before requiring SSO.")),
  rule("errors.ssoOwnRedirectAlready", () => t("errors.ssoOwnRedirectAlready", "This connection already uses the organization's own redirect URL.")),
  rule("errors.ssoOwnersAddTrust", () => t("errors.ssoOwnersAddTrust", "Only owners can add a certificate or metadata address to a connected provider.")),
  rule("errors.ssoProtocol", () => t("errors.ssoProtocol", "`protocol` is `oidc` or `saml`.")),
  rule("errors.samlOnlyWithSaml", () => t("errors.samlOnlyWithSaml", "Send `saml` only with the protocol `saml`.")),
  rule("errors.samlRequired", () => t("errors.samlRequired", "`saml` is required for a SAML connection.")),
  rule("errors.samlNoOidcFields", () => t("errors.samlNoOidcFields", "A SAML connection takes no `issuer`, `client_id` or `client_secret`.")),
  rule("errors.samlMetadataOne", () => t("errors.samlMetadataOne", "Send either `metadata_url` or `metadata_xml`, not both.")),
  rule("errors.samlMetadataNeeded", () => t("errors.samlMetadataNeeded", "Send `metadata_url` or `metadata_xml` for a new SAML connection.")),
  rule("errors.samlMetadataHttps", () => t("errors.samlMetadataHttps", "`metadata_url` must be an https URL.")),
  rule("errors.samlMetadataUnusable", () => t("errors.samlMetadataUnusable", "The identity provider's SAML metadata can't be used.")),
  rule("errors.samlSignedRequests", () => t("errors.samlSignedRequests", "The identity provider wants signed sign-in requests, which Kaeso doesn't send.")),
  rule("errors.samlSignInHttps", () => t("errors.samlSignInHttps", "The identity provider's sign-in address must be an https URL.")),
  rule("errors.samlNameIdFormat", () => t("errors.samlNameIdFormat", "`name_id_format` is `email`, `persistent` or `unspecified`.")),
  rule("errors.samlAttributeLength", (v) => t("errors.samlAttributeLength", "`{field}` is at most 200 characters.", v)),
  rule("errors.keyLifetimeRange", () => t("errors.keyLifetimeRange", "Use 1 to 3650 days, or null for no limit.")),
  rule("errors.alreadyHasAccount", (v) => t("errors.alreadyHasAccount", "{email} already has an account.", v)),
  rule("errors.cannotDeactivateSelf", () => t("errors.cannotDeactivateSelf", "You cannot deactivate your own account here.")),
  rule("errors.cannotDeleteSelf", () => t("errors.cannotDeleteSelf", "You cannot delete your own account here.")),
  rule("errors.onlyActiveDeactivated", () => t("errors.onlyActiveDeactivated", "Only active users can be deactivated.")),
  rule("errors.onlyDeactivatedReactivated", () => t("errors.onlyDeactivatedReactivated", "Only deactivated users can be reactivated.")),
  rule("errors.onlyActiveInstanceAdmins", () => t("errors.onlyActiveInstanceAdmins", "Only active users can be instance admins.")),
  rule("errors.lastInstanceAdmin", () => t("errors.lastInstanceAdmin", "This is the last instance admin; make someone else an instance admin first.")),
  rule("errors.allowedDomainNeeded", () => t("errors.allowedDomainNeeded", "Add at least one allowed domain to use it.")),
  rule("errors.retentionRange", () => t("errors.retentionRange", "Retention must be 1 to 36,500 days.")),
  rule("errors.gracePeriodRange", () => t("errors.gracePeriodRange", "The grace period must be 1 to 90 days.")),
  rule("errors.contentNotLonger", () => t("errors.contentNotLonger", "Content cannot be kept longer than metadata.")),
  rule("errors.contentNeverLonger", () => t("errors.contentNeverLonger", "Content is never kept longer than metadata.")),
  rule("errors.defaultAboveMaximum", () => t("errors.defaultAboveMaximum", "A default retention cannot exceed its maximum.")),
  rule("errors.maxDomains", (v) => t("errors.maxDomains", "Allow at most {max} domains.", v)),
  rule("errors.nameRecipient", () => t("errors.nameRecipient", "Name a recipient.")),
  rule("errors.emailNotSent", () => t("errors.emailNotSent", "The email was not sent; check the mail settings and the gateway log.")),
  rule("errors.usageUnavailable", () => t("errors.usageUnavailable", "Usage is unavailable right now; try again shortly.")),
  rule("errors.jsonContentType", () => t("errors.jsonContentType", "Send the body as JSON with `Content-Type: application/json`.")),
  rule("errors.bodyNotJson", () => t("errors.bodyNotJson", "The body is not valid JSON.")),
  rule("errors.bodyTooLarge", () => t("errors.bodyTooLarge", "The request body is larger than this install allows.")),
  rule("errors.bodyUnreadable", () => t("errors.bodyUnreadable", "The body could not be read.")),
  rule("errors.bodyShape", () => t("errors.bodyShape", "The body does not have the shape this endpoint expects.")),
  rule("errors.queryForm", () => t("errors.queryForm", "The query string does not have the form this endpoint expects.")),
  rule("errors.pathForm", () => t("errors.pathForm", "The path does not have the form this endpoint expects.")),
  rule("errors.pathParamForm", (v) => t("errors.pathParamForm", "`{name}` in the path does not have the expected form.", v)),
  rule("errors.pathParamUtf8", (v) => t("errors.pathParamUtf8", "`{name}` in the path is not valid UTF-8.", v)),
  rule("errors.fieldRequired", (v) => t("errors.fieldRequired", "`{name}` is required.", v)),
  rule("errors.fieldUnknown", (v) => t("errors.fieldUnknown", "`{name}` is not a field of this request.", v)),
  rule("errors.fieldGivenTwice", (v) => t("errors.fieldGivenTwice", "`{name}` is given more than once.", v)),
  rule("errors.fieldWrongType", (v) => t("errors.fieldWrongType", "`{name}` has a value of the wrong type or form.", v)),
  rule("errors.model.embeddingsFormat", () =>
    t("errors.model.embeddingsFormat", "An embeddings model needs an embeddings `egress_dialect`, such as `openai_embeddings`."),
  ),
  rule("errors.fieldOneOf", (v) => t("errors.fieldOneOf", "`{name}` must be one of {values}.", v), { values: "codeChoice" }),
  rule("errors.fieldString", (v) => t("errors.fieldString", "`{name}` must be a string.", v)),
  rule("errors.fieldArray", (v) => t("errors.fieldArray", "`{name}` must be an array.", v)),
  rule("errors.fieldObject", (v) => t("errors.fieldObject", "`{name}` must be an object.", v)),
  rule("errors.fieldTrueOrFalse", (v) => t("errors.fieldTrueOrFalse", "`{name}` must be `true` or `false`.", v)),
  rule("errors.fieldWholeNumber", (v) => t("errors.fieldWholeNumber", "`{name}` must be a whole number.", v)),
  rule("errors.fieldOutOfRange", (v) => t("errors.fieldOutOfRange", "`{name}` is out of range.", v)),
  rule("errors.fieldInvalidId", (v) => t("errors.fieldInvalidId", "`{name}` is not a valid id.", v)),
  rule("errors.fieldIdPrefix", (v) => t("errors.fieldIdPrefix", "`{name}` must be an id starting with `{prefix}`.", v)),
  rule("errors.actorId", () => t("errors.actorId", "`actor` must be the id of a user, an API key or a platform key.")),
  rule("errors.fieldTime", (v) => t("errors.fieldTime", "`{name}` must be a time such as 2026-10-01T00:00:00Z.", v)),
  rule("errors.fieldNoNul", (v) => t("errors.fieldNoNul", "`{name}` must be text without a NUL character.", v)),
  rule("errors.fieldDate", (v) => t("errors.fieldDate", "`{name}` must be a date, YYYY-MM-DD.", v)),
  rule("errors.fieldFormat", (v) => t("errors.fieldFormat", "`{name}` must be a format, such as `openai_responses`.", v)),
  rule("errors.ids", (v) => t("errors.ids", "`{param}` must be 1 to 100 ids starting with `{prefix}`, separated by commas.", v)),
  rule("errors.fieldLength100", (v) => t("errors.fieldLength100", "`{name}` must be 1 to 100 characters.", v)),
  rule("errors.fieldPositive", (v) => t("errors.fieldPositive", "`{name}` must be positive.", v)),
  rule("errors.limitParamRange", (v) => t("errors.limitParamRange", "`limit` must be between 1 and {max}.", v)),
  rule("errors.afterNotCursor", () => t("errors.afterNotCursor", "`after` is not a cursor from a previous page.")),
  rule("errors.fromBeforeTo", () => t("errors.fromBeforeTo", "`from` must be before `to`.")),
  rule("errors.toAfterFrom", () => t("errors.toAfterFrom", "`to` must be after `from`.")),
  rule("errors.fromOnOrBeforeTo", () => t("errors.fromOnOrBeforeTo", "`from` must be on or before `to`.")),
  rule("errors.logsUnavailable", () => t("errors.logsUnavailable", "Request logs are unavailable right now; try again shortly.")),
  rule("errors.logsOff", () => t("errors.logsOff", "Request logs are off on this install.")),
  rule("errors.scoreRange", (v) => t("errors.scoreRange", "`{param}` must be a number from 0 to 1.", v)),
  rule("errors.scoreValue", () => t("errors.scoreValue", "`score` must be a number from 0 to 1, `true` or `false`.")),
  rule("errors.scoreName", (v) => t("errors.scoreName", "`{param}` must be 1 to 64 lowercase letters, digits, `.`, `_`, `:` or `-`.", v)),
  rule("errors.scoreComment", () => t("errors.scoreComment", "`comment` must be a string of at most 2000 characters.")),
  rule("errors.scoreUser", () => t("errors.scoreUser", "`user` must be a string of at most 256 characters.")),
  rule("errors.feedbackArchived", () => t("errors.feedbackArchived", "The project is archived; its requests cannot be scored.")),
  rule("errors.feedbackAuthor", () => t("errors.feedbackAuthor", "Scoring a request needs a member or a project key.")),
  rule("errors.modelApi.feedbackUnavailable", () => t("errors.modelApi.feedbackUnavailable", "Kaeso cannot record feedback right now. Try again shortly.")),
  rule("errors.modelApi.feedbackFields", () =>
    t("errors.modelApi.feedbackFields", "The feedback takes only `request_id`, `score`, `name`, `comment` and `user`."),
  ),
  rule("errors.modelApi.feedbackRequestId", () =>
    t("errors.modelApi.feedbackRequestId", "`request_id` must be a request id, `req_…`, from a reply's `kaeso-request-id` header."),
  ),
  rule("errors.modelApi.feedbackNotYet", (v) =>
    t("errors.modelApi.feedbackNotYet", "Request `{id}` isn't in the request log of this key's project yet; send the score once its reply has ended.", v),
  ),
  rule("errors.modelApi.feedbackNoRequest", (v) => t("errors.modelApi.feedbackNoRequest", "Request `{id}` isn't in the request log of this key's project.", v)),
  rule("errors.modelApi.feedbackLogsOff", () => t("errors.modelApi.feedbackLogsOff", "Request logs are off on this install, so there is no request to score.")),
  rule("errors.prompt.noMessages", () => t("errors.prompt.noMessages", "A version needs at least one message.")),
  rule("errors.prompt.tooManyMessages", () => t("errors.prompt.tooManyMessages", "A version holds at most 64 messages.")),
  rule("errors.prompt.emptyMessage", () => t("errors.prompt.emptyMessage", "A message needs some text.")),
  rule("errors.prompt.systemFirst", () => t("errors.prompt.systemFirst", "System messages come before the first user or assistant message.")),
  rule("errors.prompt.tooMuchText", () => t("errors.prompt.tooMuchText", "A version's messages hold at most 128 KiB of text.")),
  rule("errors.prompt.tooManyVariables", () => t("errors.prompt.tooManyVariables", "A version uses at most 64 variables.")),
  rule("errors.prompt.unusedVariable", () => t("errors.prompt.unusedVariable", "No message uses this variable; add it to a message or leave it out.")),
  rule("errors.prompt.variableTwice", () => t("errors.prompt.variableTwice", "Each variable is listed once.")),
  rule("errors.prompt.defaultTooLong", () => t("errors.prompt.defaultTooLong", "A default holds at most 64 KiB.")),
  rule("errors.prompt.model", () => t("errors.prompt.model", "Name a model of up to 200 characters.")),
  rule("errors.prompt.temperature", () => t("errors.prompt.temperature", "`temperature` is a number from 0 to 2.")),
  rule("errors.prompt.topP", () => t("errors.prompt.topP", "`top_p` is a number above 0 and at most 1.")),
  rule("errors.prompt.maxOutputTokens", () => t("errors.prompt.maxOutputTokens", "`max_output_tokens` is at least 1.")),
  rule("errors.prompt.reasoningEffort", () => t("errors.prompt.reasoningEffort", "`reasoning_effort` is none, minimal, low, medium, high, xhigh or max.")),
  rule("errors.prompt.archived", () => t("errors.prompt.archived", "The prompt is archived and can't change.")),
  rule("errors.prompt.tooManyVersions", () => t("errors.prompt.tooManyVersions", "A prompt holds at most 1,000 versions; add a new prompt.")),
  rule("errors.prompt.tooManyLabels", () => t("errors.prompt.tooManyLabels", "A prompt has at most 20 labels; remove one first.")),
  rule("errors.prompt.textTooLong", (v) => t("errors.prompt.textTooLong", "`{param}` holds at most {max} characters.", v)),
  rule("errors.prompt.latestReserved", () => t("errors.prompt.latestReserved", "`latest` always means the newest version; choose another label.")),
  rule("errors.prompt.label", () => t("errors.prompt.label", "A label uses lowercase letters, digits and single hyphens, up to 36 characters.")),
  rule("errors.prompt.name", () => t("errors.prompt.name", "A name uses lowercase letters, digits and single hyphens, up to 64 characters.")),
  rule("errors.prompt.tooMany", () => t("errors.prompt.tooMany", "A project holds at most 500 prompts; archive one first.")),
  rule("errors.prompt.nameTaken", () => t("errors.prompt.nameTaken", "Another prompt of this project has this name.")),
  rule("errors.prompt.noSuchVersion", () => t("errors.prompt.noSuchVersion", "The prompt has no such version.")),
  rule("errors.prompt.rfc3339", (v) => t("errors.prompt.rfc3339", "`{param}` must be an RFC 3339 time.", v)),
  rule("errors.prompt.usageRange", () => t("errors.prompt.usageRange", "`from` must come before `to`, at most 400 days earlier.")),
  rule("errors.prompt.versionNeedsPrompt", () => t("errors.prompt.versionNeedsPrompt", "`prompt_version` goes with `prompt`; name the prompt too.")),
  rule("errors.prompt.versionFromOne", () => t("errors.prompt.versionFromOne", "`prompt_version` is a version number from 1.")),
  rule("errors.modelApi.promptHeaderAscii", (v) =>
    t("errors.modelApi.promptHeaderAscii", "The header `{name}` holds only ASCII; write other characters as `\\u` escapes.", v),
  ),
  rule("errors.modelApi.promptVariablesObject", (v) => t("errors.modelApi.promptVariablesObject", "`{param}` must be a JSON object of strings.", v)),
  rule("errors.modelApi.promptVariableString", (v) => t("errors.modelApi.promptVariableString", "The variable `{name}` needs a string value.", v)),
  rule("errors.modelApi.promptValueTooLong", (v) => t("errors.modelApi.promptValueTooLong", "The value of `{name}` is longer than 64 KiB.", v)),
  rule("errors.modelApi.promptVariablesAlone", () =>
    t("errors.modelApi.promptVariablesAlone", "`kaeso-prompt-variables` goes with `kaeso-prompt`; name the prompt too."),
  ),
  rule("errors.modelApi.promptHeader", () => t("errors.modelApi.promptHeader", "Name a prompt in `kaeso-prompt` as `name`, `name@3` or `name@label`.")),
  rule("errors.modelApi.promptKind", () => t("errors.modelApi.promptKind", "Prompts fill in requests that generate text; leave out `kaeso-prompt`.")),
  rule("errors.modelApi.promptTwice", () => t("errors.modelApi.promptTwice", "Name the prompt in `prompt` or in `kaeso-prompt`, not both.")),
  rule("errors.modelApi.promptUnknown", (v) => t("errors.modelApi.promptUnknown", "No prompt of this project is named `{name}`.", v)),
  rule("errors.modelApi.promptVersion", () => t("errors.modelApi.promptVersion", "`prompt.version` is a version number or a label.")),
  rule("errors.modelApi.promptsUnavailable", () => t("errors.modelApi.promptsUnavailable", "Kaeso can't read its prompts right now; try again shortly.")),
  rule("errors.modelApi.promptNoVersions", (v) => t("errors.modelApi.promptNoVersions", "The prompt `{name}` has no versions yet.", v)),
  rule("errors.modelApi.promptNoProduction", (v) =>
    t("errors.modelApi.promptNoProduction", "No version of `{name}` is labelled `production`; name a version or a label.", v),
  ),
  rule("errors.modelApi.promptNoLabel", (v) => t("errors.modelApi.promptNoLabel", "No version of `{name}` is labelled `{label}`.", v)),
  rule("errors.modelApi.promptNoVersion", (v) => t("errors.modelApi.promptNoVersion", "The prompt `{name}` has no such version.", v)),
  rule("errors.modelApi.promptValueMissing", (v) => t("errors.modelApi.promptValueMissing", "The variable `{name}` of `{prompt}` needs a value.", v)),
  rule("errors.modelApi.promptNoVariable", (v) => t("errors.modelApi.promptNoVariable", "The prompt `{prompt}` has no variable `{name}`.", v)),
  rule("errors.dataset.tooMany", () => t("errors.dataset.tooMany", "A project holds at most 100 datasets; archive one first.")),
  rule("errors.dataset.archived", () => t("errors.dataset.archived", "The dataset is archived and can't change.")),
  rule("errors.dataset.inputObject", () => t("errors.dataset.inputObject", "`input` is a Chat Completions request body: a JSON object with `messages`.")),
  rule("errors.dataset.inputModel", () => t("errors.dataset.inputModel", "Leave `model` out of `input`; each candidate of an eval names its own.")),
  rule("errors.dataset.noMessages", () => t("errors.dataset.noMessages", "`input` needs a user or assistant message.")),
  rule("errors.dataset.inputUnreadable", () =>
    t("errors.dataset.inputUnreadable", "Kaeso can't read this as a Chat Completions request; check the field it names."),
  ),
  rule("errors.dataset.variables", () => t("errors.dataset.variables", "`variables` is a JSON object of strings, up to 64 of them.")),
  rule("errors.dataset.metadata", () => t("errors.dataset.metadata", "`metadata` is a JSON object of up to 32 keys.")),
  rule("errors.dataset.itemTooLarge", () => t("errors.dataset.itemTooLarge", "An item holds at most 256 KiB, its request and what it expects together.")),
  rule("errors.dataset.tooManyItems", () => t("errors.dataset.tooManyItems", "A dataset holds at most 10,000 items; start another dataset.")),
  rule("errors.dataset.uploadTooLarge", () => t("errors.dataset.uploadTooLarge", "An upload holds at most 32 MiB; split the file.")),
  rule("errors.dataset.uploadUtf8", () => t("errors.dataset.uploadUtf8", "The upload is JSON Lines in UTF-8.")),
  rule("errors.dataset.uploadLine", () =>
    t("errors.dataset.uploadLine", "Each line is a JSON object with `input`, and maybe `expected`, `variables` and `metadata`."),
  ),
  rule("errors.dataset.uploadEmpty", () => t("errors.dataset.uploadEmpty", "The upload holds no items.")),
  rule("errors.dataset.requestIds", () => t("errors.dataset.requestIds", "`request_ids` names 1 to 1,000 requests.")),
  rule("errors.eval.datasetInUse", () => t("errors.eval.datasetInUse", "An eval runs on this dataset; wait for it to end or cancel it.")),
  rule("errors.eval.candidates", () => t("errors.eval.candidates", "An eval compares 1 to 8 candidates.")),
  rule("errors.eval.scorers", () => t("errors.eval.scorers", "An eval has at most 16 scorers.")),
  rule("errors.eval.unknownModel", () => t("errors.eval.unknownModel", "The project's catalogue holds no model of this name.")),
  rule("errors.eval.candidateModel", () => t("errors.eval.candidateModel", "Name the candidate's model, up to 200 characters.")),
  rule("errors.eval.unknownPrompt", () => t("errors.eval.unknownPrompt", "The project's library holds no prompt of this name.")),
  rule("errors.eval.promptVersion", () => t("errors.eval.promptVersion", "The prompt has no such version; name one, or label one production.")),
  rule("errors.eval.scorer", () => t("errors.eval.scorer", "A scorer is an object with a `type` Kaeso knows and that type's fields.")),
  rule("errors.eval.noDataset", () => t("errors.eval.noDataset", "The project holds no such dataset.")),
  rule("errors.eval.datasetArchived", () => t("errors.eval.datasetArchived", "The dataset is archived; evals run on active datasets.")),
  rule("errors.eval.datasetEmpty", () => t("errors.eval.datasetEmpty", "The dataset holds no items; add some first.")),
  rule("errors.eval.caller", () => t("errors.eval.caller", "Evals run as a member or a service account; use their session or key.")),
  rule("errors.eval.concurrency", () => t("errors.eval.concurrency", "`concurrency` is from 1 to 16.")),
  rule("errors.eval.ended", () => t("errors.eval.ended", "The eval has ended already.")),
  rule("errors.eval.threshold", () => t("errors.eval.threshold", "A threshold is a number from 0 to 1.")),
  rule("errors.eval.text", () => t("errors.eval.text", "`text` holds 1 to 1,000 characters.")),
  rule("errors.eval.patternLength", () => t("errors.eval.patternLength", "A pattern holds 1 to 1,000 characters.")),
  rule("errors.eval.pattern", () => t("errors.eval.pattern", "Kaeso can't read this pattern as a regular expression.")),
  rule("errors.eval.schemaSize", () => t("errors.eval.schemaSize", "A schema holds at most 64 KiB.")),
  rule("errors.eval.schema", () => t("errors.eval.schema", "Kaeso can't read this as a JSON Schema; references to other documents aren't followed.")),
  rule("errors.eval.judgeModel", () => t("errors.eval.judgeModel", "Name the model that judges, up to 200 characters.")),
  rule("errors.eval.rubric", () => t("errors.eval.rubric", "A rubric holds 1 to 4,000 characters.")),
  rule("errors.eval.nothingExpected", () => t("errors.eval.nothingExpected", "The item expects nothing to compare with.")),
  rule("errors.eval.notPattern", () => t("errors.eval.notPattern", "The pattern isn't a regular expression.")),
  rule("errors.eval.notSchema", () => t("errors.eval.notSchema", "The schema isn't a JSON Schema.")),
  rule("errors.eval.notJson", () => t("errors.eval.notJson", "The reply isn't JSON.")),
  rule("errors.eval.schemaMismatch", () => t("errors.eval.schemaMismatch", "The reply doesn't match the schema.")),
  rule("errors.eval.schemaMismatchAt", (v) => t("errors.eval.schemaMismatchAt", "The reply doesn't match the schema at `{at}`.", v)),
  rule("errors.eval.itemRemoved", () => t("errors.eval.itemRemoved", "The item was removed from the dataset.")),
  rule("errors.eval.cancelledInFlight", () => t("errors.eval.cancelledInFlight", "The eval was cancelled before this call ended.")),
  rule("errors.eval.keyRevoked", () => t("errors.eval.keyRevoked", "The key this eval was started with can no longer call models.")),
  rule("errors.eval.notReply", () => t("errors.eval.notReply", "The reply wasn't a Chat Completions reply Kaeso can read.")),
  rule("errors.eval.judgeNoScore", () => t("errors.eval.judgeNoScore", "The judge's answer wasn't a score.")),
  rule("errors.eval.cantScore", () => t("errors.eval.cantScore", "This scorer can't score.")),

  rule("errors.daysRangeInstall", (v) => t("errors.daysRangeInstall", "Must be 1 to {max} days on this install.", v)),
  rule("errors.orgContentLoggingOff", () => t("errors.orgContentLoggingOff", "The org has content logging off; a project cannot switch it on.")),
  rule("errors.orgKeepMediaOff", () => t("errors.orgKeepMediaOff", "The org doesn't keep media; a project cannot switch it on.")),
  rule("errors.orgResponseCacheOff", () => t("errors.orgResponseCacheOff", "The organization has the response cache off; a project cannot turn it on.")),
  rule("errors.responseCacheOffOnInstall", () => t("errors.responseCacheOffOnInstall", "The response cache is off on this install.")),
  rule("errors.storedResponsesOffInOrg", () =>
    t("errors.storedResponsesOffInOrg", "The organization doesn't allow stored responses; a project can't turn them on."),
  ),
  rule("errors.usageCostArchived", () => t("errors.usageCostArchived", "The project is archived; its cost in replies cannot change.")),
  rule("errors.searchCapArchived", () => t("errors.searchCapArchived", "The project is archived; its search cap cannot change.")),
  rule("errors.searchCapRange", () => t("errors.searchCapRange", "`searches` is 0 to 50.")),
  rule("errors.storedResponsesArchived", () => t("errors.storedResponsesArchived", "The project is archived; its stored responses setting cannot change.")),
  rule("errors.projectArchivedResponseCache", () => t("errors.projectArchivedResponseCache", "The project is archived; its response cache cannot change.")),
  rule("errors.responseCacheTtlRange", () => t("errors.responseCacheTtlRange", "Must be 60 to 604800 seconds (1 minute to 7 days).")),
  rule("errors.noProjectInOrg", () => t("errors.noProjectInOrg", "No such project in this org.")),
  rule("errors.sourceValues", () => t("errors.sourceValues", "`source` must be `api`, `playground`, `eval`, `observed` or `route`.")),
  rule("errors.exportFormat", () => t("errors.exportFormat", "Use `jsonl` or `csv`.")),
  rule("errors.csvMetadataOnly", () => t("errors.csvMetadataOnly", "CSV exports carry metadata only.")),
  rule("errors.exportContentRight", () => t("errors.exportContentRight", "Exporting content needs the right `logs.content.view`.")),
  rule("errors.usageGroupValues", () => t("errors.usageGroupValues", "Use `project`, `billed_to` or what a project's usage groups by, such as `day`.")),
  rule("errors.usageGroupValuesProject", () =>
    t("errors.usageGroupValuesProject", "Use a grouping the usage API lists, such as `day`, `model`, `key` or `source`."),
  ),
  rule("errors.logKeyFilter", () => t("errors.logKeyFilter", "`key` must be an API key's id or `source:` and a source's id.")),
  rule("errors.usageFilterKey", (v) => t("errors.usageFilterKey", "`{name}` must be a `key` that grouping by `{name}` returns.", v)),
  rule("errors.usageByDayRange", () => t("errors.usageByDayRange", "By day, `from` and `to` are at most 400 days apart; use `week` or `month`.")),
  rule("errors.usageSplitBy", () => t("errors.usageSplitBy", "`by` splits by something other than time, such as `model`; `step` sets the time.")),
  rule("errors.usageSplitThen", () => t("errors.usageSplitThen", "`then` splits by something other than `by` and time.")),
  rule("errors.usageSplitLogRange", () => t("errors.usageSplitLogRange", "From the request log, a split covers at most 90 days.")),
  rule("errors.usageSplitStep", () => t("errors.usageSplitStep", "Use `hour`, `day`, `week` or `month`.")),
  rule("errors.usageSplitHourRange", () => t("errors.usageSplitHourRange", "By hour, a split covers at most 7 days; use `day`.")),
  rule("errors.usageHoursKept", () => t("errors.usageHoursKept", "Hours are kept for 95 days; use `day`.")),
  rule("errors.usageSplitWeekRange", () => t("errors.usageSplitWeekRange", "By week, a split covers at most 2000 weeks; use `month`.")),
  rule("errors.usageSplitTooLong", () => t("errors.usageSplitTooLong", "`from` is too long ago for a split.")),
  rule("errors.usageHoursGroups", () => t("errors.usageHoursGroups", "Hours don't tell `route` and `billed_to` apart; use `day`.")),
  rule("errors.usageTopByCost", () => t("errors.usageTopByCost", "`top_by=cost` needs the right to see costs.")),
  rule("errors.usageTopBy", () => t("errors.usageTopBy", "Use `requests`, `tokens`, `errors` or `cost`.")),
  rule("errors.timelineStepValues", () => t("errors.timelineStepValues", "Use `minute` or `hour`.")),
  rule("errors.logEndpoint", () => t("errors.logEndpoint", "`endpoint` must be an endpoint, such as `responses`.")),
  rule("errors.logMinCost", () => t("errors.logMinCost", "`min_cost` must be an amount, such as `0.5`.")),
  rule("errors.logErrorMessage", () => t("errors.logErrorMessage", "`error_message` must be 1 to 200 characters.")),
  rule("errors.limitOneToFifty", () => t("errors.limitOneToFifty", "`limit` must be 1 to 50.")),
  rule("errors.logTag", () => t("errors.logTag", "`tag` must be 1 to 64 lowercase letters, digits, `.`, `_`, `:` or `-`.")),
  rule("errors.logClientId", (v) => t("errors.logClientId", "`{field}` must be 1 to 128 printable ASCII characters.", v)),
  rule("errors.logClientRequestClass", () =>
    t("errors.logClientRequestClass", "`client_request_class` must be 1 to 32 lowercase letters, digits, `_` or `-`."),
  ),
  rule("errors.logRepository", () => t("errors.logRepository", "`repository` must be a host and path such as `git.example.com/acme/shop`.")),
  rule("errors.logBranch", () => t("errors.logBranch", "`branch` must be 1 to 200 characters without line breaks or `:`.")),
  rule("errors.sessionsByValues", () => t("errors.sessionsByValues", "Use `session`, `prompt` or `agent`.")),
  rule("errors.sessionsSortValues", () => t("errors.sessionsSortValues", "Use `recent`, `started` or `cost`.")),
  rule("errors.timelineGroupValues", () => t("errors.timelineGroupValues", "Group by `project` or a field of the request log, such as `model` or `status`.")),
  rule("errors.timelineGroupValuesProject", () =>
    t("errors.timelineGroupValuesProject", "Group by a field of the request log, such as `model`, `status` or `response_cache`."),
  ),
  rule("errors.logClient", () => t("errors.logClient", "`client` must be a client app, such as `codex` or `other`.")),
  rule("errors.kpmrSyncOff", () => t("errors.kpmrSyncOff", "Model data sync is off on this install; set `KAESO_KPMR_SYNC=true` to use it.")),
  rule("errors.kpmrSyncFailed", () => t("errors.kpmrSyncFailed", "Kaeso could not fetch the model data; the System page says why.")),
  rule("errors.timelineMinuteRange", () => t("errors.timelineMinuteRange", "By minute, `from` and `to` are at most 2 days apart; use `hour`.")),
  rule("errors.timelineHourRange", () => t("errors.timelineHourRange", "By hour, `from` and `to` are at most 62 days apart; use the daily usage.")),
  rule("errors.projectArchived", () => t("errors.projectArchived", "The project is archived and cannot be changed.")),
  rule("errors.projectArchivedKeys", () => t("errors.projectArchivedKeys", "The project is archived; its keys cannot change.")),
  rule("errors.projectArchivedModels", () => t("errors.projectArchivedModels", "The project is archived; its models cannot change.")),
  rule("errors.projectArchivedCalls", () => t("errors.projectArchivedCalls", "The project is archived; its models cannot be called.")),
  rule("errors.orgMaxDays", (v) => t("errors.orgMaxDays", "The organization allows at most {max} days.", v)),
  rule("errors.onlyActiveMembersJoin", () => t("errors.onlyActiveMembersJoin", "Only active members of the organization can join its projects.")),
  rule("errors.alreadyProjectMember", () => t("errors.alreadyProjectMember", "The user is already a member of this project.")),
  rule("errors.notProjectMember", () => t("errors.notProjectMember", "This user is not a member of the project.")),
  rule("errors.serviceAccountArchived", () => t("errors.serviceAccountArchived", "The service account is archived.")),
  rule("errors.serviceAccountAlreadyArchived", () => t("errors.serviceAccountAlreadyArchived", "The service account is already archived.")),
  rule("errors.sourceArchived", () => t("errors.sourceArchived", "The source is archived.")),
  rule("errors.sourceMemberOrServiceAccount", () => t("errors.sourceMemberOrServiceAccount", "Choose a member or a service account, not both.")),
  rule("errors.sourceNoServiceAccount", () => t("errors.sourceNoServiceAccount", "No active service account of this project has that id.")),
  rule("errors.sourceNoMember", () => t("errors.sourceNoMember", "No member who can see this project has that id.")),
  rule("errors.sourceNobody", () => t("errors.sourceNobody", "Choose the member or service account the source counts for.")),
  rule("errors.serviceAccountKeysPath", (v) => t("errors.serviceAccountKeysPath", "Service accounts get keys through service-accounts/{account}/keys.", v)),
  rule("errors.keyArchived", () => t("errors.keyArchived", "The key is archived and cannot change.")),
  rule("errors.keyChangedMeanwhile", () => t("errors.keyChangedMeanwhile", "The key changed meanwhile; reload and try again.")),
  rule("errors.keyRotatedAlready", () => t("errors.keyRotatedAlready", "This key was rotated already; rotate the key that replaced it.")),
  rule("errors.keyRotateDisabled", () => t("errors.keyRotateDisabled", "This key is disabled; enable it before you rotate it.")),
  rule("errors.onlyOwnerRotates", () => t("errors.onlyOwnerRotates", "Only a key's owner can rotate it; the new key acts with the owner's rights.")),
  rule("errors.serviceAccountKeyRotatePath", (v) =>
    t("errors.serviceAccountKeyRotatePath", "Rotate a service account's key through service-accounts/{account}/keys/{key}/rotate.", v),
  ),
  rule("errors.platformAccessRight", () =>
    t("errors.platformAccessRight", "Giving a key platform access needs the right `keys.platform_access.grant` in this project."),
  ),
  rule("errors.ownKeysRight", () => t("errors.ownKeysRight", "You need the right `keys.own.manage` in this key's project to change it.")),
  rule("errors.noPlatformKeyToChange", () => t("errors.noPlatformKeyToChange", "No such platform key that can change.")),
  rule("errors.expiryBoth", () => t("errors.expiryBoth", "Send either `expires_in_days` or `expires_on`, not both.")),
  rule("errors.expiryChoice", () => t("errors.expiryChoice", "Choose an expiry of 1, 7, 30 or 90 days, a date, or never.")),
  rule("errors.graceChoice", () => t("errors.graceChoice", "Choose a grace period of 0, 1, 24 or 168 hours.")),
  rule("errors.expiryPast", () => t("errors.expiryPast", "The expiry date must be in the future.")),
  rule("errors.keyMaxDays", (v) => t("errors.keyMaxDays", "Keys in this project may live at most {days} days.", v)),
  rule("errors.keyNeverNotAllowed", (v) => t("errors.keyNeverNotAllowed", "Keys in this project must expire within {days} days; “never” is not allowed.", v)),
  rule("errors.networksTooMany", () => t("errors.networksTooMany", "`allowed_networks` takes at most 50 networks.")),
  rule("errors.networksForm", () => t("errors.networksForm", "Every entry of `allowed_networks` must be a network such as `203.0.113.0/24`.")),
  rule("errors.networkOutsideOrg", (v) => t("errors.networkOutsideOrg", "`{network}` is outside the organization's allowed networks.", v)),
  rule("errors.networkOutsideProject", (v) => t("errors.networkOutsideProject", "`{network}` is outside the project's allowed networks.", v)),
  rule("errors.keyNotAllowedFrom", (v) => t("errors.keyNotAllowedFrom", "This API key is not allowed from `{address}`; ask an admin to add it.", v)),
  rule("errors.keyNotAllowedFromUnknown", () => t("errors.keyNotAllowedFromUnknown", "This API key is not allowed from an address Kaeso cannot read.")),
  rule("errors.agentNotAllowedFrom", (v) => t("errors.agentNotAllowedFrom", "This agent is not allowed from `{address}` here; ask an admin to add it.", v)),
  rule("errors.agentNotAllowedFromUnknown", () => t("errors.agentNotAllowedFromUnknown", "This agent is not allowed from an address Kaeso cannot read.")),
  rule("errors.signInNotAllowedFrom", (v) => t("errors.signInNotAllowedFrom", "This sign-in is not allowed from `{address}`; ask an admin to add it.", v)),
  rule("errors.signInNotAllowedFromUnknown", () => t("errors.signInNotAllowedFromUnknown", "This sign-in is not allowed from an address Kaeso cannot read.")),
  rule("errors.notActiveProject", (v) => t("errors.notActiveProject", "`{project}` is not an active project of this organization.", v)),
  rule("errors.secretLength", (v) => t("errors.secretLength", "The secret must be {min} to {max} characters.", v)),
  rule("errors.secretCharacters", () => t("errors.secretCharacters", "The secret must not contain spaces or control characters.")),
  rule("errors.providerIdForm", () => t("errors.providerIdForm", "`provider` must be a provider id, such as `openai`.")),
  rule("errors.providerUnknown", () => t("errors.providerUnknown", "This organization has no such provider; choose one under Providers.")),
  rule("errors.agentRequest.forPortal", () => t("errors.agentRequest.forPortal", "This sign-in is for a project's MCP portal; reload the page.")),
  rule("errors.agentRequest.forAgent", () => t("errors.agentRequest.forAgent", "This sign-in is for an agent, not a project's MCP portal; reload the page.")),
  rule("errors.toolCalls.status", () => t("errors.toolCalls.status", "`status` must be `ok`, `error` or `refused`.")),
  rule("errors.limits.toolCallRateScope", () => t("errors.limits.toolCallRateScope", "A tool call rate counts every tool; name no models or providers.")),
  rule("errors.limits.modelOrModels", () => t("errors.limits.modelOrModels", "Send `model` or `models`, not both.")),
  rule("errors.limits.noSuchProvider", (v) => t("errors.limits.noSuchProvider", "No provider `{id}` in this organization.", v)),
  rule("errors.limits.scopeSize", () => t("errors.limits.scopeSize", "A limit names at most 100 models and providers.")),
  rule("errors.limits.notNamedModel", (v) => t("errors.limits.notNamedModel", "`{model}` is not a model as `provider/model`, such as `openai/gpt-5.4`.", v)),
  rule("errors.limits.noActiveProject", (v) => t("errors.limits.noActiveProject", "No active project `{id}` in this organization.", v)),
  rule("errors.limits.noGroup", (v) => t("errors.limits.noGroup", "No group `{id}` in this organization.", v)),
  rule("errors.limits.eachMemberNeedsGroup", () =>
    t("errors.limits.eachMemberNeedsGroup", "`each_member` takes a `group`; a member's own limit goes on a project."),
  ),
  rule("errors.limits.groupWithinOrg", (v) =>
    t("errors.limits.groupWithinOrg", "The organization's limit allows less ({amount}); keep this one within it.", v),
  ),
  rule("errors.limits.orgModelsNamed", () =>
    t("errors.limits.orgModelsNamed", "An organization's limit names models as `provider/model`, such as `openai/gpt-5.4`."),
  ),
  rule("errors.limits.projectModelsById", () =>
    t("errors.limits.projectModelsById", "A project's limit names models by their catalogue id, such as `model_…`."),
  ),
  rule("errors.limits.onlyOrgProjects", () => t("errors.limits.onlyOrgProjects", "Only an organization's limit names projects.")),
  rule("errors.notFound.toolCall", () => t("errors.notFound.toolCall", "No such tool call, or you cannot see it.")),
  rule("errors.notFound.mcpServer", () => t("errors.notFound.mcpServer", "No such MCP server, or you cannot see it.")),
  rule("errors.notFound.tool", () => t("errors.notFound.tool", "No such tool, or you cannot see it.")),
  rule("errors.notFound.portalClient", () => t("errors.notFound.portalClient", "No such portal client, or you cannot see it.")),
  rule("errors.notFound.principal", () => t("errors.notFound.principal", "No such member, service account or key, or you cannot see it.")),
  rule("errors.stale.mcpServer", () => t("errors.stale.mcpServer", "This MCP server was changed since you loaded it; reload it and try again.")),
  rule("errors.tools.archived", () => t("errors.tools.archived", "The project is archived; its tools cannot change.")),
  rule("errors.tools.notOrgServer", (v) => t("errors.tools.notOrgServer", "`{server}` is not an MCP server of this organization.", v)),
  rule("errors.tools.notProjectTool", (v) => t("errors.tools.notProjectTool", "`{tool}` is not a tool of the project's MCP servers.", v)),
  rule("errors.tools.allOrList", () => t("errors.tools.allOrList", "Send either `all: true` or a `tools` list.")),
  rule("errors.tools.notMemberTool", (v) => t("errors.tools.notMemberTool", "`{tool}` is not among the tools the key's member may call.", v)),
  rule("errors.mcp.changePolicy", () => t("errors.mcp.changePolicy", "Leave out `change_policy`, or make it agree with `auto_approve_tool_changes`.")),
  rule("errors.mcp.urlLength", () => t("errors.mcp.urlLength", "`url` must be a URL of at most 2048 characters.")),
  rule("errors.mcp.urlScheme", () => t("errors.mcp.urlScheme", "`url` must start with `https://`, or `http://` for an allowed network.")),
  rule("errors.mcp.urlHost", () => t("errors.mcp.urlHost", "`url` must be a full URL with a host, such as `https://mcp.example.com/mcp`.")),
  rule("errors.mcp.urlCredentials", () => t("errors.mcp.urlCredentials", "`url` can't hold a user name or password; use a secret header instead.")),
  rule("errors.mcp.urlFragment", () => t("errors.mcp.urlFragment", "`url` can't have a fragment.")),
  rule("errors.mcp.urlHttpPublic", () => t("errors.mcp.urlHttpPublic", "`url` uses `http` for a public address; use `https`.")),
  rule("errors.ownAddress.instead", (v) => t("errors.ownAddress.instead", "`{host}` is Kaeso's own container; enter `{address}` instead.", v)),
  rule("errors.ownAddress.allowFirst", (v) =>
    t("errors.ownAddress.allowFirst", "Let Kaeso reach this computer's servers with `{command}`, then enter `{address}`.", v),
  ),
  rule("errors.ownAddress.allowAndRetry", (v) =>
    t("errors.ownAddress.allowAndRetry", "Let Kaeso reach this computer's servers with `{command}`, then try again.", v),
  ),
  rule("errors.ownAddress.itself", (v) => t("errors.ownAddress.itself", "`{host}` is Kaeso itself; enter an address that is public or in `{setting}`.", v)),
  rule("errors.ownAddress.notAllowed", (v) => t("errors.ownAddress.notAllowed", "`{host}` isn't allowed; whoever runs Kaeso can allow it in `{setting}`.", v)),
  rule("errors.mcp.urlRefused", () => t("errors.mcp.urlRefused", "`url` points to an address this install does not allow.")),
  rule("errors.mcp.handleForm", () => t("errors.mcp.handleForm", "`handle` must be 1 to 24 lowercase letters, digits and hyphens.")),
  rule("errors.mcp.handleTaken", (v) => t("errors.mcp.handleTaken", "This organization already has an MCP server `{handle}`.", v)),
  rule("errors.mcp.headerName", () => t("errors.mcp.headerName", "`header.name` must be a header name, such as `Authorization`.")),
  rule("errors.mcp.headerReserved", () => t("errors.mcp.headerReserved", "Kaeso sets this header itself; choose another one.")),
  rule("errors.mcp.headerValue", () => t("errors.mcp.headerValue", "`header.value` must be printable ASCII without line breaks.")),
  rule("errors.mcp.notOrgProject", (v) => t("errors.mcp.notOrgProject", "`{project}` is not a project of this organization.", v)),
  rule("errors.webhook.urlShape", () => t("errors.webhook.urlShape", "`url` must be a full URL with a host, without a user or a fragment.")),
  rule("errors.webhook.kindUnknown", (v) => t("errors.webhook.kindUnknown", "`{kind}` is no notice a webhook can receive.", v)),
  rule("errors.webhook.noKinds", () => t("errors.webhook.noKinds", "Choose at least one notice for the webhook to receive.")),
  rule("errors.webhook.tooMany", () => t("errors.webhook.tooMany", "An organization has at most 10 webhooks; delete one first.")),
  rule("errors.webhook.offForTest", () => t("errors.webhook.offForTest", "The webhook is off; turn it on to send it a test event.")),
  rule("errors.mcp.noAccounts", () => t("errors.mcp.noAccounts", "A server without sign-in has no accounts; use `shared`.")),
  rule("errors.mcp.oauthOnly", () => t("errors.mcp.oauthOnly", "`oauth_client` and `scopes` are only for `oauth` servers.")),
  rule("errors.mcp.scopes", () => t("errors.mcp.scopes", "`scopes` takes at most 30 scopes without spaces or quotes.")),
  rule("errors.mcp.clientId", () => t("errors.mcp.clientId", "`client_id` must be 1 to 2048 characters.")),
  rule("errors.mcp.perPerson", () => t("errors.mcp.perPerson", "Each person connects their own account under Settings › Account › Connections.")),
  rule("errors.mcp.personSignsIn", () => t("errors.mcp.personSignsIn", "A person signs in to an MCP server; start it from a console session.")),
  rule("errors.tools.personCalls", () => t("errors.tools.personCalls", "Only a person calls tools; use a session or a member's key.")),
  rule("errors.tools.unavailable", () => t("errors.tools.unavailable", "Kaeso can't load this project's tools right now; try again shortly.")),
  rule("errors.notifications.invalidLink", () =>
    t("errors.notifications.invalidLink", "This unsubscribe link is invalid; choose emails under Settings › Account › Notifications."),
  ),
  rule("errors.notifications.unknownKind", (v) => t("errors.notifications.unknownKind", "`{kind}` is not an email kind.", v)),
  rule("errors.notifications.securityAlways", () => t("errors.notifications.securityAlways", "Security emails are always sent; they have no setting.")),
  rule("errors.notifications.scheduledOnOff", (v) => t("errors.notifications.scheduledOnOff", "`{kind}` goes out on a schedule; choose `now` or `off`.", v)),
  rule("errors.mcp.headerOrOauth", () => t("errors.mcp.headerOrOauth", "Send either `header` or `oauth`.")),
  rule("errors.mcp.sendOauth", () => t("errors.mcp.sendOauth", "This server signs in with OAuth; send `oauth`.")),
  rule("errors.mcp.sendHeader", () => t("errors.mcp.sendHeader", "This server takes a secret header; send `header`.")),
  rule("errors.mcp.noSignIn", () => t("errors.mcp.noSignIn", "This server needs no sign-in.")),
  rule("errors.mcp.signInUnreachable", () => t("errors.mcp.signInUnreachable", "Kaeso couldn't reach the server's sign-in; check the address and try again.")),
  rule("errors.mcp.noAuthServer", () => t("errors.mcp.noAuthServer", "The server names no OAuth sign-in Kaeso can use.")),
  rule("errors.mcp.noPkce", () => t("errors.mcp.noPkce", "The server's sign-in doesn't support PKCE, which Kaeso requires.")),
  rule("errors.mcp.unusableSignInAddress", () =>
    t("errors.mcp.unusableSignInAddress", "The server's sign-in names an address Kaeso can't use; check the server."),
  ),
  rule("errors.mcp.manualClient", () => t("errors.mcp.manualClient", "The server's sign-in needs a client registered by hand; send `oauth.client`.")),
  rule("errors.mcp.clientRefused", () => t("errors.mcp.clientRefused", "The server's sign-in refused Kaeso's client; check it and try again.")),
  rule("errors.mcp.signedOut", () => t("errors.mcp.signedOut", "Kaeso has no working sign-in for this server; connect it again.")),
  rule("errors.mcp.unreachable", () => t("errors.mcp.unreachable", "Kaeso couldn't reach this server; check its address and try again.")),
  rule("errors.mcp.serverError", () => t("errors.mcp.serverError", "The server answered with an error; see its last error and try again later.")),
  rule("errors.mcp.hashForm", () => t("errors.mcp.hashForm", "`hash` must be the tool's 64-character hex hash.")),
  rule("errors.mcp.toolRemoved", () => t("errors.mcp.toolRemoved", "The server no longer lists this tool.")),
  rule("errors.mcp.toolChangedAgain", () => t("errors.mcp.toolChangedAgain", "The tool changed again since you reviewed it; review it again.")),
  rule("errors.mcp.noChange", () => t("errors.mcp.noChange", "This tool has no change waiting for review.")),
  rule("errors.customProvider.turnedOff", () => t("errors.customProvider.turnedOff", "Custom providers are turned off on this install; ask its operator.")),
  rule("errors.customProvider.idForm", () => t("errors.customProvider.idForm", "`id` must be lowercase letters and digits with single hyphens between them.")),
  rule("errors.customProvider.idLength", () => t("errors.customProvider.idLength", "`id` can have at most 40 characters.")),
  rule("errors.customProvider.idBuiltIn", (v) =>
    t("errors.customProvider.idBuiltIn", "`{id}` is a built-in provider; add its key under Provider keys, or choose another id.", v),
  ),
  rule("errors.customProvider.idKpmr", (v) =>
    t("errors.customProvider.idKpmr", "`{id}` is a provider listed in KPMR that Kaeso may add; choose another id.", v),
  ),
  rule("errors.customProvider.idTaken", (v) => t("errors.customProvider.idTaken", "This organization already has a custom provider `{id}`.", v)),
  rule("errors.customProvider.name", () => t("errors.customProvider.name", "The name must be 1 to 100 characters, without control characters.")),
  rule("errors.customProvider.urlLength", () => t("errors.customProvider.urlLength", "`base_url` must be a URL of at most 2048 characters.")),
  rule("errors.customProvider.urlScheme", () =>
    t("errors.customProvider.urlScheme", "`base_url` must start with `https://`, or `http://` for an allowed network."),
  ),
  rule("errors.customProvider.urlHost", () =>
    t("errors.customProvider.urlHost", "`base_url` must be a full URL with a host, such as `https://llm.example.com`."),
  ),
  rule("errors.customProvider.urlCredentials", () =>
    t("errors.customProvider.urlCredentials", "`base_url` can't hold a user name or password; add a provider key instead."),
  ),
  rule("errors.customProvider.urlQuery", () => t("errors.customProvider.urlQuery", "`base_url` can't have a query or a fragment.")),
  rule("errors.customProvider.urlPlainHttp", () => t("errors.customProvider.urlPlainHttp", "`base_url` uses `http` for a public address; use `https`.")),
  rule("errors.customProvider.urlRefused", () => t("errors.customProvider.urlRefused", "`base_url` points to an address this install does not allow.")),
  rule("errors.customProvider.generation", () =>
    t("errors.customProvider.generation", "`generation` must be `openai_chat`, `openai_responses` or `anthropic_messages`."),
  ),
  rule("errors.customProvider.embeddings", () => t("errors.customProvider.embeddings", "`embeddings` must be `openai_embeddings` or `null`.")),
  rule("errors.customProvider.countTokens", () =>
    t("errors.customProvider.countTokens", "`count_tokens` must be `null` or the `generation` format, which must count tokens."),
  ),
  rule("errors.customProvider.moreFormats", () =>
    t("errors.customProvider.moreFormats", "`more_formats` can hold `openai_chat`, `openai_responses` and `anthropic_messages`."),
  ),
  rule("errors.customProvider.chatCounts", () => t("errors.customProvider.chatCounts", "`openai_chat` counts no tokens; set its `count_tokens` to `false`.")),
  rule("errors.customProvider.formatUsedOnce", (v) => t("errors.customProvider.formatUsedOnce", "Keep `{format}`: the model `{model}` is sent in it.", v)),
  rule("errors.customProvider.formatUsed", (v) =>
    t("errors.customProvider.formatUsed", "Keep `{format}`: {models} models are sent in it, such as `{model}`.", v),
  ),
  rule("errors.customProvider.decisionsPath", () =>
    t("errors.customProvider.decisionsPath", "`decisions.path` must be a path such as `/v1/systemone`, without a query or `..`."),
  ),
  rule("errors.customProvider.decisionsMedia", () =>
    t("errors.customProvider.decisionsMedia", "`decisions.media` is only for `system_one`; leave it out for `openai_decisions`."),
  ),
  rule("errors.customProvider.decisionsOff", () =>
    t("errors.customProvider.decisionsOff", "Add `decisions` to `media` to turn decisions on, or leave `decisions` out."),
  ),
  rule("errors.customProvider.keysFirst", () => t("errors.customProvider.keysFirst", "Delete the provider's keys before switching it to no key.")),
  rule("errors.noLocation", () => t("errors.noLocation", "This key calls no location; leave `location` out.")),
  rule("errors.serviceAccount.notTaken", (v) => t("errors.serviceAccount.notTaken", "{provider} takes no service account key; add an API key.", v)),
  rule("errors.ssoGroups.noSso", () => t("errors.ssoGroups.noSso", "Connect an identity provider first; group rules apply to its sign-ins.")),
  rule("errors.ssoGroups.roleNotHeld", (v) =>
    t("errors.ssoGroups.roleNotHeld", "Groups give the role `{role}`, which has rights you don't hold; ask an owner.", v),
  ),
  rule("errors.ssoGroups.noOwners", () => t("errors.ssoGroups.noOwners", "A rule can't make owners; choose another role.")),
  rule("errors.ssoGroups.claim", () => t("errors.ssoGroups.claim", "Name the claim with letters, digits and `_-.:/`, at most 100.")),
  rule("errors.ssoGroups.scopes", () => t("errors.ssoGroups.scopes", "Give at most 10 scopes of letters, digits and `_-.:/`.")),
  rule("errors.ssoGroups.mode", () => t("errors.ssoGroups.mode", "`mode` is `add` or `sync`.")),
  rule("errors.ssoGroups.tooMany", () => t("errors.ssoGroups.tooMany", "Keep to at most 200 rules.")),
  rule("errors.ssoGroups.group", () => t("errors.ssoGroups.group", "Name each rule's group, at most 256 characters.")),
  rule("errors.ssoGroups.duplicate", (v) => t("errors.ssoGroups.duplicate", "The group `{group}` has two rules.", v)),
  rule("errors.ssoGroups.project", (v) => t("errors.ssoGroups.project", "`{project}` isn't an open project of the organization, or is named twice.", v)),
  rule("errors.currency.noRatePrices", (v) => t("errors.currency.noRatePrices", "Kaeso has no exchange rate for {code}; enter the prices in USD.", v)),
  rule("errors.currency.noRate", (v) => t("errors.currency.noRate", "Kaeso has no exchange rate for {code}; use a currency from `exchange-rates`.", v)),
  rule("errors.currency.code", () => t("errors.currency.code", "`currency` must be a three-letter ISO 4217 code, such as `EUR`.")),
  rule("errors.share.gone", () => t("errors.share.gone", "This shared link doesn't exist, has expired or was revoked.")),
  rule("errors.share.expired", () => t("errors.share.expired", "This shared link has expired; ask whoever sent it for a new one.")),
  rule("errors.share.revoked", () => t("errors.share.revoked", "This shared link was turned off; ask whoever sent it for a new one.")),
  rule("errors.share.notKept", () => t("errors.share.notKept", "Kaeso can't read this link's address any more; give it a new one.")),
  rule("errors.share.changed", () => t("errors.share.changed", "Somebody else changed this link in the meantime; load it and try again.")),
  rule("errors.share.shownOnly", () => t("errors.share.shownOnly", "This link keeps only the numbers it showed; share a new one.")),
  rule("errors.share.membersOnly", () => t("errors.share.membersOnly", "This link is for the organization's members; sign in to see it.")),
  rule("errors.share.personOnly", () => t("errors.share.personOnly", "Shared links are made by a person; sign in, or use an agent.")),
  rule("errors.share.off", () => t("errors.share.off", "This organization doesn't allow shared links; ask one of its admins.")),
  rule("errors.share.needsProject", () => t("errors.share.needsProject", "This kind of link needs a `project`.")),
  rule("errors.share.needsMember", () => t("errors.share.needsMember", "A member's stats need a `member`.")),
  rule("errors.share.noParts", () => t("errors.share.noParts", "This kind of link has no parts to leave out.")),
  rule("errors.share.membersOnlyPolicy", () => t("errors.share.membersOnlyPolicy", "This organization allows links only for its members.")),
  rule("errors.share.days", () => t("errors.share.days", "`days` must be 1 to 400.")),
  rule("errors.share.snapshot", () => t("errors.share.snapshot", "A snapshot needs `from` and `to`, at most 400 days apart and not after today.")),
  rule("errors.share.onlyWhatYouSee", () => t("errors.share.onlyWhatYouSee", "You can share only what you can see; ask an admin for the right to see it.")),
  rule("errors.share.costs", () => t("errors.share.costs", "Showing costs needs the right to see them.")),
  rule("errors.serviceAccount.notJson", () => t("errors.serviceAccount.notJson", "Paste the service account's whole JSON key file.")),
  rule("errors.keyPriority", () => t("errors.keyPriority", "A priority is 1 to 100.")),
  rule("errors.keyWeight", () => t("errors.keyWeight", "A weight is 1 to 100.")),
  rule("errors.scimNeedsSso", () => t("errors.scimNeedsSso", "Connect single sign-on first; SCIM manages the accounts it signs in.")),
  rule("errors.awsKey.notTaken", (v) => t("errors.awsKey.notTaken", "{provider} takes no AWS key; add an API key.", v)),
  rule("errors.awsKey.notJson", () => t("errors.awsKey.notJson", "Give the AWS key as a JSON object.")),
  rule("errors.awsKey.missingField", (v) => t("errors.awsKey.missingField", "The AWS key has no `{field}`.", v)),
  rule("errors.awsKey.badField", (v) => t("errors.awsKey.badField", "The AWS key's `{field}` isn't valid.", v)),
  rule("errors.awsKey.ambientOff", () => t("errors.awsKey.ambientOff", "This install doesn't let keys sign in as the gateway's AWS identity.")),
  rule("errors.awsKey.ambientAdmin", () => t("errors.awsKey.ambientAdmin", "Only instance admins can add a key that signs in as the gateway's AWS identity.")),
  rule("errors.servicePrincipal.notTaken", (v) =>
    t("errors.servicePrincipal.notTaken", "{provider} takes no Microsoft Entra ID service principal; add an API key.", v),
  ),
  rule("errors.servicePrincipal.notJson", () => t("errors.servicePrincipal.notJson", "Give the service principal as a JSON object.")),
  rule("errors.servicePrincipal.missingField", (v) => t("errors.servicePrincipal.missingField", "The service principal has no `{field}`.", v)),
  rule("errors.servicePrincipal.badField", (v) => t("errors.servicePrincipal.badField", "The service principal's `{field}` isn't valid.", v)),
  rule("errors.serviceAccount.tooLong", () => t("errors.serviceAccount.tooLong", "The JSON key is longer than 16 KiB; paste the file Google Cloud made.")),
  rule("errors.serviceAccount.wrongType", () =>
    t("errors.serviceAccount.wrongType", "The JSON key isn't a service account key; its `type` must be `service_account`."),
  ),
  rule("errors.serviceAccount.missingField", (v) =>
    t("errors.serviceAccount.missingField", "The JSON key has no `{field}`; download a new key from Google Cloud.", v),
  ),
  rule("errors.serviceAccount.badField", (v) =>
    t("errors.serviceAccount.badField", "The JSON key's `{field}` isn't valid; download a new key from Google Cloud.", v),
  ),
  rule("errors.serviceAccount.tokenUri", () =>
    t("errors.serviceAccount.tokenUri", "The JSON key's `token_uri` must be `https://oauth2.googleapis.com/token`."),
  ),
  rule("errors.serviceAccount.universe", () =>
    t("errors.serviceAccount.universe", "The JSON key belongs to another Google Cloud universe, which Kaeso can't call."),
  ),
  rule("errors.serviceAccount.notRsa", () =>
    t("errors.serviceAccount.notRsa", "The JSON key's `private_key` isn't an RSA key; download a new key from Google Cloud."),
  ),
  rule("errors.serviceAccount.location", () =>
    t("errors.serviceAccount.location", "Kaeso doesn't call that location for this provider; choose one from the list."),
  ),
  rule("errors.region.missing", (v) => t("errors.region.missing", "{provider} keys call one region; give it as `location`.", v)),
  rule("errors.region.unknown", () => t("errors.region.unknown", "Kaeso doesn't call that region for this provider; choose one from the list.")),
  rule("errors.region.keyWithout", (v) => t("errors.region.keyWithout", "The {provider} key names no region; edit it and choose its region.", v)),
  rule("errors.region.ownApiOnly", (v) =>
    t("errors.region.ownApiOnly", "{provider} serves `{model}` only through its own API, which Kaeso doesn't call yet.", v),
  ),
  rule("errors.accountScope.accountId", () => t("errors.accountScope.accountId", "The account id is 32 hexadecimal characters, as the dashboard shows it.")),
  rule("errors.accountScope.accountMissing", (v) => t("errors.accountScope.accountMissing", "{provider} calls an account; give its `account_id`.", v)),
  rule("errors.accountScope.gatewayId", () => t("errors.accountScope.gatewayId", "The gateway id is 1 to 64 letters, digits, hyphens and underscores.")),
  rule("errors.keyEndpoint.missing", (v) => t("errors.keyEndpoint.missing", "{provider} keys belong to a resource; give its `endpoint`.", v)),
  rule("errors.keyEndpoint.notHttps", () => t("errors.keyEndpoint.notHttps", "The endpoint must be an https URL without a user name, query or fragment.")),
  rule("errors.keyEndpoint.host", (v) => t("errors.keyEndpoint.host", "The endpoint must be a resource's address, such as `{example}`.", v)),
  rule("errors.keyEndpoint.path", () => t("errors.keyEndpoint.path", "The endpoint has a path Kaeso doesn't call; give the resource's address only.")),
  rule("errors.upstreamModel", () => t("errors.upstreamModel", "The provider model id is 1 to 256 characters, without spaces.")),
  rule("errors.noEmbeddingsAtProvider", (v) =>
    t("errors.noEmbeddingsAtProvider", "Kaeso calls no embeddings models on {provider}, so `{name}` can't create embeddings.", v),
  ),
  rule("errors.noRerankAtProvider", (v) =>
    t("errors.noRerankAtProvider", "Kaeso calls no rerank models on {provider}, so `{name}` can't rerank documents.", v),
  ),
  rule("errors.rerankDocumentText", (v) =>
    t("errors.rerankDocumentText", "Cohere's Rerank API takes each document as text only; remove `{field}` from `{param}`.", v),
  ),
  rule("errors.noImagesAtProvider", (v) => t("errors.noImagesAtProvider", "{provider} offers no image API Kaeso can call, so `{name}` can't make images.", v)),
  rule("errors.noDecisionsAtProvider", (v) =>
    t("errors.noDecisionsAtProvider", "{provider} offers no decisions API Kaeso can call, so `{name}` can't make decisions.", v),
  ),
  rule("errors.customDecisionsOff", (v) =>
    t("errors.customDecisionsOff", "The custom provider `{provider}` has no decisions API turned on; turn it on first.", v),
  ),
  rule("errors.decisionsNotAtProvider", (v) => t("errors.decisionsNotAtProvider", "{provider} offers no decisions API Kaeso can call; remove `decisions`.", v)),
  rule("errors.decisionsQuestionTypes", () => t("errors.decisionsQuestionTypes", "`decisions.question_types` must list at least one type.")),
  rule("errors.decisionsLimits", () => t("errors.decisionsLimits", "The limits in `decisions` must be positive.")),
  rule("errors.elevenLabsUnserved", (v) =>
    t("errors.elevenLabsUnserved", "Kaeso does not serve `{path}`; manage voices, dubbing and your account at ElevenLabs.", v),
  ),
  rule("errors.noVideosAtProvider", (v) => t("errors.noVideosAtProvider", "{provider} offers no video API Kaeso can call, so `{name}` can't make videos.", v)),
  rule("errors.videoRemixElsewhere", (v) => t("errors.videoRemixElsewhere", "`{video}` can be remixed only at the provider that made it.", v)),
  rule("errors.soraShutDown", () => t("errors.soraShutDown", "OpenAI shut down Sora on 24 September 2026; choose another video model.")),
  rule("errors.videoWrongKind", () => t("errors.videoWrongKind", "A video job started for another kind of request.")),
  rule("errors.videoUnnamed", () => t("errors.videoUnnamed", "The provider started a video job without naming it.")),
  rule("errors.videoNotKept", () =>
    t("errors.videoNotKept", "Kaeso started the video but cannot keep track of it; sending the request again starts, and costs, another one."),
  ),
  rule("errors.videoNotFound", (v) => t("errors.videoNotFound", "No video `{id}` belongs to this project.", v)),
  rule("errors.videosUnavailable", () => t("errors.videosUnavailable", "Kaeso cannot read its videos right now; try again shortly.")),
  rule("errors.videoNotRemixable", (v) => t("errors.videoNotRemixable", "`{id}` is {status}; only a completed video can be remixed.", v)),
  rule("errors.videoPathUnserved", (v) => t("errors.videoPathUnserved", "Kaeso does not serve `{path}`; remix a video or create a new one.", v)),
  rule("errors.videoExpiredRunning", () =>
    t("errors.videoExpiredRunning", "Kaeso stopped waiting a day after the video started; its provider never finished it."),
  ),
  rule("errors.videoExpiredUnasked", () =>
    t("errors.videoExpiredUnasked", "Kaeso stopped waiting a day after the video started; it couldn't ask its provider."),
  ),
  rule("errors.imageExpiredRunning", () =>
    t("errors.imageExpiredRunning", "Kaeso stopped waiting a day after the image started; ElevenLabs never finished it."),
  ),
  rule("errors.imageExpiredUnasked", () => t("errors.imageExpiredUnasked", "Kaeso stopped waiting a day after the image started; it couldn't ask ElevenLabs.")),
  rule("errors.videoModelGone", (v) => t("errors.videoModelGone", "{provider} no longer serves this video's model.", v)),
  rule("errors.videoKeyReplaced", () => t("errors.videoKeyReplaced", "The provider key that started this video was replaced, so Kaeso can't reach it.")),
  rule("errors.videoStillRunning", () => t("errors.videoStillRunning", "This video is still being made; delete it once it has ended.")),
  rule("errors.videoNotReady", (v) => t("errors.videoNotReady", "`{id}` is {status}; its files are ready once it is completed.", v)),
  rule("errors.videoExpired", (v) => t("errors.videoExpired", "The files of `{id}` expired; create the video again.", v)),
  rule("errors.videoNoVariant", (v) => t("errors.videoNoVariant", "{provider} offers no {variant} for this video.", v)),
  rule("errors.videoNoLink", () => t("errors.videoNoLink", "The provider named no link for the video.")),
  rule("errors.videoNoFile", () => t("errors.videoNoFile", "The provider named no file for the video.")),
  rule("errors.videoUnreadable", () => t("errors.videoUnreadable", "The provider sent a video Kaeso cannot read.")),
  rule("errors.videoLinkUnreadable", () => t("errors.videoLinkUnreadable", "The provider named a link Kaeso cannot read.")),
  rule("errors.videoLinkUnreachable", () => t("errors.videoLinkUnreachable", "The provider named a link Kaeso cannot fetch.")),
  rule("errors.imageGenerationCursorUnknown", (v) =>
    t("errors.imageGenerationCursorUnknown", "`cursor` names no image generation of this project: `{cursor}`.", v),
  ),
  rule("errors.imageGenerationNotFound", (v) => t("errors.imageGenerationNotFound", "No image generation `{id}` belongs to this project.", v)),
  rule("errors.imageGenerationOnlyElevenLabs", (v) =>
    t("errors.imageGenerationOnlyElevenLabs", "`flows.image` takes only ElevenLabs models; send {provider} models to `/v1/images/generations`.", v),
  ),
  rule("errors.imageGenerationWrongKind", () => t("errors.imageGenerationWrongKind", "An image generation started for another kind of request.")),
  rule("errors.imageGenerationsUnavailable", () =>
    t("errors.imageGenerationsUnavailable", "Kaeso cannot read its image generations right now; try again shortly."),
  ),
  rule("errors.imageKeyReplaced", () => t("errors.imageKeyReplaced", "The provider key that started this image was replaced, so Kaeso can't reach it.")),
  rule("errors.imageModelGone", (v) => t("errors.imageModelGone", "{provider} no longer serves this image's model.", v)),
  rule("errors.imageNotKept", () =>
    t("errors.imageNotKept", "Kaeso started the image but cannot keep track of it; sending the request again starts, and costs, another one."),
  ),
  rule("errors.videoFileWithheld", (v) => t("errors.videoFileWithheld", "{provider} did not hand over the video's file; try again shortly.", v)),
  rule("errors.resultLinkRefused", (v) => t("errors.resultLinkRefused", "{provider} answered with a link Kaeso does not fetch.", v)),
  rule("errors.resultFileWithheld", (v) => t("errors.resultFileWithheld", "{provider} did not hand over the file it made; try again shortly.", v)),
  rule("errors.videoWrongReply", () => t("errors.videoWrongReply", "The provider answered a video job with another kind of reply.")),
  rule("errors.noSpeechAtProvider", (v) => t("errors.noSpeechAtProvider", "{provider} offers no speech API Kaeso can call, so `{name}` can't speak.", v)),
  rule("errors.noTranscriptionAtProvider", (v) =>
    t("errors.noTranscriptionAtProvider", "{provider} offers no transcription API Kaeso can call, so `{name}` can't transcribe.", v),
  ),
  rule("errors.unitPrices", () => t("errors.unitPrices", "`unit_prices` takes up to 32 prices of 0 to 1,000,000 USD per known unit.")),
  rule("errors.customProvider.takesNoKey", (v) =>
    t("errors.customProvider.takesNoKey", "The custom provider `{provider}` takes no key; Kaeso calls it without one.", v),
  ),
  rule("errors.customProvider.noSignIn", (v) =>
    t("errors.customProvider.noSignIn", "The id `{provider}` names this organization's custom provider, which has no account sign-in.", v),
  ),
  rule("errors.customProvider.customModel", (v) =>
    t("errors.customProvider.customModel", "`{provider}` is a custom provider; send `custom: true` with the model's values.", v),
  ),
  rule("errors.customProvider.oneModelAtATime", () =>
    t("errors.customProvider.oneModelAtATime", "Add a custom provider's models one at a time, with their values."),
  ),
  rule("errors.customProvider.listingOnlyCustom", () =>
    t("errors.customProvider.listingOnlyCustom", "Only custom providers list their models here; search KPMR for the others."),
  ),
  rule("errors.customProvider.listingKeyRefused", (v) =>
    t("errors.customProvider.listingKeyRefused", "The custom provider `{provider}` refused this project's key; check it under Providers.", v),
  ),
  rule("errors.customProvider.listingAsksForKey", (v) =>
    t("errors.customProvider.listingAsksForKey", "The custom provider `{provider}` asks for a key; set how it signs in under Providers.", v),
  ),
  rule("errors.customProvider.listingNotAllowed", (v) =>
    t("errors.customProvider.listingNotAllowed", "The custom provider `{provider}` doesn't let this project's key list models; type the model id.", v),
  ),
  rule("errors.customProvider.listingBilling", (v) =>
    t("errors.customProvider.listingBilling", "The custom provider `{provider}` did not list its models for billing reasons; check its account.", v),
  ),
  rule("errors.customProvider.noListing", (v) =>
    t("errors.customProvider.noListing", "The custom provider `{provider}` has no model listing; type the model id instead.", v),
  ),
  rule("errors.customProvider.listingFailed", (v) =>
    t("errors.customProvider.listingFailed", "The custom provider `{provider}` did not list its models; type the model id instead.", v),
  ),
  rule("errors.customProvider.unreachable", () =>
    t("errors.customProvider.unreachable", "Kaeso can't reach `base_url`; check the address and that the server runs."),
  ),
  rule("errors.customProvider.asksForKey", () => t("errors.customProvider.asksForKey", "The server asks for a key; enter the key it takes.")),
  rule("errors.customProvider.keyRefused", () =>
    t("errors.customProvider.keyRefused", "The server refused the key; check it or choose another way to send it."),
  ),
  rule("errors.customProvider.unreadable", () =>
    t("errors.customProvider.unreadable", "`base_url` answers, but not in an API format Kaeso speaks; check the address."),
  ),
  rule("errors.customProvider.noApi", () => t("errors.customProvider.noApi", "Kaeso found no API at `base_url`; give the address that comes before `/v1`.")),
  rule("errors.customProvider.answered", (v) =>
    t("errors.customProvider.answered", "The server answered with status {status}; check that it runs and try again.", v),
  ),
  rule("errors.customProvider.noRoute", (v) => t("errors.customProvider.noRoute", "The server has no `{path}`; choose another API format.", v)),
  rule("errors.customProvider.noMoreFormat", (v) => t("errors.customProvider.noMoreFormat", "The server has no `{path}`; turn that API format off.", v)),
  rule("errors.customProvider.noEmbeddings", () => t("errors.customProvider.noEmbeddings", "The server has no `/v1/embeddings`; turn embeddings off.")),
  rule("errors.customProvider.noCounting", (v) => t("errors.customProvider.noCounting", "The server has no `{path}`; turn token counting off.", v)),
  rule("errors.accountSignedOut", (v) => t("errors.accountSignedOut", "The {product} account of this project's provider key is signed out; sign in again.", v)),
  rule("errors.replaceAccount", () => t("errors.replaceAccount", "This key signs in with an account; sign in again instead of replacing it.")),
  rule("errors.accountSignInExpired", () => t("errors.accountSignInExpired", "This sign-in expired or was already used; start again.")),
  rule("errors.pasteCallback", () => t("errors.pasteCallback", "Paste the address of the page that didn't load; it starts with `http://127.0.0.1`.")),
  rule("errors.pastedRepeats", () => t("errors.pastedRepeats", "The pasted address repeats a parameter; paste it as the browser shows it.")),
  rule("errors.notAnAccount", () => t("errors.notAnAccount", "This key is an API key; replace it instead of signing in again.")),
  rule("errors.noAccountSignIn", (v) => t("errors.noAccountSignIn", "{provider} has no account sign-in; add an API key for it.", v)),
  rule("errors.accountIncomplete", (v) => t("errors.accountIncomplete", "The answer from {product} is incomplete; start again.", v)),
  rule("errors.accountDeclined", (v) => t("errors.accountDeclined", "You declined the sign-in at {product}; start again.", v)),
  rule("errors.accountRefused", (v) => t("errors.accountRefused", "{product} refused the sign-in; start again.", v)),
  rule("errors.accountUnreachable", (v) => t("errors.accountUnreachable", "{product} can't be reached right now; try again shortly.", v)),
  rule("errors.accountUnverified", (v) => t("errors.accountUnverified", "The answer from {product} could not be verified; start again.", v)),
  rule("errors.accountNoPlan", (v) => t("errors.accountNoPlan", "The account didn't allow using its {product} plan; start again and allow it.", v)),
  rule("errors.accountOther", (v) => t("errors.accountOther", "You signed in to another {product} account; sign in as {account}.", v)),
  rule("errors.accountNeedsApiKey", (v) =>
    t("errors.accountNeedsApiKey", "{provider}'s {api} needs an API key; this project's key for it is a {product} account.", v),
  ),
  rule("errors.accountNoApiAccess", (v) => t("errors.accountNoApiAccess", "This {product} plan has no API access; add an API key instead.", v)),
  rule("errors.noModelInCatalogue", () => t("errors.noModelInCatalogue", "No such model in this project's catalogue.")),
  rule("errors.modelNotInCatalogue", (v) => t("errors.modelNotInCatalogue", "The model `{model}` is not in this project's catalogue.", v)),
  rule("errors.notInProjectCatalogue", (v) => t("errors.notInProjectCatalogue", "`{model}` is not in the project's catalogue.", v)),
  rule("errors.notInMemberModels", (v) => t("errors.notInMemberModels", "`{model}` is not in the models the key's member may use.", v)),
  rule("errors.notInSharedModels", (v) => t("errors.notInSharedModels", "`{model}` is not in the models both you and the key's member may use.", v)),
  rule("errors.memberKeysCallModels", () => t("errors.memberKeysCallModels", "A key for another member calls models only; leave `access` and `tools` out.")),
  rule("errors.memberKeyForOneself", () => t("errors.memberKeyForOneself", "Create your own keys through `keys`; this creates keys for other members.")),
  rule("errors.memberDeactivated", () => t("errors.memberDeactivated", "This member's account is deactivated; it can't get a key.")),
  rule("errors.memberCallsNoModels", () =>
    t("errors.memberCallsNoModels", "This member lacks `api.request` in this project, so a key of theirs could call nothing."),
  ),
  rule("errors.issuerLostRight", () => t("errors.issuerLostRight", "Whoever provisioned this key may no longer create keys for members; ask for a new one.")),
  rule("errors.provisionGone", () => t("errors.provisionGone", "This key is no longer waiting: it was claimed, revoked or has expired.")),
  rule("errors.sendAllOrModels", () => t("errors.sendAllOrModels", "Send either `all: true` or a `models` list.")),
  rule("errors.aliasLength", () => t("errors.aliasLength", "An alias must be 1 to 200 characters.")),
  rule("errors.aliasCharacters", () => t("errors.aliasCharacters", "An alias must not contain spaces, control characters or `/`.")),
  rule("errors.aliasTaken", (v) => t("errors.aliasTaken", "The alias `{name}` exists in this project.", v)),
  rule("errors.aliasSpelledLike", (v) =>
    t("errors.aliasSpelledLike", "The alias `{other}` differs from this name only in case, `_` or `-`; choose another name.", v),
  ),
  rule("errors.aliasUnreadable", (v) =>
    t("errors.aliasUnreadable", "This version of Kaeso can't read the alias `{alias}`, which a newer one saved; update Kaeso to use it.", v),
  ),
  rule("errors.aliasUnreadableUses", (v) =>
    t("errors.aliasUnreadableUses", "Kaeso can't read the alias `{alias}`, which uses this model; update Kaeso or delete the alias.", v),
  ),
  rule("errors.aliasOnlyWithRoute", () => t("errors.aliasOnlyWithRoute", "Send `alias` only with `route`.")),
  rule("errors.routeModel", () => t("errors.routeModel", "This model is not in the project's catalogue.")),
  rule("errors.routeSteps", () => t("errors.routeSteps", "A route has at most 32 steps.")),
  rule("errors.routeDepth", () => t("errors.routeDepth", "A route is at most 12 steps deep.")),
  rule("errors.routeTimeout", () => t("errors.routeTimeout", "A timeout is 1 to 3600 seconds.")),
  rule("errors.routeRetries", () => t("errors.routeRetries", "A step tries its model again at most 3 times.")),
  rule("errors.routeFallBackOn", () => t("errors.routeFallBackOn", "Choose when this step falls back, or remove its fallback.")),
  rule("errors.routeRules", () => t("errors.routeRules", "A condition has 1 to 10 rules.")),
  rule("errors.routeSplitHeader", () => t("errors.routeSplitHeader", "Name the header this split reads.")),
  rule("errors.routeSplitHeaderOnly", () => t("errors.routeSplitHeaderOnly", "Only a split by header reads a header; remove `header`.")),
  rule("errors.routeSplitBranches", () => t("errors.routeSplitBranches", "A split has 2 to 8 branches.")),
  rule("errors.routeWeight", () => t("errors.routeWeight", "A branch's weight is 1 to 99 percent.")),
  rule("errors.routeWeights", () => t("errors.routeWeights", "A split's weights add up to 100 percent.")),
  rule("errors.routeBestBranches", () => t("errors.routeBestBranches", "A `best` step has 2 to 8 branches.")),
  rule("errors.routeClassifyPlacement", () =>
    t("errors.routeClassifyPlacement", "A classify step comes before every model, not in a fallback or `best` step."),
  ),
  rule("errors.routeClassifyCount", () => t("errors.routeClassifyCount", "A route has at most 4 classify steps.")),
  rule("errors.routeClassifyDepth", () => t("errors.routeClassifyDepth", "A request passes at most 2 classify steps; nest them less deeply.")),
  rule("errors.routeClassifyLabels", () => t("errors.routeClassifyLabels", "A classify step has 2 to 8 labels.")),
  rule("errors.routeClassifyTokens", () => t("errors.routeClassifyTokens", "A classify step reads 100 to 32,000 tokens.")),
  rule("errors.routeClassifyTimeout", () => t("errors.routeClassifyTimeout", "A classify timeout is 100 to 10,000 milliseconds.")),
  rule("errors.routeClassifyQuestion", () => t("errors.routeClassifyQuestion", "Ask a question of up to 500 characters.")),
  rule("errors.routeDecisionModel", () => t("errors.routeDecisionModel", "This model answers no decision questions; choose a decision model.")),
  rule("errors.routeLabelName", () => t("errors.routeLabelName", "A label is up to 32 lowercase letters, digits, `-` and `_`, and not `else`.")),
  rule("errors.routeLabelOnce", () => t("errors.routeLabelOnce", "Give each label once.")),
  rule("errors.routeLabelDescription", () => t("errors.routeLabelDescription", "Describe the label in up to 300 characters.")),
  rule("errors.routeLabelProbability", () => t("errors.routeLabelProbability", "A least probability is 1 to 99 percent.")),
  rule("errors.traceLabelPath", () => t("errors.traceLabelPath", "Name each `classify` step by its path, such as `route.else`.")),
  rule("errors.traceLabel", () => t("errors.traceLabel", "Give each `classify` step one of its labels or `else`.")),
  rule("errors.routeLabelFilter", () => t("errors.routeLabelFilter", "`route_label` must be a label, such as `complex`, or `else`.")),
  rule("errors.groupFilter", () => t("errors.groupFilter", "`group` must be a group id.")),
  rule("errors.routeBestFallBackOn", () => t("errors.routeBestFallBackOn", "Choose when this step moves on to its next branch.")),
  rule("errors.routeHeaderValueOnly", () => t("errors.routeHeaderValueOnly", "This rule only checks whether the header is sent; remove its value.")),
  rule("errors.routeHeaderValue", () => t("errors.routeHeaderValue", "Give the header's value, up to 200 characters.")),
  rule("errors.routeFormats", () => t("errors.routeFormats", "Choose each format once, at least one.")),
  rule("errors.routeTokens", () => t("errors.routeTokens", "Tokens are 1 to 10,000,000.")),
  rule("errors.routeTestHeaders", () => t("errors.routeTestHeaders", "Send up to 20 headers.")),
  rule("errors.routeTestHeaderValue", () => t("errors.routeTestHeaderValue", "A header's value is up to 200 characters.")),
  rule("errors.routeHeaderName", () => t("errors.routeHeaderName", "A header name is a lowercase HTTP token of up to 100 characters.")),
  rule("errors.routeSecretHeader", () => t("errors.routeSecretHeader", "Routes can't read this header, since it carries credentials.")),
  rule("errors.routeIds", () => t("errors.routeIds", "List 1 to 100 entries, each once.")),
  rule("errors.aliasModelsRemoved", (v) => t("errors.aliasModelsRemoved", "The alias `{alias}` has no model left for this request; ask a project admin.", v)),
  rule("errors.modelIdForm", () => t("errors.modelIdForm", "A model id has 1 to 200 characters and no spaces.")),
  rule("errors.modelIdDots", () => t("errors.modelIdDots", "`model_id` can't be `.` or `..`, or have either between slashes.")),
  rule("errors.listModelIds", () => t("errors.listModelIds", "List 1 to 200 model ids.")),
  rule("errors.modelIdsOrAllCurrent", () => t("errors.modelIdsOrAllCurrent", "Send either `model_ids` or `all_current: true`.")),
  rule("errors.notInKpmrAddCustom", (v) => t("errors.notInKpmrAddCustom", "The model `{model}` is not in KPMR for `{provider}`; add it as a custom model.", v)),
  rule("errors.notInKpmrSendCustom", (v) =>
    t("errors.notInKpmrSendCustom", "The model `{model}` is not in KPMR for `{provider}`; send `custom: true` to add it anyway.", v),
  ),
  rule("errors.notInKpmrAlone", (v) => t("errors.notInKpmrAlone", "The model `{model}` is not in KPMR for `{provider}`; add it alone as a custom model.", v)),
  rule("errors.inKpmr", (v) => t("errors.inKpmr", "The model `{model}` is in KPMR; add it without `custom`.", v)),
  rule("errors.catalogueHasModel", (v) => t("errors.catalogueHasModel", "The catalogue already has `{provider}/{model}`.", v)),
  rule("errors.notCatalogueField", (v) => t("errors.notCatalogueField", "`{name}` is not a catalogue field.", v)),
  rule("errors.overrideWrongType", () => t("errors.overrideWrongType", "An override has a value of the wrong type.")),
  rule("errors.displayNameLength", () => t("errors.displayNameLength", "The display name must be 1 to 200 characters.")),
  rule("errors.modalityNeeded", (v) => t("errors.modalityNeeded", "`{name}` must list at least one modality.", v)),
  rule("errors.priceRange", (v) => t("errors.priceRange", "`{name}` must be 0 to 1,000,000 USD per million tokens, at most 9 decimals.", v)),
  rule("errors.priceTiers", () => t("errors.priceTiers", "`price_tiers` takes up to 16 tiers, their `context_above` positive and rising.")),
  rule("errors.prices.needsRight", () => t("errors.prices.needsRight", "Changing a model's prices needs the right `prices.manage` in this project.")),
  rule("errors.prices.notAPrice", (v) => t("errors.prices.notAPrice", "`{name}` is not a price; change it in the model's overrides.", v)),
  rule("errors.prices.percentRange", () => t("errors.prices.percentRange", "`percent` must be 0 to 1,000, at most 4 decimals.")),
  rule("errors.prices.nothingSet", () => t("errors.prices.nothingSet", "Set at least one price or a `percent`.")),
  rule("errors.prices.removeTakesNothing", () => t("errors.prices.removeTakesNothing", "Removing a price takes no `prices` or `percent`.")),
  rule("errors.prices.providerPercentOnly", () => t("errors.prices.providerPercentOnly", "A provider takes a `percent` only; set prices on its models.")),
  rule("errors.prices.startInPast", () => t("errors.prices.startInPast", "`starts_at` can't be in the past; a price applies from now on.")),
  rule("errors.prices.startTooLate", () => t("errors.prices.startTooLate", "`starts_at` can be at most five years ahead.")),
  rule("errors.prices.noteLength", () => t("errors.prices.noteLength", "A note is up to 200 characters on one line.")),
  rule("errors.prices.notInCatalogue", (v) =>
    t("errors.prices.notInCatalogue", "`{provider}/{model}` isn't in the project's catalogue; add the model first.", v),
  ),
  rule("errors.prices.nothingToRemove", () => t("errors.prices.nothingToRemove", "That model or provider has no price of the project's own then.")),
  rule("errors.prices.tooManyScheduled", () => t("errors.prices.tooManyScheduled", "A price takes up to 20 scheduled changes; cancel one first.")),
  rule("errors.prices.tooManyPriced", () => t("errors.prices.tooManyPriced", "A project takes prices for up to 2,000 models and providers.")),
  rule("errors.prices.batchSize", () => t("errors.prices.batchSize", "Send 1 to 500 prices.")),
  rule("errors.prices.started", () => t("errors.prices.started", "That price has started; set a new price or remove it instead.")),
  rule("errors.notFound.projectPrice", () => t("errors.notFound.projectPrice", "No such project price, or you cannot see it.")),
  rule("errors.notDialect", (v) => t("errors.notDialect", "`{dialect}` is not a dialect of {provider}; use one of {dialects}.", v)),
  rule("errors.adaptiveThinking", () => t("errors.adaptiveThinking", "Adaptive thinking applies only to Anthropic models.")),
  rule("errors.thinkingBinding", () => t("errors.thinkingBinding", "Thinking binding applies only to Anthropic models.")),
  rule("errors.timeoutRange", () => t("errors.timeoutRange", "The timeout must be 1 to 3600 seconds.")),
  rule("errors.retriesRange", () => t("errors.retriesRange", "`retries` must be 0 to 3.")),
  rule("errors.releaseDate", () => t("errors.releaseDate", "The release date must be a date, YYYY-MM-DD.")),
  rule("errors.customModelNeeds", (v) => t("errors.customModelNeeds", "A custom model needs {fields}.", v)),
  rule("errors.valueNotOneOf", (v) => t("errors.valueNotOneOf", "`{value}` is not one of {allowed}.", v)),
  rule("errors.valueListedTwice", (v) => t("errors.valueListedTwice", "`{value}` is listed twice.", v)),
  rule("errors.projectLimitNoSubject", () => t("errors.projectLimitNoSubject", "A project limit names no `user`, `service_account` or `key`.")),
  rule("errors.memberLimitSubject", () => t("errors.memberLimitSubject", "A member limit names either `user` or `service_account`.")),
  rule("errors.keyLimitSubject", () => t("errors.keyLimitSubject", "A key limit names only `key`.")),
  rule("errors.limitLevelValues", () => t("errors.limitLevelValues", "Use `project`, `member` or `key`.")),
  rule("errors.limitKindValues", () => t("errors.limitKindValues", "Use a kind from the API reference, such as `spend_budget` or `request_rate`.")),
  rule("errors.limitPeriodValues", () => t("errors.limitPeriodValues", "Use `minute`, `hour`, `day`, `week`, `month`, `total` or `session`.")),
  rule("errors.weekdayValues", () => t("errors.weekdayValues", "Use a weekday from `monday` to `sunday`.")),
  rule("errors.limitMeasureValues", () => t("errors.limitMeasureValues", "Use `all`, `input`, `output` or `cached`.")),
  rule("errors.amountRequired", () => t("errors.amountRequired", "An amount is required.")),
  rule("errors.ratesPerMinute", () => t("errors.ratesPerMinute", "Rates are per `minute`.")),
  rule("errors.budgetPeriods", () => t("errors.budgetPeriods", "Budgets are per `hour`, `day`, `week`, `month`, `total` or `session`.")),
  rule("errors.limits.sessionOnlyKinds", () => t("errors.limits.sessionOnlyKinds", "Tool call budgets and durations are per `session`.")),
  rule("errors.limits.durationScope", () => t("errors.limits.durationScope", "A duration counts the whole session; name no models or providers.")),
  rule("errors.limits.durationMax", () => t("errors.limits.durationMax", "A session's duration is at most 10,080 minutes (7 days).")),
  rule("errors.sessions.archived", () => t("errors.sessions.archived", "The project is archived; its sessions cannot be stopped.")),
  rule("errors.sessions.id", () => t("errors.sessions.id", "A session id is 1 to 128 printable ASCII characters, as its client sends it.")),
  rule("errors.sessions.minutes", () => t("errors.sessions.minutes", "`minutes` is 1 to 10080 (7 days).")),
  rule("errors.sessions.most", (v) => t("errors.sessions.most", "This project already holds {count} sessions stopped; resume some first.", v), {
    count: "number",
  }),
  rule("errors.sessions.notHeld", () => t("errors.sessions.notHeld", "This session isn't stopped or slowed down.")),
  rule("errors.sessions.notCarried", () => t("errors.sessions.notCarried", "No request of this session goes through Kaeso, so it can't stop it.")),
  rule("errors.measureTokensOnly", () => t("errors.measureTokensOnly", "Only token budgets and rates count input, output or cached tokens.")),
  rule("errors.rollingHours", () => t("errors.rollingHours", "A rolling window is 1 to 720 hours.")),
  rule("errors.rollingDays", () => t("errors.rollingDays", "A rolling window is 1 to 90 days.")),
  rule("errors.rollingPeriods", () => t("errors.rollingPeriods", "Only hourly and daily budgets roll; give `hour` or `day`.")),
  rule("errors.resetHourRange", () => t("errors.resetHourRange", "The reset hour is 0 to 23.")),
  rule("errors.resetDayRange", () => t("errors.resetDayRange", "The month's reset day is 1 to 28.")),
  rule("errors.resetHourPeriods", () => t("errors.resetHourPeriods", "Only daily, weekly and monthly windows reset at an hour.")),
  rule("errors.weekStartPeriod", () => t("errors.weekStartPeriod", "Only weekly windows start on a chosen weekday.")),
  rule("errors.resetDayPeriod", () => t("errors.resetDayPeriod", "Only monthly windows reset on a chosen day of the month.")),
  rule("errors.amountRange", () => t("errors.amountRange", "The amount must be positive and at most 10^12.")),
  rule("errors.spendAmountRange", () => t("errors.spendAmountRange", "The amount must be positive and worth at most 1,000,000,000 USD.")),
  rule("errors.spendDecimals", () => t("errors.spendDecimals", "A spend budget has at most 9 decimals.")),
  rule("errors.amountWhole", () => t("errors.amountWhole", "The amount must be a whole number.")),
  rule("errors.alertThresholds", () => t("errors.alertThresholds", "Alert thresholds are up to 10 ascending percentages from 1 to 100.")),
  rule("errors.rateLimitsNoAlerts", () => t("errors.rateLimitsNoAlerts", "Rate limits have no alerts; leave `alert_thresholds` out.")),
  rule("errors.noActiveServiceAccountId", () => t("errors.noActiveServiceAccountId", "No active service account with this id in the project.")),
  rule("errors.noActiveKeyId", () => t("errors.noActiveKeyId", "No active key with this id in the project.")),
  rule("errors.limitExists", () => t("errors.limitExists", "This subject already has a limit of this kind, scope and period.")),
  rule("errors.limitOncePerKind", () => t("errors.limitOncePerKind", "Each kind, scope and period may appear once.")),
  rule("errors.limitAboveParent", (v) => t("errors.limitAboveParent", "This limit is higher than the {limit} of {who} ({amount}).", v), {
    limit: "limit",
    who: "who",
    amount: "number",
  }),
  rule("errors.lowerLimitsFirst", (v) => t("errors.lowerLimitsFirst", "First lower the limits that allow more than this one: {list}.", v), { list: "whoList" }),
  rule("errors.sessionLimit.project", (v) => t("errors.sessionLimit.project", "Session limit reached: the project's {limit}; start a new session.", v), {
    limit: "limit",
  }),
  rule("errors.sessionLimit.member", (v) => t("errors.sessionLimit.member", "Session limit reached: the member's {limit}; start a new session.", v), {
    limit: "limit",
  }),
  rule("errors.sessionLimit.group", (v) => t("errors.sessionLimit.group", "Session limit reached: your group's {limit}; start a new session.", v), {
    limit: "limit",
  }),
  rule("errors.sessionLimit.key", (v) => t("errors.sessionLimit.key", "Session limit reached: this key's {limit}; start a new session.", v), {
    limit: "limit",
  }),
  rule("errors.sessionLimit.org", (v) => t("errors.sessionLimit.org", "Session limit reached: the organization's {limit}; start a new session.", v), {
    limit: "limit",
  }),
  rule("errors.rateLimit.project", (v) => t("errors.rateLimit.project", "Rate limit reached: the project's {limit}; retry in {wait}.", v), {
    limit: "limit",
    wait: "wait",
  }),
  rule("errors.rateLimit.member", (v) => t("errors.rateLimit.member", "Rate limit reached: the member's {limit}; retry in {wait}.", v), {
    limit: "limit",
    wait: "wait",
  }),
  rule("errors.rateLimit.group", (v) => t("errors.rateLimit.group", "Rate limit reached: your group's {limit}; retry in {wait}.", v), {
    limit: "limit",
    wait: "wait",
  }),
  rule("errors.rateLimit.key", (v) => t("errors.rateLimit.key", "Rate limit reached: this key's {limit}; retry in {wait}.", v), {
    limit: "limit",
    wait: "wait",
  }),
  rule("errors.mayExceed.project", (v) => t("errors.mayExceed.project", "This request could exceed the project's {limit}; ask for fewer output tokens.", v), {
    limit: "limit",
  }),
  rule("errors.mayExceed.member", (v) => t("errors.mayExceed.member", "This request could exceed the member's {limit}; ask for fewer output tokens.", v), {
    limit: "limit",
  }),
  rule("errors.mayExceed.group", (v) => t("errors.mayExceed.group", "This request could exceed your group's {limit}; ask for fewer output tokens.", v), {
    limit: "limit",
  }),
  rule("errors.mayExceed.key", (v) => t("errors.mayExceed.key", "This request could exceed this key's {limit}; ask for fewer output tokens.", v), {
    limit: "limit",
  }),
  rule("errors.mayExceedAudio.project", (v) => t("errors.mayExceedAudio.project", "This request could exceed the project's {limit}; send shorter audio.", v), {
    limit: "limit",
  }),
  rule("errors.mayExceedAudio.member", (v) => t("errors.mayExceedAudio.member", "This request could exceed the member's {limit}; send shorter audio.", v), {
    limit: "limit",
  }),
  rule("errors.mayExceedAudio.group", (v) => t("errors.mayExceedAudio.group", "This request could exceed your group's {limit}; send shorter audio.", v), {
    limit: "limit",
  }),
  rule("errors.mayExceedAudio.key", (v) => t("errors.mayExceedAudio.key", "This request could exceed this key's {limit}; send shorter audio.", v), {
    limit: "limit",
  }),
  rule(
    "errors.nearlyUsedUp.project",
    (v) => t("errors.nearlyUsedUp.project", "The project's {limit} is nearly used up by requests in progress; retry in a moment.", v),
    { limit: "limit" },
  ),
  rule("errors.rateLimit.org", (v) => t("errors.rateLimit.org", "Rate limit reached: the organization's {limit}; retry in {wait}.", v), {
    limit: "limit",
    wait: "wait",
  }),
  rule(
    "errors.nearlyUsedUp.org",
    (v) => t("errors.nearlyUsedUp.org", "The organization's {limit} is nearly used up by requests in progress; retry in a moment.", v),
    { limit: "limit" },
  ),
  rule("errors.mayExceedAudio.org", (v) => t("errors.mayExceedAudio.org", "This request could exceed the organization's {limit}; send shorter audio.", v), {
    limit: "limit",
  }),
  rule("errors.mayExceed.org", (v) => t("errors.mayExceed.org", "This request could exceed the organization's {limit}; ask for fewer output tokens.", v), {
    limit: "limit",
  }),
  rule(
    "errors.mayExceedSearch.org",
    (v) => t("errors.mayExceedSearch.org", "This request could exceed the organization's {limit}; send it without a web search.", v),
    { limit: "limit" },
  ),
  rule(
    "errors.mayExceedSearch.project",
    (v) => t("errors.mayExceedSearch.project", "This request could exceed the project's {limit}; send it without a web search.", v),
    { limit: "limit" },
  ),
  rule(
    "errors.mayExceedSearch.member",
    (v) => t("errors.mayExceedSearch.member", "This request could exceed the member's {limit}; send it without a web search.", v),
    { limit: "limit" },
  ),
  rule(
    "errors.mayExceedSearch.group",
    (v) => t("errors.mayExceedSearch.group", "This request could exceed your group's {limit}; send it without a web search.", v),
    { limit: "limit" },
  ),
  rule("errors.mayExceedSearch.key", (v) => t("errors.mayExceedSearch.key", "This request could exceed this key's {limit}; send it without a web search.", v), {
    limit: "limit",
  }),
  rule(
    "errors.nearlyUsedUp.member",
    (v) => t("errors.nearlyUsedUp.member", "The member's {limit} is nearly used up by requests in progress; retry in a moment.", v),
    { limit: "limit" },
  ),
  rule("errors.nearlyUsedUp.key", (v) => t("errors.nearlyUsedUp.key", "This key's {limit} is nearly used up by requests in progress; retry in a moment.", v), {
    limit: "limit",
  }),
  rule(
    "errors.heldByVideos.project",
    (v) => t("errors.heldByVideos.project", "The project's {limit} is held by videos still being made; retry once they have ended.", v),
    { limit: "limit" },
  ),
  rule(
    "errors.heldByVideos.org",
    (v) => t("errors.heldByVideos.org", "The organization's {limit} is held by videos still being made; retry once they have ended.", v),
    { limit: "limit" },
  ),
  rule(
    "errors.heldByVideos.member",
    (v) => t("errors.heldByVideos.member", "The member's {limit} is held by videos still being made; retry once they have ended.", v),
    { limit: "limit" },
  ),
  rule(
    "errors.heldByVideos.key",
    (v) => t("errors.heldByVideos.key", "This key's {limit} is held by videos still being made; retry once they have ended.", v),
    { limit: "limit" },
  ),
  rule("errors.budgetResets.project", (v) => t("errors.budgetResets.project", "Budget used up: the project's {limit}; it resets at {time}.", v), {
    limit: "limit",
    time: "date",
  }),
  rule("errors.budgetResets.member", (v) => t("errors.budgetResets.member", "Budget used up: the member's {limit}; it resets at {time}.", v), {
    limit: "limit",
    time: "date",
  }),
  rule("errors.budgetResets.group", (v) => t("errors.budgetResets.group", "Budget used up: your group's {limit}; it resets at {time}.", v), {
    limit: "limit",
    time: "date",
  }),
  rule("errors.budgetResets.key", (v) => t("errors.budgetResets.key", "Budget used up: this key's {limit}; it resets at {time}.", v), {
    limit: "limit",
    time: "date",
  }),
  rule(
    "errors.budgetNoReset.project",
    (v) => t("errors.budgetNoReset.project", "Budget used up: the project's {limit}; it does not reset, so raise the limit to continue.", v),
    { limit: "limit" },
  ),
  rule("errors.budgetResets.org", (v) => t("errors.budgetResets.org", "Budget used up: the organization's {limit}; it resets at {time}.", v), {
    limit: "limit",
    time: "date",
  }),
  rule(
    "errors.budgetNoReset.org",
    (v) => t("errors.budgetNoReset.org", "Budget used up: the organization's {limit}; it does not reset, so raise the limit to continue.", v),
    { limit: "limit" },
  ),
  rule(
    "errors.budgetNoReset.member",
    (v) => t("errors.budgetNoReset.member", "Budget used up: the member's {limit}; it does not reset, so raise the limit to continue.", v),
    { limit: "limit" },
  ),
  rule(
    "errors.budgetNoReset.group",
    (v) => t("errors.budgetNoReset.group", "Budget used up: your group's {limit}; it does not reset, so raise the limit to continue.", v),
    { limit: "limit" },
  ),
  rule(
    "errors.budgetNoReset.key",
    (v) => t("errors.budgetNoReset.key", "Budget used up: this key's {limit}; it does not reset, so raise the limit to continue.", v),
    { limit: "limit" },
  ),
  rule("errors.unpricedFeature.project", (v) =>
    t("errors.unpricedFeature.project", "The project has a spend budget that can't price `{feature}`; ask an admin.", v),
  ),
  rule("errors.unpricedFeature.org", (v) =>
    t("errors.unpricedFeature.org", "The organization has a spend budget that can't price `{feature}`; ask an admin.", v),
  ),
  rule("errors.unpricedFeature.member", (v) =>
    t("errors.unpricedFeature.member", "The member has a spend budget that can't price `{feature}`; ask an admin.", v),
  ),
  rule("errors.unpricedFeature.key", (v) => t("errors.unpricedFeature.key", "This key has a spend budget that can't price `{feature}`; ask an admin.", v)),
  rule("errors.unpricedFeature.group", (v) =>
    t("errors.unpricedFeature.group", "Your group has a spend budget that can't price `{feature}`; ask an admin.", v),
  ),
  rule("errors.unpricedSearch.org", () =>
    t("errors.unpricedSearch.org", "The organization has a spend budget, so a web search needs a price in Models › Prices."),
  ),
  rule("errors.unpricedSearch.project", () =>
    t("errors.unpricedSearch.project", "The project has a spend budget, so a web search needs a price in Models › Prices."),
  ),
  rule("errors.unpricedSearch.member", () =>
    t("errors.unpricedSearch.member", "The member has a spend budget, so a web search needs a price in Models › Prices."),
  ),
  rule("errors.unpricedSearch.key", () => t("errors.unpricedSearch.key", "This key has a spend budget, so a web search needs a price in Models › Prices.")),
  rule("errors.unpricedSearch.group", () =>
    t("errors.unpricedSearch.group", "Your group has a spend budget, so a web search needs a price in Models › Prices."),
  ),
  rule("errors.uncappedSearch.org", (v) => t("errors.uncappedSearch.org", "The organization has a spend budget, so a web search needs `{cap}`.", v)),
  rule("errors.uncappedSearch.project", (v) => t("errors.uncappedSearch.project", "The project has a spend budget, so a web search needs `{cap}`.", v)),
  rule("errors.uncappedSearch.member", (v) => t("errors.uncappedSearch.member", "The member has a spend budget, so a web search needs `{cap}`.", v)),
  rule("errors.uncappedSearch.key", (v) => t("errors.uncappedSearch.key", "This key has a spend budget, so a web search needs `{cap}`.", v)),
  rule("errors.uncappedSearch.group", (v) => t("errors.uncappedSearch.group", "Your group has a spend budget, so a web search needs `{cap}`.", v)),
  rule("errors.hardBudgetsUnavailable", () =>
    t("errors.hardBudgetsUnavailable", "Kaeso cannot check this project's hard budgets right now; try again shortly."),
  ),
  rule("errors.playgroundConsoleOnly", () =>
    t("errors.playgroundConsoleOnly", "The Playground needs a console session; apps call models with a key on `/v1`."),
  ),
  rule("errors.playgroundListConsoleOnly", () =>
    t("errors.playgroundListConsoleOnly", "The Playground needs a console session; apps list models with a key on `/v1`."),
  ),
  rule("errors.conversationTooLarge", () => t("errors.conversationTooLarge", "The conversation is larger than Kaeso accepts.")),
  rule("errors.notResponsesRequest", () => t("errors.notResponsesRequest", "The request is not a Responses request Kaeso can read.")),
  rule("errors.uploadTooLarge", () => t("errors.uploadTooLarge", "The upload is larger than Kaeso accepts for this model.")),
  rule("errors.decisionTooLarge", () => t("errors.decisionTooLarge", "The decision request is larger than Kaeso accepts for this model.")),
  rule("errors.notSystemOneRequest", () => t("errors.notSystemOneRequest", "The request is not a System One request Kaeso can read.")),
  rule("errors.mediaUnreadable", () => t("errors.mediaUnreadable", "Kaeso can't read this request for the model; check its settings.")),
  rule("errors.videoNotYours", () => t("errors.videoNotYours", "No video of yours in this project has this id.")),
  rule("errors.videoVariant", () => t("errors.videoVariant", "`variant` must be `video`, `thumbnail` or `spritesheet`.")),
  rule("errors.videoNoSuchFile", () => t("errors.videoNoSuchFile", "The provider keeps no file of this kind for the video.")),
  rule("errors.playgroundVideoExpired", () => t("errors.playgroundVideoExpired", "The video's files expired; make the video again.")),
  rule("errors.playgroundVideoKeyReplaced", () =>
    t("errors.playgroundVideoKeyReplaced", "The provider key that started this video was replaced; start it again."),
  ),
  rule("errors.playgroundVideoNotReady", () => t("errors.playgroundVideoNotReady", "The video isn't ready for that yet; wait until it is completed.")),
  rule("errors.videoUnknownState", () => t("errors.videoUnknownState", "The provider did not say how the video stands; try again shortly.")),
  rule("errors.modelsUnavailable", () => t("errors.modelsUnavailable", "Kaeso cannot load this project's models right now; try again shortly.")),
  rule("errors.ambiguousModel", (v) => t("errors.ambiguousModel", "Several providers serve `{model}` here; name it as `provider/{model}`.", v)),
  rule("errors.modelNotAllowed", (v) => t("errors.modelNotAllowed", "The model `{model}` is not among the models you may use in this project.", v)),
  rule("errors.modelUnserved", (v) => t("errors.modelUnserved", "{provider} does not serve `{model}` to this project's key; check the key's access.", v)),
  rule("errors.modelCannotTake", () => t("errors.modelCannotTake", "The model cannot take this request as it is; check its settings.")),
  rule("errors.budgetsUnavailable", () => t("errors.budgetsUnavailable", "Kaeso cannot check this project's budgets right now; try again shortly.")),
  rule("errors.limitRefused", () => t("errors.limitRefused", "A limit of this project refused the request; try again later.")),
  rule("errors.noProviderKey", (v) => t("errors.noProviderKey", "No provider key for {provider} is set up for this project; an org admin can add one.", v)),
  rule("errors.providerKeyUnavailable", () => t("errors.providerKeyUnavailable", "Kaeso cannot load the project's provider key right now; try again shortly.")),
  rule("errors.providerTimeout", () => t("errors.providerTimeout", "The provider did not answer in time; send the request again.")),
  rule("errors.providerUnreachable", () => t("errors.providerUnreachable", "Kaeso cannot reach the provider right now; try again shortly.")),
  rule("errors.providerUnreadable", () => t("errors.providerUnreadable", "The provider's answer could not be read; try again.")),
  rule("errors.restarting", () => t("errors.restarting", "Kaeso is restarting and ended this request; send it again.")),
  rule("errors.contextTooLong", () => t("errors.contextTooLong", "The conversation is longer than the model's context window.")),
  rule("errors.contentFiltered", () => t("errors.contentFiltered", "The provider's content filter refused the request.")),
  rule("errors.providerTooLarge", () => t("errors.providerTooLarge", "The provider refused the request as too large.")),
  rule("errors.providerInvalid", () => t("errors.providerInvalid", "The provider refused the request as invalid; check the model's settings.")),
  rule("errors.providerNotFound", () => t("errors.providerNotFound", "The provider did not find something the request names; check the model and its ids.")),
  rule("errors.providerKeyRefused", () => t("errors.providerKeyRefused", "The provider refused the project's provider key; an org admin can replace it.")),
  rule("errors.providerKeyNotAllowed", () =>
    t("errors.providerKeyNotAllowed", "The provider doesn't allow this request with the project's key; an org admin can check it."),
  ),
  rule("errors.providerBilling", () => t("errors.providerBilling", "The provider refused the request for billing reasons; check the provider account.")),
  rule("errors.providerRateLimited", () => t("errors.providerRateLimited", "The provider is rate limiting the provider key; try again shortly.")),
  rule("errors.providerOverloaded", () => t("errors.providerOverloaded", "The provider is overloaded right now; try again shortly.")),
  rule("errors.providerFailed", () => t("errors.providerFailed", "The provider failed to answer; try again shortly.")),
  rule("errors.notFound.update", () => t("errors.notFound.update", "No such update, or you cannot see it.")),
  rule(
    "errors.unknownKeysThrottled",
    (v) => t("errors.unknownKeysThrottled", "Too many requests with unknown API keys from your address; try again in {wait}.", v),
    {
      wait: "wait",
    },
  ),
  rule("errors.apiKeyInvalid", () => t("errors.apiKeyInvalid", "This API key is not valid; check that it is complete and current.")),
  rule("errors.apiKeyDisabled", () => t("errors.apiKeyDisabled", "This API key is disabled; a project admin can enable it again.")),
  rule("errors.apiKeyArchived", () => t("errors.apiKeyArchived", "This API key was archived and no longer works.")),
  rule("errors.apiKeyExpired", () => t("errors.apiKeyExpired", "This API key has expired.")),
  rule("errors.apiKeyOrgDeleting", () => t("errors.apiKeyOrgDeleting", "This organization is scheduled for deletion; its keys no longer work.")),
  rule("errors.apiKeyProjectArchived", () => t("errors.apiKeyProjectArchived", "This key's project is archived; its keys no longer work.")),
  rule("errors.apiKeyOwnerInactive", () => t("errors.apiKeyOwnerInactive", "The account or service account this key belongs to is no longer active.")),
  rule("errors.limitsUnavailable", () => t("errors.limitsUnavailable", "Kaeso cannot check this project's limits right now; try again shortly.")),
  rule("errors.inviteMaxProjects", (v) => t("errors.inviteMaxProjects", "An invitation can name at most {max} projects.", v), { max: "number" }),
  rule("errors.inviteProjectTwice", () => t("errors.inviteProjectTwice", "Each project can be named only once.")),
  rule("errors.fieldInvisibleCharacters", (v) => t("errors.fieldInvisibleCharacters", "`{name}` can't contain line breaks or invisible characters.", v)),
  rule("errors.logDeletionsWaiting", (v) => t("errors.logDeletionsWaiting", "{count} log deletions are still waiting; try again once they have run.", v), {
    count: "number",
  }),
  rule("errors.ifMatchForm", () => t("errors.ifMatchForm", "`If-Match` must be an entity tag from `ETag`, such as “3”.")),
  rule("errors.updates.noUpdater", () => t("errors.updates.noUpdater", "The updater isn't installed; update this install by hand.")),
  rule("errors.updates.notNewest", () => t("errors.updates.notNewest", "A newer release is offered now; update to that one.")),
  rule("errors.updates.manualSteps", () => t("errors.updates.manualSteps", "This release needs steps by hand; follow the upgrade guide.")),
  rule("errors.updates.updaterOutdated", () => t("errors.updates.updaterOutdated", "The updater is too old for this release; update it by hand first.")),
  rule("errors.updates.alreadyRunning", () => t("errors.updates.alreadyRunning", "An update is already running; wait for it to finish.")),
  rule("errors.updates.updaterBusy", () => t("errors.updates.updaterBusy", "The updater is busy with another update; try again later.")),
  rule("errors.updates.updaterRefused", () => t("errors.updates.updaterRefused", "The updater refused the update; nothing was changed.")),
  rule("errors.updates.hourRange", () => t("errors.updates.hourRange", "Choose an hour from 0 to 23.")),
  rule("errors.unknownTimeZone", (v) => t("errors.unknownTimeZone", "`{param}` isn't a known time zone; choose one such as `Europe/Berlin`.", v)),
  rule("errors.updates.updaterUnreachable", () => t("errors.updates.updaterUnreachable", "The updater couldn't be reached; nothing was changed.")),
  rule("errors.model.generationOnly", (v) => t("errors.model.generationOnly", "The model `{model}` is a generation model; it cannot create embeddings.", v)),
  rule("errors.model.endpoint", (v) => t("errors.model.endpoint", "The model `{model}` cannot serve this endpoint.", v)),
  rule("errors.model.noTokenCount", (v) =>
    t("errors.model.noTokenCount", "The model `{model}` cannot count tokens, and Kaeso can't estimate audio or video.", v),
  ),
  rule("errors.model.embeddingsOnly", (v) => t("errors.model.embeddingsOnly", "The model `{model}` is an embeddings model; it cannot generate text.", v)),
  rule("errors.model.noText", (v) => t("errors.model.noText", "The model `{model}` does not produce text.", v)),
  rule("errors.model.noAudioOutput", (v) => t("errors.model.noAudioOutput", "The model `{model}` does not produce audio.", v)),
  rule("errors.model.noImageOutput", (v) => t("errors.model.noImageOutput", "The model `{model}` does not produce images.", v)),
  rule("errors.model.noVideoOutput", (v) => t("errors.model.noVideoOutput", "The model `{model}` does not make videos.", v)),
  rule("errors.model.noImages", (v) => t("errors.model.noImages", "The model `{model}` does not accept images.", v)),
  rule("errors.model.noPdf", (v) => t("errors.model.noPdf", "The model `{model}` does not accept PDF documents.", v)),
  rule("errors.model.noAudio", (v) => t("errors.model.noAudio", "The model `{model}` does not accept audio.", v)),
  rule("errors.model.noVideo", (v) => t("errors.model.noVideo", "The model `{model}` does not accept video.", v)),
  rule("errors.model.notDecisionModel", (v) =>
    t("errors.model.notDecisionModel", "The model `{model}` is a generation model; it can't answer decision questions.", v),
  ),
  rule("errors.model.decisionOnly", (v) =>
    t("errors.model.decisionOnly", "The model `{model}` is a decision model; send it to `/v1/decisions` or `/v1/systemone`.", v),
  ),
  rule("errors.model.rerankOnly", (v) => t("errors.model.rerankOnly", "The model `{model}` is a rerank model; send it to `/v1/rerank`.", v)),
  rule("errors.model.transcriptionOnly", (v) =>
    t("errors.model.transcriptionOnly", "The model `{model}` is a transcription model; send it to `/v1/audio/transcriptions`.", v),
  ),
  rule("errors.model.transcriptionNeedsAudio", (v) => t("errors.model.transcriptionNeedsAudio", "The model `{model}` only transcribes; send it audio.", v)),
  rule("errors.model.transcriptionNoTokenCount", (v) => t("errors.model.transcriptionNoTokenCount", "The model `{model}` cannot count tokens.", v)),
  rule("errors.model.generationNoRerank", (v) =>
    t("errors.model.generationNoRerank", "The model `{model}` is a generation model; it cannot rerank documents.", v),
  ),
  rule("errors.model.embeddingsNoRerank", (v) =>
    t("errors.model.embeddingsNoRerank", "The model `{model}` is an embeddings model; it cannot rerank documents.", v),
  ),
  rule("errors.model.questionType", (v) => t("errors.model.questionType", "The model `{model}` does not answer {type} questions.", v)),
  rule("errors.model.maxQuestions", (v) => t("errors.model.maxQuestions", "The model `{model}` answers at most {max} questions per request.", v)),
  rule("errors.model.maxOptions", (v) => t("errors.model.maxOptions", "The model `{model}` takes at most {max} options per choice question.", v)),
  rule("errors.model.maxLevels", (v) => t("errors.model.maxLevels", "The model `{model}` takes at most {max} levels per score question.", v)),
  rule("errors.model.maxImages", (v) => t("errors.model.maxImages", "The model `{model}` takes at most {max} images per request.", v)),
  rule("errors.model.noTools", (v) => t("errors.model.noTools", "The model `{model}` does not support tool calling.", v)),
  rule(
    "errors.model.forcedTool",
    (v) => t("errors.model.forcedTool", "The model `{model}` does not accept {choice}; send `auto` and name the tool in the prompt.", v),
    { choice: "toolChoice" },
  ),
  rule("errors.model.noStructured", (v) => t("errors.model.noStructured", "The model `{model}` does not support structured output (a JSON schema).", v)),
  rule("errors.model.noReasoning", (v) => t("errors.model.noReasoning", "The model `{model}` does not support reasoning.", v)),
  rule(
    "errors.model.budgetAtLeast",
    (v) => t("errors.model.budgetAtLeast", "A `budget_tokens` of {budget} means `{effort}`; `{model}` needs at least {min}.", v),
    { budget: "number", min: "number" },
  ),
  rule(
    "errors.model.budgetBelow",
    (v) => t("errors.model.budgetBelow", "A `budget_tokens` of {budget} means `{effort}`; `{model}` needs less than {max}.", v),
    { budget: "number", max: "number" },
  ),
  rule("errors.model.budgetOff", (v) => t("errors.model.budgetOff", "A `budget_tokens` of {budget} means `{effort}`; `{model}` needs `thinking` off.", v), {
    budget: "number",
  }),
  rule(
    "errors.model.effortLevels",
    (v) => t("errors.model.effortLevels", "The model `{model}` supports the effort levels {levels}; `{effort}` is not one of them.", v),
    { levels: "codeList" },
  ),
  rule("errors.modelApi.logContentHeader", () =>
    t("errors.modelApi.logContentHeader", "The header `kaeso-log-content` takes only `off`, which keeps this request's content out of the request log."),
  ),
  rule("errors.modelApi.tagsHeader", () =>
    t("errors.modelApi.tagsHeader", "The header `kaeso-tags` takes up to 10 comma-separated tags of 1 to 64 lowercase letters, digits, `.`, `_`, `:` or `-`."),
  ),
  rule("errors.modelApi.timeoutHeader", () =>
    t("errors.modelApi.timeoutHeader", "The header `kaeso-timeout` must be a whole number of seconds from 1 to 3600."),
  ),
  rule("errors.modelApi.noThreads", () => t("errors.modelApi.noThreads", "Kaeso keeps no message threads; send the whole conversation without `thread`.")),
  rule("errors.modelApi.unkeptReasoning", (v) =>
    t(
      "errors.modelApi.unkeptReasoning",
      "Kaeso no longer keeps the reasoning `{id}` points to; send the items themselves in `input`, as SDKs do with `store: false`.",
      v,
    ),
  ),
  rule("errors.modelApi.unkeptText", (v) =>
    t(
      "errors.modelApi.unkeptText",
      "Kaeso no longer keeps the text `{id}` points to; send the items themselves in `input`, as SDKs do with `store: false`.",
      v,
    ),
  ),
  rule("errors.modelApi.textNotKept", (v) =>
    t(
      "errors.modelApi.textNotKept",
      "Kaeso keeps the text `{id}` points to only where the project allows responses stored at the provider; send the items themselves in `input`, as SDKs do with `store: false`.",
      v,
    ),
  ),
  rule("errors.modelApi.itemReference", () =>
    t(
      "errors.modelApi.itemReference",
      "`item_reference` items point to state Kaeso does not keep; send the items themselves in `input`, as SDKs do with `store: false`.",
    ),
  ),
  rule("errors.modelApi.keptTextOnly", (v) =>
    t(
      "errors.modelApi.keptTextOnly",
      "Kaeso keeps only the text before a tool call, not the message `{id}` points to; send the items themselves in `input`, as SDKs do with `store: false`.",
      v,
    ),
  ),
  rule("errors.modelApi.notCached", () =>
    t("errors.modelApi.notCached", "No cached reply answers this request, and `only-if-cached` keeps it from the provider."),
  ),
  rule("errors.modelApi.ambiguous", (v) =>
    t(
      "errors.modelApi.ambiguous",
      "The model name `{model}` is served by several providers in this project ({providers}). Use a prefixed name such as `{provider}/{model}`.",
      v,
    ),
  ),
  rule("errors.modelApi.sendKey", () =>
    t("errors.modelApi.sendKey", "Send a Kaeso API key as `Authorization: Bearer <key>`, `x-api-key`, `x-goog-api-key` or `xi-api-key`."),
  ),
  rule("errors.modelApi.geminiParameter", (v) =>
    t("errors.modelApi.geminiParameter", "Kaeso doesn't take the query parameter `{name}` on Gemini calls; remove it.", v),
  ),
  rule("errors.modelApi.geminiMethod", (v) => t("errors.modelApi.geminiMethod", "Kaeso doesn't serve the Gemini method `{method}`.", v)),
  rule("errors.modelApi.geminiNameMethod", () =>
    t("errors.modelApi.geminiNameMethod", "Name a model and a method, such as `gemini-3.5-flash:generateContent`."),
  ),
  rule("errors.modelApi.geminiAltValue", (v) =>
    t("errors.modelApi.geminiAltValue", "Kaeso streams Gemini replies as server-sent events only, not as `alt={value}`; send `alt=sse`.", v),
  ),
  rule("errors.modelApi.geminiAltMissing", () =>
    t("errors.modelApi.geminiAltMissing", "Kaeso streams Gemini replies as server-sent events only; add `alt=sse` to the URL."),
  ),
  rule("errors.modelApi.keysUnavailable", () => t("errors.modelApi.keysUnavailable", "Kaeso cannot check API keys right now. Try again shortly.")),
  rule("errors.modelApi.platformKey", () =>
    t("errors.modelApi.platformKey", "Org platform keys manage Kaeso through the Platform API and cannot call models. Use a project API key."),
  ),
  rule("errors.modelApi.keyCallsNoModels", () => t("errors.modelApi.keyCallsNoModels", "This API key can't call models. Create one that can.")),
  // An older gateway says it with these words.
  rule("errors.modelApi.platformOnly", () =>
    t("errors.modelApi.platformOnly", "This API key has Platform API access only. Create a key with inference access to call models."),
  ),
  rule("errors.modelApi.noRequestRight", () =>
    t("errors.modelApi.noRequestRight", "The owner of this API key may not call models in its project (the right `api.request` is missing)."),
  ),
  rule("errors.modelApi.modelsUnavailable", () =>
    t("errors.modelApi.modelsUnavailable", "Kaeso cannot load this project's models right now. Try again shortly."),
  ),
  rule("errors.guardrails.blockedBecause", (v) => t("errors.guardrails.blockedBecause", "The guardrail `{name}` blocked this request: {reason}", v)),
  rule("errors.guardrails.blocked", (v) => t("errors.guardrails.blocked", "The guardrail `{name}` blocked this request.", v)),
  rule("errors.guardrails.replyBlockedBecause", (v) =>
    t("errors.guardrails.replyBlockedBecause", "The guardrail `{name}` blocked the model's reply: {reason}", v),
  ),
  rule("errors.guardrails.replyBlocked", (v) => t("errors.guardrails.replyBlocked", "The guardrail `{name}` blocked the model's reply.", v)),
  rule("errors.guardrails.unchecked", (v) =>
    t("errors.guardrails.unchecked", "The guardrail `{name}` could not check this request, so Kaeso refused it; try again shortly.", v),
  ),
  rule("errors.guardrails.unloaded", () => t("errors.guardrails.unloaded", "Kaeso cannot load this project's guardrails right now. Try again shortly.")),
  rule("errors.guardrails.playgroundUnchecked", () =>
    t("errors.guardrails.playgroundUnchecked", "A guardrail of this project could not check the request; try again shortly."),
  ),
  rule("errors.guardrails.playgroundBlocked", () => t("errors.guardrails.playgroundBlocked", "A guardrail of this project blocked the request.")),
  rule("errors.guardrails.urlHost", () => t("errors.guardrails.urlHost", "`url` must be a full URL with a host, such as `https://guardrail.example.com`.")),
  rule("errors.guardrails.urlCredentials", () => t("errors.guardrails.urlCredentials", "`url` can't hold a user name or password.")),
  rule("errors.guardrails.timeout", () => t("errors.guardrails.timeout", "`timeout_ms` must be from 100 to 10000 milliseconds.")),
  rule("errors.guardrails.phases", () => t("errors.guardrails.phases", "`phases` must name `request`, `reply` or both.")),
  rule("errors.guardrails.notOrgGuardrail", (v) => t("errors.guardrails.notOrgGuardrail", "`{id}` is not a guardrail of this organization.", v)),
  rule("errors.guardrails.twice", (v) => t("errors.guardrails.twice", "`{id}` is in the list twice.", v)),
  rule("errors.guardrails.testNeedsReply", () => t("errors.guardrails.testNeedsReply", "A test of the `reply` phase needs a `reply`.")),
  rule("errors.guardrails.testReplyChat", () => t("errors.guardrails.testReplyChat", "Only chat replies are checked; test the `reply` phase with `chat`.")),
  rule("errors.guardrails.urlOnlyHttp", () => t("errors.guardrails.urlOnlyHttp", "`url` is only for guardrails of kind `http`.")),
  rule("errors.guardrails.rulesOnlyRules", () => t("errors.guardrails.rulesOnlyRules", "`rules` is only for guardrails of kind `rules`.")),
  rule("errors.guardrails.rulesNeeded", () => t("errors.guardrails.rulesNeeded", "Guardrails of kind `rules` need `rules`.")),
  rule("errors.guardrails.urlNeeded", () => t("errors.guardrails.urlNeeded", "Guardrails of kind `http` need a `url`.")),
  rule("errors.guardrails.rulesRequestsOnly", () => t("errors.guardrails.rulesRequestsOnly", "Built-in rules check requests only; leave out `phases`.")),
  rule("errors.guardrails.rulesEmpty", () => t("errors.guardrails.rulesEmpty", "`rules` needs a detector or a custom pattern.")),
  rule("errors.guardrails.tooManyPatterns", () => t("errors.guardrails.tooManyPatterns", "`rules.custom` takes at most 20 patterns.")),
  rule("errors.guardrails.patternName", (v) =>
    t("errors.guardrails.patternName", "Pattern {n} needs a name of lowercase letters, digits and `_` that no detector uses.", v),
  ),
  rule("errors.guardrails.patternRepeated", (v) => t("errors.guardrails.patternRepeated", "Pattern {n} repeats the name of an earlier one.", v)),
  rule("errors.guardrails.patternLength", (v) => t("errors.guardrails.patternLength", "Pattern {n} must be 1 to 500 characters.", v)),
  rule("errors.guardrails.patternInvalid", (v) => t("errors.guardrails.patternInvalid", "Pattern {n} isn't a regular expression Kaeso can compile.", v)),
  rule("errors.guardrails.noSecret", () => t("errors.guardrails.noSecret", "Built-in rules have no signing secret.")),
  rule("errors.guardrails.sampleTooLong", () => t("errors.guardrails.sampleTooLong", "`text` takes at most 100000 characters.")),
  rule("errors.notFound.guardrail", () => t("errors.notFound.guardrail", "No such guardrail, or you cannot see it.")),
  rule("errors.modelApi.retiredFor", (v) =>
    t("errors.modelApi.retiredFor", "The model `{model}` was retired on {date}; its provider recommends `{replacement}`.", v),
  ),
  rule("errors.modelApi.retiredOn", (v) => t("errors.modelApi.retiredOn", "The model `{model}` was retired on {date}.", v)),
  rule("errors.modelApi.retiredRecommends", (v) =>
    t("errors.modelApi.retiredRecommends", "The model `{model}` is retired; its provider recommends `{replacement}`.", v),
  ),
  rule("errors.modelApi.retired", (v) => t("errors.modelApi.retired", "The model `{model}` is retired.", v)),
  rule("errors.modelApi.retiredNoneOn", (v) =>
    t("errors.modelApi.retiredNoneOn", "The model `{model}` was retired on {date}; its provider names no replacement still served.", v),
  ),
  rule("errors.modelApi.retiredNone", (v) =>
    t("errors.modelApi.retiredNone", "The model `{model}` is retired; its provider names no replacement still served.", v),
  ),
  rule("errors.lifecycle.noReplacement", (v) =>
    t("errors.lifecycle.noReplacement", "KPMR names no served replacement for `{model}`, so it can't be moved.", v),
  ),
  rule("errors.lifecycle.replacementNotListed", (v) =>
    t("errors.lifecycle.replacementNotListed", "The replacement `{model}` isn't in KPMR, so it can't be added.", v),
  ),
  rule("errors.lifecycle.addedMeanwhile", (v) => t("errors.lifecycle.addedMeanwhile", "The catalogue got `{model}` meanwhile; try again.", v)),
  rule("errors.lifecycle.notRetiring", () => t("errors.lifecycle.notRetiring", "No model of this project is retired or has a shutdown date with that id.")),
  rule("errors.lines.delayDays", () => t("errors.lines.delayDays", "`delay_days` must be 1 to 30 with the `delay` policy, and absent otherwise.")),
  rule("errors.lines.noProvider", () => t("errors.lines.noProvider", "This organization has no built-in provider by that name; add one under Providers.")),
  rule("errors.lines.unknown", (v) => t("errors.lines.unknown", "KPMR has no line `{line}` for `{provider}`.", v)),
  rule("errors.lines.nothingToMove", () => t("errors.lines.nothingToMove", "The line points where KPMR does; there is nothing to move to.")),
  rule("errors.lines.nothingWaits", () => t("errors.lines.nothingWaits", "No move waits for this line.")),
  rule("errors.lines.noPrevious", () => t("errors.lines.noPrevious", "The line has no earlier model to go back to.")),
  rule("errors.lines.heldNoKey", (v) =>
    t("errors.lines.heldNoKey", "No provider key for `{provider}` is set up for this project, so the line stays on `{model}`.", v),
  ),
  rule("errors.lines.heldAccess", (v) =>
    t("errors.lines.heldAccess", "Some keys or members may call `{line}` but not `{to}`, so the line stays on `{model}`.", v),
  ),
  rule("errors.notFound.modelLine", () => t("errors.notFound.modelLine", "No such model line, or you cannot see it.")),
  rule("errors.modelApi.noSuchModel", (v) => t("errors.modelApi.noSuchModel", "The model `{model}` does not exist or this key may not use it.", v)),
  rule(
    "errors.modelApi.spelledLike",
    (v) => t("errors.modelApi.spelledLike", "The model `{model}` does not exist or this key may not use it; it could mean {aliases}.", v),
    { aliases: "codeOr" },
  ),
  rule("errors.modelApi.noRoute", (v) => t("errors.modelApi.noRoute", "Kaeso does not serve `{path}`.", v)),
  rule("errors.modelApi.method", (v) => t("errors.modelApi.method", "`{path}` does not accept `{method}` requests.", v)),
  rule("errors.modelApi.restarting", () => t("errors.modelApi.restarting", "Kaeso is restarting and ended this request. Send it again.")),
  rule("errors.modelApi.appClosed", () => t("errors.modelApi.appClosed", "The app closed the connection before the reply was complete.")),
  rule("errors.modelApi.evalCancelled", () => t("errors.modelApi.evalCancelled", "The eval was cancelled before the reply was complete.")),
  rule("errors.modelApi.routeStoppedWaiting", () =>
    t("errors.modelApi.routeStoppedWaiting", "The route stopped waiting for the label after its step's timeout."),
  ),
  rule("errors.modelApi.appStalled", () => t("errors.modelApi.appStalled", "The app stopped reading the stream for too long; Kaeso ended it.")),
  rule(
    "errors.modelApi.timeout",
    (v) => t("errors.modelApi.timeout", "The provider did not answer in time ({stage}). Kaeso does not retry; try again or raise the model's timeout.", v),
    { stage: "timeoutStage" },
  ),
  rule("errors.modelApi.unreachable", () => t("errors.modelApi.unreachable", "Kaeso cannot reach the provider. Try again shortly.")),
  rule("errors.modelApi.transfer", () => t("errors.modelApi.transfer", "The connection to the provider failed before the response was complete.")),
  rule("errors.modelApi.prepare", () => t("errors.modelApi.prepare", "Kaeso cannot prepare the call to the provider.")),
  rule("errors.modelApi.responseTooLarge", () => t("errors.modelApi.responseTooLarge", "The provider's response is larger than this install accepts.")),
  rule("errors.modelApi.storedResponseNotFound", (v) => t("errors.modelApi.storedResponseNotFound", "No response found with id '{id}'.", v)),
  rule("errors.modelApi.storedResponsesUnavailable", () =>
    t("errors.modelApi.storedResponsesUnavailable", "Kaeso cannot read its stored responses right now. Try again shortly."),
  ),
  rule("errors.batches.fileNotFound", (v) => t("errors.batches.fileNotFound", "No file found with id '{id}'.", v)),
  rule("errors.batches.batchNotFound", (v) => t("errors.batches.batchNotFound", "No batch found with id '{id}'.", v)),
  rule("errors.batches.unavailable", () => t("errors.batches.unavailable", "Kaeso cannot read its batches right now. Try again shortly.")),
  rule("errors.batches.notKept", () =>
    t("errors.batches.notKept", "Kaeso started the batch but cannot keep track of it, so it was cancelled; requests that ran until then are billed."),
  ),
  rule("errors.batches.replaced", () => t("errors.batches.replaced", "The provider key this file or batch lives under was replaced, so Kaeso can't reach it.")),
  rule("errors.batches.unreadable", () => t("errors.batches.unreadable", "The provider answered in a form Kaeso can't read.")),
  rule("errors.batches.tooManyLines", (v) => t("errors.batches.tooManyLines", "A batch file holds at most {MAX_LINES} requests.", v)),
  rule("errors.batches.customIdUsed", (v) => t("errors.batches.customIdUsed", "`custom_id` `{custom_id}` is used before.", v)),
  rule("errors.batches.methodPost", () => t("errors.batches.methodPost", "`method` must be `POST`.")),
  rule("errors.batches.url", (v) =>
    t("errors.batches.url", "`url` `{url}` isn't one Kaeso runs batches of: `/v1/chat/completions`, `/v1/responses` or `/v1/embeddings`.", v),
  ),
  rule("errors.batches.bodyObject", () => t("errors.batches.bodyObject", "`body` must be an object.")),
  rule("errors.batches.empty", () => t("errors.batches.empty", "The file holds no requests.")),
  rule("errors.batches.alias", (v) => t("errors.batches.alias", "`{model}` is an alias; a batch names one model.", v)),
  rule("errors.batches.providerNoBatches", (v) => t("errors.batches.providerNoBatches", "{provider} runs no batches Kaeso can send.", v)),
  rule("errors.batches.format", (v) => t("errors.batches.format", "`{model}` isn't served in this endpoint's format; Kaeso doesn't translate batches yet.", v)),
  rule("errors.batches.tooLarge", () => t("errors.batches.tooLarge", "The file is larger than this install accepts.")),
  rule("errors.batches.multipart", (v) => t("errors.batches.multipart", "Send the file as `multipart/form-data`: {e}.", v)),
  rule("errors.batches.form", (v) => t("errors.batches.form", "The form can't be read: {e}.", v)),
  rule("errors.batches.purpose", () => t("errors.batches.purpose", "Kaeso takes files with the purpose `batch` only.")),
  rule("errors.batches.noFile", () => t("errors.batches.noFile", "The form has no `file`.")),
  rule("errors.batches.bodyJson", () => t("errors.batches.bodyJson", "The body must be a JSON object.")),
  rule("errors.batches.endpoint", (v) => t("errors.batches.endpoint", "The file's requests ask for `{endpoint}`; give that `endpoint`.", v)),
  rule("errors.batches.window", () => t("errors.batches.window", "`completion_window` must be `24h`.")),
  rule("errors.batches.after", () => t("errors.batches.after", "`after` isn't a batch id.")),
  rule("errors.batches.limit", () => t("errors.batches.limit", "`limit` must be 1 to 100.")),
  rule("errors.batches.guardrailReplies", () =>
    t("errors.batches.guardrailReplies", "This project's guardrails check replies, which batches skip; send the requests one by one."),
  ),
  rule("errors.batches.guardrailsUnchecked", () =>
    t("errors.batches.guardrailsUnchecked", "The project's guardrails haven't checked this file; upload it again so they do."),
  ),
  rule("errors.messageBatches.notFound", (v) => t("errors.messageBatches.notFound", "No Message Batch found with id '{id}'.", v)),
  rule("errors.messageBatches.stillProcessing", () =>
    t("errors.messageBatches.stillProcessing", "This batch is still processing; its results are ready once it has ended."),
  ),
  rule("errors.messageBatches.deleteRunning", () =>
    t("errors.messageBatches.deleteRunning", "This batch is still processing; cancel it, then delete it once it has ended."),
  ),
  rule("errors.messageBatches.stillRecording", () =>
    t("errors.messageBatches.stillRecording", "Kaeso is still recording this batch's results; try again shortly."),
  ),
  rule("errors.messageBatches.noModel", (v) => t("errors.messageBatches.noModel", "No model `{model}` is available to this key.", v)),
  rule("errors.messageBatches.providerNoBatches", (v) =>
    t("errors.messageBatches.providerNoBatches", "{provider} runs no Message Batches Kaeso can send; Kaeso runs them for Anthropic's models.", v),
  ),
  rule("errors.messageBatches.accountSignIn", (v) =>
    t("errors.messageBatches.accountSignIn", "This project's {provider} key is an account sign-in, which runs no batches.", v),
  ),
  rule("errors.messageBatches.format", () =>
    t("errors.messageBatches.format", "This model isn't served in Anthropic's format; Kaeso doesn't translate batches yet."),
  ),
  rule("errors.messageBatches.guardrails", () =>
    t("errors.messageBatches.guardrails", "This project's guardrails can't check a batch; send its requests one by one."),
  ),
  rule("errors.messageBatches.noRequest", () => t("errors.messageBatches.noRequest", "`requests` holds no Messages request.")),
  rule("errors.messageBatches.oneModel", (v) =>
    t("errors.messageBatches.oneModel", "It names another model than the first request, `{model}`; a batch runs one model.", v),
  ),
  rule("errors.messageBatches.cursor", (v) => t("errors.messageBatches.cursor", "`{param}` isn't a Message Batch id.", v)),
  rule("errors.modelApi.keyRefused", () =>
    t("errors.modelApi.keyRefused", "The provider refused this project's provider key. Ask an organization admin to check it under Providers."),
  ),
  rule("errors.modelApi.entraRoleRefused", () =>
    t(
      "errors.modelApi.entraRoleRefused",
      "Azure refused this project's Microsoft Entra ID service principal. It needs the Cognitive Services OpenAI User role on the resource; ask an organization admin to check it under Providers.",
    ),
  ),
  rule("errors.modelApi.entraRefused", () =>
    t(
      "errors.modelApi.entraRefused",
      "Microsoft Entra ID refused the service principal of this project's Azure key, so it is signed out. Ask an organization admin to replace it under Providers.",
    ),
  ),
  rule("errors.modelApi.entraUnavailable", () =>
    t("errors.modelApi.entraUnavailable", "Kaeso can't get an access token from Microsoft Entra ID right now. Try again shortly."),
  ),
  rule("errors.modelApi.permissionRefused", () =>
    t(
      "errors.modelApi.permissionRefused",
      "The provider doesn't allow this request with this project's provider key, for example for this model, plan or region. Ask an organization admin to check it under Providers.",
    ),
  ),
  rule("errors.modelApi.accountRefused", () =>
    t(
      "errors.modelApi.accountRefused",
      "The provider refused this project's provider key for billing or quota reasons. Ask an organization admin to check it under Providers.",
    ),
  ),
  rule("errors.modelApi.accountSignedOut", (v) =>
    t(
      "errors.modelApi.accountSignedOut",
      "The {product} account of this project's {provider} key is signed out. Ask an organization admin to sign in again under Providers.",
      v,
    ),
  ),
  rule("errors.modelApi.accountNoEmbeddings", (v) =>
    t("errors.modelApi.accountNoEmbeddings", "A {product} account can't create embeddings. Use an API key for {provider} in this project instead.", v),
  ),
  rule("errors.modelApi.accountNoTokenCount", (v) =>
    t("errors.modelApi.accountNoTokenCount", "A {product} account can't count tokens. Use an API key for {provider} in this project instead.", v),
  ),
  rule("errors.modelApi.accountNoEndpoint", (v) =>
    t("errors.modelApi.accountNoEndpoint", "A {product} account can't serve this endpoint. Use an API key for {provider} in this project instead.", v),
  ),
  rule("errors.modelApi.accountNoImages", (v) =>
    t("errors.modelApi.accountNoImages", "A {product} account can't make images. Use an API key for {provider} in this project instead.", v),
  ),
  rule("errors.modelApi.accountNoSpeech", (v) =>
    t("errors.modelApi.accountNoSpeech", "A {product} account can't create speech. Use an API key for {provider} in this project instead.", v),
  ),
  rule("errors.modelApi.accountNoTranscription", (v) =>
    t("errors.modelApi.accountNoTranscription", "A {product} account can't transcribe audio. Use an API key for {provider} in this project instead.", v),
  ),
  rule("errors.modelApi.accountNoDecisions", (v) =>
    t("errors.modelApi.accountNoDecisions", "A {product} account can't make decisions. Use an API key for {provider} in this project instead.", v),
  ),
  rule("errors.modelApi.planUsageLimit", (v) =>
    t(
      "errors.modelApi.planUsageLimit",
      "Your {product} plan has reached a usage limit, or Kaeso has used up its share of the plan. See when it resets, or change Kaeso's share, at {url}.",
      v,
    ),
  ),
  rule("errors.modelApi.accountNoApiAccess", (v) =>
    t(
      "errors.modelApi.accountNoApiAccess",
      "The {product} plan of this project's {provider} key has no API access. Ask an organization admin to add an API key under Providers.",
      v,
    ),
  ),
  rule("errors.modelApi.translateUnavailable", () =>
    t("errors.modelApi.translateUnavailable", "Kaeso cannot translate this request right now. Try again shortly."),
  ),
  rule("errors.modelApi.translatingBusy", () => t("errors.modelApi.translatingBusy", "Kaeso is busy translating other requests; try again shortly.")),
  rule("errors.modelApi.answersBusy", () => t("errors.modelApi.answersBusy", "Kaeso is busy reading other providers' answers; try again shortly.")),
  rule("errors.modelApi.unserved", (v) =>
    t(
      "errors.modelApi.unserved",
      "{provider} does not serve the model `{model}` to this project's provider key; check the key's access to it, or remove the model from the catalogue.",
      v,
    ),
  ),
  rule("errors.modelApi.bodyTimeout", () => t("errors.modelApi.bodyTimeout", "The request body did not arrive in time; send it again.")),
  rule("errors.modelApi.bodyBrokeOff", () => t("errors.modelApi.bodyBrokeOff", "The request body broke off before it was complete; send it again.")),
  rule("errors.modelApi.bodyTooLarge", (v) => t("errors.modelApi.bodyTooLarge", "The request body is larger than {limit} bytes.", v), { limit: "number" }),
  rule(
    "errors.modelApi.bodyTooLargeDecoded",
    (v) => t("errors.modelApi.bodyTooLargeDecoded", "The request body is larger than {limit} bytes once decoded.", v),
    { limit: "number" },
  ),
  rule("errors.modelApi.bodyNotDecodable", (v) =>
    t("errors.modelApi.bodyNotDecodable", "The request body is not valid `{encoding}`; check its `Content-Encoding`.", v),
  ),
  rule("errors.modelApi.contentEncoding", (v) =>
    t("errors.modelApi.contentEncoding", "Kaeso reads request bodies sent as `gzip` or `zstd`, not `{encoding}`.", v),
  ),
  rule("errors.modelApi.contentEncodings", (v) =>
    t("errors.modelApi.contentEncodings", "Kaeso reads request bodies with one content encoding, not `{encodings}`.", v),
  ),
  rule("errors.modelApi.streamOnly", () => t("errors.modelApi.streamOnly", "Only streamed requests are served here; send `stream: true`.")),
  rule("errors.modelApi.providerUnavailable", (v) => t("errors.modelApi.providerUnavailable", "The provider `{provider}` is not available.", v)),
  rule("errors.modelApi.customUnreachable", (v) =>
    t("errors.modelApi.customUnreachable", "Kaeso cannot reach the custom provider `{provider}`; check its base URL.", v),
  ),
  rule("errors.modelApi.customAddressRefused", (v) =>
    t("errors.modelApi.customAddressRefused", "The custom provider `{provider}` is at an address this install does not allow; ask its operator.", v),
  ),
  rule("errors.modelApi.customAsksForKey", (v) =>
    t("errors.modelApi.customAsksForKey", "The custom provider `{provider}` asks for a key; an organization admin sets how it signs in under Providers.", v),
  ),
  rule("errors.modelApi.customKeyRefused", (v) =>
    t(
      "errors.modelApi.customKeyRefused",
      "The custom provider `{provider}` refused this project's key; ask an organization admin to check it under Providers.",
      v,
    ),
  ),
  rule("errors.modelApi.customNotAllowed", (v) =>
    t(
      "errors.modelApi.customNotAllowed",
      "The custom provider `{provider}` doesn't allow this request with this project's key, for example for this model, plan or region; ask an organization admin to check it under Providers.",
      v,
    ),
  ),
  rule("errors.modelApi.customNotAllowedKeyless", (v) =>
    t(
      "errors.modelApi.customNotAllowedKeyless",
      "The custom provider `{provider}` doesn't allow this request, for example for this model or without a key; an organization admin sets how it signs in under Providers.",
      v,
    ),
  ),
  rule("errors.modelApi.customBilling", (v) =>
    t(
      "errors.modelApi.customBilling",
      "The custom provider `{provider}` refused this request for billing or quota reasons; ask an organization admin to check the account there.",
      v,
    ),
  ),
  rule("errors.modelApi.customUnreadable", (v) =>
    t("errors.modelApi.customUnreadable", "The custom provider `{provider}` answered in a form `{dialect}` cannot read; check its API format.", v),
  ),
  rule("errors.modelApi.customTurnedOff", (v) =>
    t("errors.modelApi.customTurnedOff", "Custom providers are turned off on this install, so `{provider}` cannot be called.", v),
  ),
  rule("errors.modelApi.customNoMediaApi", (v) =>
    t("errors.modelApi.customNoMediaApi", "The custom provider `{provider}` has no {api} turned on; an org admin turns it on under Providers.", v),
  ),
  rule("errors.modelApi.credentialSealed", () =>
    t("errors.modelApi.credentialSealed", "Kaeso cannot decrypt the provider credential. The operator must check the configured master keys."),
  ),
  rule("errors.modelApi.credentialUnavailable", () =>
    t("errors.modelApi.credentialUnavailable", "Kaeso cannot load the provider credential right now. Try again shortly."),
  ),
  rule("errors.modelApi.accountUnrenewed", (v) =>
    t("errors.modelApi.accountUnrenewed", "Kaeso cannot renew the {product} account's access right now. Try again shortly.", v),
  ),
  rule("errors.modelApi.noBaseUrl", () => t("errors.modelApi.noBaseUrl", "No base URL is configured for this provider.")),
  rule("errors.modelApi.idNotInUrl", () => t("errors.modelApi.idNotInUrl", "An id in this request can't be part of the provider's URL; use the real id.")),
  rule("errors.modelApi.taskUnfinished", () => t("errors.modelApi.taskUnfinished", "The provider's task didn't finish in time; try again later.")),
  rule("errors.modelApi.streamEnded", () => t("errors.modelApi.streamEnded", "The provider's stream ended before the reply was complete.")),
  rule("errors.modelApi.streamCapped", () => t("errors.modelApi.streamCapped", "The reply reached this install's limit for a stream; Kaeso ended it.")),
  rule("errors.modelApi.realtimeOpenSocket", (v) => t("errors.modelApi.realtimeOpenSocket", "Open `{path}` as a WebSocket.", v)),
  rule("errors.modelApi.realtimeKeyInAddress", (v) =>
    t("errors.modelApi.realtimeKeyInAddress", "Kaeso takes no `{param}` in the address; send a Kaeso API key as `xi-api-key`.", v),
  ),
  rule("errors.modelApi.realtimeNameModel", () => t("errors.modelApi.realtimeNameModel", "Name the model in `model_id`, so Kaeso knows its price and limits.")),
  rule("errors.modelApi.realtimeNoAlias", () =>
    t("errors.modelApi.realtimeNoAlias", "Aliases don't route realtime sessions; name an ElevenLabs model in `model_id`."),
  ),
  rule("errors.modelApi.realtimeElevenLabsOnly", (v) =>
    t("errors.modelApi.realtimeElevenLabsOnly", "`{model}` is not an ElevenLabs model; realtime sessions reach ElevenLabs only.", v),
  ),
  rule("errors.modelApi.realtimeModelNoSocket", (v) =>
    t("errors.modelApi.realtimeModelNoSocket", "`{model}` does not serve this socket; pick a model that does.", v),
  ),
  rule("errors.modelApi.realtimeOpenRefused", () =>
    t("errors.modelApi.realtimeOpenRefused", "ElevenLabs refused to open the socket; check its query parameters."),
  ),
  rule("errors.modelApi.realtimeUnreachable", (v) =>
    t("errors.modelApi.realtimeUnreachable", "Kaeso cannot reach {provider} right now; try again shortly.", v),
  ),
  rule("errors.modelApi.realtimeProviderLimited", (v) =>
    t("errors.modelApi.realtimeProviderLimited", "{provider} is limiting this project's realtime sessions; try again shortly.", v),
  ),
  rule("errors.modelApi.realtimeClosed", (v) => t("errors.modelApi.realtimeClosed", "{provider} closed the session.", v)),
  rule("errors.modelApi.realtimeBroke", (v) => t("errors.modelApi.realtimeBroke", "The connection to {provider} broke; open a new session.", v)),
  rule("errors.modelApi.realtimeEndedUnclosed", (v) => t("errors.modelApi.realtimeEndedUnclosed", "{provider} ended the session without closing it.", v)),
  rule("errors.modelApi.realtimeIdle", () => t("errors.modelApi.realtimeIdle", "The session was idle too long; open a new one when you need it.")),
  rule("errors.modelApi.realtimeHourUp", () => t("errors.modelApi.realtimeHourUp", "The session reached Kaeso's limit of one hour; open a new one.")),
  rule("errors.modelApi.realtimeMessageTooLarge", (v) =>
    t("errors.modelApi.realtimeMessageTooLarge", "A message may be at most {size} MiB; send audio in smaller pieces.", v),
  ),
  rule("errors.modelApi.realtimeEventTooLarge", (v) =>
    t("errors.modelApi.realtimeEventTooLarge", "An event may be at most {size} MiB; send audio in smaller pieces.", v),
  ),
  rule("errors.modelApi.realtimeAccount", (v) =>
    t("errors.modelApi.realtimeAccount", "A {product} account can't open realtime sessions. Use an API key for {provider} in this project instead.", v),
  ),
  rule("errors.modelApi.realtimeNameModelParam", () => t("errors.modelApi.realtimeNameModelParam", "Name the model in the `model` query parameter.")),
  rule("errors.modelApi.realtimeOpenAiOnly", (v) =>
    t("errors.modelApi.realtimeOpenAiOnly", "`{model}` is not an OpenAI realtime model; `/v1/realtime` reaches those only.", v),
  ),
  rule("errors.modelApi.realtimeOpenAiRefused", (v) =>
    t("errors.modelApi.realtimeOpenAiRefused", "OpenAI refused to open a session with `{model}`; check the model.", v),
  ),
  rule("errors.modelApi.realtimeKeepsModel", (v) =>
    t("errors.modelApi.realtimeKeepsModel", "A session keeps the model it opened with; open a new one for `{model}`.", v),
  ),
  rule("errors.modelApi.realtimeTypeOnly", () => t("errors.modelApi.realtimeTypeOnly", "Kaeso serves sessions of type `realtime` only.")),
  rule("errors.modelApi.realtimeNoBinary", () => t("errors.modelApi.realtimeNoBinary", "Send events as JSON text; the Realtime API takes no binary messages.")),
  rule("errors.modelApi.realtimeUnreadable", () => t("errors.modelApi.realtimeUnreadable", "OpenAI sent an event Kaeso can't read; open a new session.")),
  rule("errors.modelApi.noProviderKey", (v) =>
    t("errors.modelApi.noProviderKey", "This project has no provider key for {provider}. Ask an organization admin to add one under Providers.", v),
  ),
  rule("errors.feedback.schema", () => t("errors.feedback.schema", "The feedback's schema must be 1.")),
  rule("errors.feedback.kind", () => t("errors.feedback.kind", "Choose problem, idea or other as the kind.")),
  rule("errors.feedback.write", () => t("errors.feedback.write", "Write a message.")),
  rule("errors.feedback.tooLong", () => t("errors.feedback.tooLong", "A message has at most 2,000 characters.")),
  rule("errors.feedback.character", () => t("errors.feedback.character", "The message holds a character that can't be sent; remove it.")),
  rule("errors.feedback.replyTo", () => t("errors.feedback.replyTo", "Enter an email address Kaeso can answer at, such as ada@example.com.")),
  rule("errors.feedback.details", () => t("errors.feedback.details", "The details no longer match this gateway; open the dialog again.")),
  rule("errors.feedback.browser", () => t("errors.feedback.browser", "The browser must be a name and a major version, such as Firefox 140.")),
  rule("errors.feedback.system", () => t("errors.feedback.system", "The system must be iPadOS, iOS, Android, ChromeOS, Windows, macOS or Linux.")),
  rule("errors.feedback.page", () => t("errors.feedback.page", "The page must be a console route without ids, such as /orgs/$org/logs.")),
  rule("errors.feedback.off", () => t("errors.feedback.off", "Sending feedback is turned off on this install.")),
  rule("errors.feedback.unreachable", (v) => t("errors.feedback.unreachable", "{host} can't be reached right now; try again later.", v)),
  rule("errors.feedback.closed", (v) => t("errors.feedback.closed", "{host} isn't taking feedback right now; try again later.", v)),
  rule("errors.feedback.limited", (v) => t("errors.feedback.limited", "{host} takes no more feedback from this install for now; try again in {wait}.", v), {
    wait: "wait",
  }),
  rule("errors.feedback.blocked", (v) => t("errors.feedback.blocked", "{host} refuses feedback from this install.", v)),
  rule("errors.feedback.refused", (v) => t("errors.feedback.refused", "{host} refused the feedback; try again later.", v)),
  rule("errors.feedback.proof", () => t("errors.feedback.proof", "The proof of work didn't finish in time; try again.")),
  rule("errors.feedback.perUser", (v) => t("errors.feedback.perUser", "You sent a lot of feedback in the last hour; try again in {wait}.", v), {
    wait: "wait",
  }),
  rule("errors.feedback.perInstance", (v) => t("errors.feedback.perInstance", "This install sent a lot of feedback today; try again in {wait}.", v), {
    wait: "wait",
  }),
  // Entries logged before the message changed.
  rule("errors.modelApi.noCredential", (v) =>
    t(
      "errors.modelApi.noCredential",
      "No credential for the provider `{provider}` is set up for this project. An org admin adds a key for it with POST /platform/v1/orgs/{org}/credentials, makes one of the org's keys the default, or assigns one to this project.",
      v,
    ),
  ),
  rule("errors.modelApi.notAtThisAddress", (v) =>
    t("errors.modelApi.notAtThisAddress", "This address doesn't serve the model API; send requests to {api_origin}.", v),
  ),
  rule("errors.edgeUnreachable", () => t("errors.edgeUnreachable", "Kaeso can't be reached right now; try again in a minute.")),
  rule("errors.edgeUpdating", () => t("errors.edgeUpdating", "Kaeso is being updated; try again in a minute.")),
];

const toolChoices = (): Rule[] => [rule("errors.toolChoice.named", () => t("errors.toolChoice.named", "a named function in `tool_choice`"))];

const timeoutStages = (): Rule[] => [
  rule("errors.timeoutStage.firstByte", () => t("errors.timeoutStage.firstByte", "time to first byte")),
  rule("errors.timeoutStage.request", () => t("errors.timeoutStage.request", "request")),
  rule("errors.timeoutStage.connect", () => t("errors.timeoutStage.connect", "connect")),
  rule("errors.timeoutStage.idleStream", () => t("errors.timeoutStage.idleStream", "idle stream")),
];

const limits = (): Rule[] => [
  rule("errors.limit.perMember", (v) => t("errors.limit.perMember", "{limit} per member", v), { limit: "limit" }),
  rule("errors.limit.requestRate", (v) => t("errors.limit.requestRate", "request rate of {amount} requests per minute", v), { amount: "number" }),
  rule("errors.limit.tokenRate", (v) => t("errors.limit.tokenRate", "token rate of {amount} tokens per minute", v), { amount: "number" }),
  rule("errors.limit.dailyTokenBudget", (v) => t("errors.limit.dailyTokenBudget", "daily token budget of {amount} tokens", v), { amount: "number" }),
  rule("errors.limit.monthlyTokenBudget", (v) => t("errors.limit.monthlyTokenBudget", "monthly token budget of {amount} tokens", v), { amount: "number" }),
  rule("errors.limit.totalTokenBudget", (v) => t("errors.limit.totalTokenBudget", "total token budget of {amount} tokens", v), { amount: "number" }),
  rule("errors.limit.dailySpendBudget", (v) => t("errors.limit.dailySpendBudget", "daily spend budget of {amount} USD", v), { amount: "number" }),
  rule("errors.limit.monthlySpendBudget", (v) => t("errors.limit.monthlySpendBudget", "monthly spend budget of {amount} USD", v), { amount: "number" }),
  rule("errors.limit.totalSpendBudget", (v) => t("errors.limit.totalSpendBudget", "total spend budget of {amount} USD", v), { amount: "number" }),
  rule("errors.limit.sessionSpendBudget", (v) => t("errors.limit.sessionSpendBudget", "spend budget of {amount} USD per session", v), { amount: "number" }),
  rule("errors.limit.sessionTokenBudget", (v) => t("errors.limit.sessionTokenBudget", "token budget of {amount} tokens per session", v), { amount: "number" }),
  rule("errors.limit.sessionRequestBudget", (v) => t("errors.limit.sessionRequestBudget", "request budget of {amount} requests per session", v), {
    amount: "number",
  }),
  rule("errors.limit.sessionToolCallBudget", (v) => t("errors.limit.sessionToolCallBudget", "tool call budget of {amount} tool calls per session", v), {
    amount: "number",
  }),
  rule("errors.limit.sessionDuration", (v) => t("errors.limit.sessionDuration", "duration of {amount} minutes per session", v), { amount: "number" }),
  rule("errors.limit.forModel", (v) => t("errors.limit.forModel", "{limit} for this model", v), { limit: "limit" }),
  rule("errors.limit.forProvider", (v) => t("errors.limit.forProvider", "{limit} for {provider}", v), { limit: "limit" }),
];

const owners = (): Rule[] => [
  rule("errors.limit.who.inProject", (v) => t("errors.limit.who.inProject", "{who} in {project}", v), { who: "who" }),
  rule("errors.limit.who.org", () => t("errors.limit.who.org", "the organization")),
  rule("errors.limit.who.project", () => t("errors.limit.who.project", "the project")),
  rule("errors.limit.who.member", (v) => t("errors.limit.who.member", "member {id}", v)),
  rule("errors.limit.who.key", (v) => t("errors.limit.who.key", "key {id}", v)),
  rule("errors.limit.who.group", (v) => t("errors.limit.who.group", "group {id}", v)),
];

const ownerAmounts = (): Rule[] => [
  rule("errors.limit.whoAmount", (v) => t("errors.limit.whoAmount", "{who} ({amount})", v), { who: "who", amount: "number" }),
];

const escape = (text: string) => text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");

const PLACEHOLDER = /\{(\w+)\}/;

export function pattern(englishText: string): RegExp {
  const names = new Set<string>();
  let source = "";
  for (const [i, part] of englishText.split(PLACEHOLDER).entries()) {
    if (i % 2 === 0) source += escape(part);
    else {
      source += names.has(part) ? `\\k<${part}>` : `(?<${part}>.+)`;
      names.add(part);
    }
  }
  return new RegExp(`^${source}$`, "s");
}

// A message only matches a rule that starts and ends with the words around its placeholders, so
// those are checked first and a rule's pattern is built only once a message gets past them.
const compile = (rules: Rule[]): Compiled[] =>
  rules.map((r) => {
    const text = english[r.key];
    const parts = text.split(PLACEHOLDER);
    return { ...r, english: text, head: String(parts[0]), tail: String(parts.at(-1)) };
  });

let tables:
  { messages: Compiled[]; limits: Compiled[]; owners: Compiled[]; ownerAmounts: Compiled[]; toolChoices: Compiled[]; timeoutStages: Compiled[] } | undefined;
const compiled = () =>
  (tables ??= {
    messages: compile(messages()),
    limits: compile(limits()),
    owners: compile(owners()),
    ownerAmounts: compile(ownerAmounts()),
    toolChoices: compile(toolChoices()),
    timeoutStages: compile(timeoutStages()),
  });

const codeSpans = /^`[^`]+`( `[^`]+`)*$/;

// The list is joined around placeholders, so the space between Chinese words and a code span
// never lands inside a span that starts or ends with a Chinese character.
function codeSpanList(value: string, type: "conjunction" | "disjunction"): string | undefined {
  const parts = value.split(", ");
  if (!parts.every((p) => codeSpans.test(p))) return undefined;
  const joined = new Intl.ListFormat(locale(), { type }).format(parts.map((_, i) => `\u{E000}${i}\u{E001}`));
  return joined
    .replace(/([\u4e00-\u9fff])\u{E000}/gu, "$1 \u{E000}")
    .replace(/\u{E001}([\u4e00-\u9fff])/gu, "\u{E001} $1")
    .replace(/\u{E000}(\d+)\u{E001}/gu, (_, i: string) => parts[Number(i)] ?? "");
}

const converters: Record<Convert, (value: string) => string | undefined> = {
  limit: (value) => apply(compiled().limits, value),
  who: (value) => apply(compiled().owners, value),
  whoList: (value) => {
    const parts = value.split(", ").map((part) => apply(compiled().ownerAmounts, part));
    return parts.every((p) => p !== undefined) ? new Intl.ListFormat(locale(), { type: "conjunction" }).format(parts as string[]) : undefined;
  },
  codeList: (value) => codeSpanList(value, "conjunction"),
  codeChoice: (value) => codeSpanList(value, "disjunction"),
  codeOr: (value) => codeSpanList(value.replace(/ or (`[^`]+`)$/, ", $1"), "disjunction"),
  toolChoice: (value) => apply(compiled().toolChoices, value) ?? (codeSpans.test(value) ? value : undefined),
  timeoutStage: (value) => apply(compiled().timeoutStages, value),
  number: (value) => (/^\d+(\.\d+)?$/.test(value) ? formatNumber(Number(value), { maximumFractionDigits: 9 }) : value),
  date: (value) => (Number.isNaN(Date.parse(value)) ? value : formatDate(value, { time: true })),
  wait: (value) => {
    const m = /^(\d+) (second|minute|hour)s?$/.exec(value);
    if (!m) return undefined;
    const count = Number(m[1]);
    if (m[2] === "second") return t("errors.wait.seconds", "{count, plural, one {# second} other {# seconds}}", { count });
    if (m[2] === "minute") return t("errors.wait.minutes", "{count, plural, one {# minute} other {# minutes}}", { count });
    return t("errors.wait.hours", "{count, plural, one {# hour} other {# hours}}", { count });
  },
};

function apply(rules: Compiled[], text: string): string | undefined {
  for (const r of rules) {
    if (!text.startsWith(r.head) || !text.endsWith(r.tail)) continue;
    const match = (r.pattern ??= pattern(r.english)).exec(text);
    if (!match) continue;
    const values: Values = {};
    let whole = true;
    for (const [name, value] of Object.entries(match.groups ?? {})) {
      const how = r.convert?.[name];
      const converted = how ? converters[how](value) : value;
      if (converted === undefined) whole = false;
      else values[name] = converted;
    }
    if (whole) return r.text(values);
  }
  return undefined;
}

// Only errors for which the Platform API type names a single refusal, without parameters.
const byType = new Map<string, ErrorKey>([
  ["recent_sign_in_required", "errors.recentSignIn"],
  ["other_sign_in_required", "errors.otherSignIn"],
  ["org_scheduled_for_deletion", "errors.orgReadOnly"],
  ["session_not_carried", "errors.sessions.notCarried"],
]);

export function translateMessage(message: string, type?: string): string {
  const key = type && byType.get(type);
  const rules = compiled().messages;
  const exact = key && rules.find((r) => r.key === key);
  if (exact) return exact.text({});
  return apply(rules, message) ?? message;
}

export function knownMessage(message: string): string | undefined {
  return apply(compiled().messages, message);
}

export function rules(): { key: string; text: (values: Values) => string; head: string; tail: string }[] {
  const all = compiled();
  return [...all.messages, ...all.limits, ...all.owners, ...all.ownerAmounts, ...all.toolChoices, ...all.timeoutStages];
}
