import { useState, type ReactNode } from "react";
import { Button, Dialog, DialogScope, SettingsGroup, SettingsRow, Section, TagInput } from "@logicplanes/kaeso-ui";
import { api, data } from "~/api/client";
import type { AccountCreation, OrgCreation, SettingsView, SettingsUpdate } from "~/api/generated/types";
import { useApiMutation } from "~/auth/mutation";
import { toast } from "~/shell/toast";
import { t } from "~/i18n";
import { useEdited } from "~/kaeso/unsaved";
import { SavedSelect } from "~/kaeso/saved-select";

const accountOptions = (): { value: AccountCreation; label: string; description: string }[] => [
  {
    value: "invitation_only",
    label: t("instance.invitationOnly", "Invitation only"),
    description: t("instance.invitationOnlyHint", "Only invited people can create an account."),
  },
  {
    value: "allowed_domains",
    label: t("instance.allowedEmailDomains", "Allowed email domains"),
    description: t("instance.allowedEmailDomainsHint", "Addresses on the allowed domains can sign up."),
  },
  { value: "everyone", label: t("instance.anyone", "Anyone"), description: t("instance.anyoneHint", "Anyone with an email address can sign up.") },
];

const orgOptions = (): { value: OrgCreation; label: string; description: string }[] => [
  {
    value: "instance_admins",
    label: t("instance.adminsOnlyOption", "Instance admins only"),
    description: t("instance.adminsOnlyOptionHint", "Instance admins create organizations and appoint owners."),
  },
  {
    value: "allowed_domains",
    label: t("instance.usersOnDomains", "Users on allowed domains"),
    description: t("instance.usersOnDomainsHint", "Signed-in users with an address on the allowed domains."),
  },
  {
    value: "everyone",
    label: t("instance.anySignedInUser", "Any signed-in user"),
    description: t("instance.anySignedInUserHint", "Whoever creates one becomes its owner."),
  },
];

const accountSaved = (v: AccountCreation) =>
  v === "invitation_only"
    ? t("instance.accountsByInvitation", "Accounts are by invitation only")
    : v === "allowed_domains"
      ? t("instance.domainsCanSignUp", "Allowed email domains can sign up")
      : t("instance.anyoneCanSignUp", "Anyone can create an account");

const orgSaved = (v: OrgCreation) =>
  v === "instance_admins"
    ? t("instance.onlyAdminsCreateOrgs", "Only instance admins can create organizations")
    : v === "allowed_domains"
      ? t("instance.domainsCreateOrgs", "Allowed email domains can create organizations")
      : t("instance.anyoneCreatesOrgs", "Any signed-in user can create organizations");

const EXAMPLE_DOMAIN = "example.com";

const looksLikeDomain = (tag: string) => /^(\*\.|@)?[\p{L}\p{N}-]+(\.[\p{L}\p{N}-]+)+\.?$/u.test(tag.trim());

function domainSummary(domains: string[]): string {
  const shown: string[] = [];
  for (const d of domains) {
    if (shown.length > 0 && [...shown, d].join(", ").length > 40) break;
    shown.push(d);
  }
  const text = shown.join(", ");
  const rest = domains.length - shown.length;
  if (text.length > 48) return t("instance.domainCount", "{count, plural, one {# domain} other {# domains}}", { count: domains.length });
  return rest > 0 ? t("instance.domainsAndMore", "{domains} and {count} more", { domains: text, count: rest }) : text;
}

type Pending = { account_creation: AccountCreation } | { org_creation: OrgCreation } | null;

function useSaveSettings(onSaved?: () => void) {
  return useApiMutation({
    mutationFn: async (body: SettingsUpdate) => data(await api.PATCH("/platform/v1/instance/settings", { body })),
    invalidates: [["instance", "settings"], ["session"]],
    onSuccess: (s, body) => {
      onSaved?.();
      toast.success(
        body.account_creation
          ? accountSaved(s.account_creation)
          : body.org_creation
            ? orgSaved(s.org_creation)
            : t("instance.domainsSaved", "Allowed domains saved"),
      );
    },
  });
}

/** Who can join and create organizations. */
export function AccountsSettings({ settings, children }: { settings: SettingsView; children?: ReactNode }) {
  const [pending, setPending] = useState<Pending>(null);
  const [editing, setEditing] = useState(false);
  const save = useSaveSettings();
  const edit = (change: Pending) => {
    setPending(change);
    setEditing(true);
  };
  const choose = (change: { account_creation: AccountCreation } | { org_creation: OrgCreation }) => {
    const uses = "account_creation" in change ? change.account_creation === "allowed_domains" : change.org_creation === "allowed_domains";
    if (!uses || settings.allowed_domains.length > 0) return save.mutateAsync(change);
    edit(change);
    return undefined;
  };
  const usesDomains = settings.account_creation === "allowed_domains" || settings.org_creation === "allowed_domains";
  return (
    <Section spacing="settings" title={t("instance.accounts", "Accounts")}>
      <SettingsGroup>
        <SettingsRow
          title={t("instance.accountCreation", "Account creation")}
          description={
            settings.mail.transport === "log" && settings.account_creation !== "invitation_only"
              ? t("instance.accountCreationNoMail", "Without email, only invited people can create an account.")
              : t("instance.accountCreationHint", "Invited people can always create their account.")
          }
          control={
            <div className="w-full sm:w-240">
              <SavedSelect
                aria-label={t("instance.accountCreation", "Account creation")}
                size="sm"
                fullWidth
                value={settings.account_creation}
                waits={save.isPending}
                save={(v) => choose({ account_creation: v as AccountCreation })}
                options={accountOptions()}
              />
            </div>
          }
        />
        {usesDomains && (
          <SettingsRow
            title={t("instance.allowedDomains", "Allowed domains")}
            description={domainSummary(settings.allowed_domains)}
            control={
              <Button size="sm" onClick={() => edit(null)}>
                {t("instance.editDomains", "Edit domains")}
              </Button>
            }
          />
        )}
        <SettingsRow
          title={t("instance.orgCreation", "Organization creation")}
          description={t("instance.orgCreationHint", "Instance admins can always create organizations.")}
          control={
            <div className="w-full sm:w-240">
              <SavedSelect
                aria-label={t("instance.orgCreation", "Organization creation")}
                size="sm"
                fullWidth
                value={settings.org_creation}
                waits={save.isPending}
                save={(v) => choose({ org_creation: v as OrgCreation })}
                options={orgOptions()}
              />
            </div>
          }
        />
        {children}
      </SettingsGroup>
      <DialogScope open={editing}>
        <DomainsDialog
          current={settings.allowed_domains}
          required={usesDomains || pending !== null}
          pending={pending}
          open={editing}
          onOpenChange={setEditing}
        />
      </DialogScope>
    </Section>
  );
}

function DomainsDialog({
  current,
  required,
  pending,
  open,
  onOpenChange,
}: {
  current: string[];
  required: boolean;
  pending: Pending;
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  const save = useSaveSettings(() => onOpenChange(false));
  const adding = pending !== null;
  const onSave = (allowed_domains: string[]) => save.mutate({ ...pending, allowed_domains });
  const [added, setAdded] = useState(current);
  const [typed, setTyped] = useState("");
  // What stands in the field counts before Enter makes it one of them.
  const domains = typed && !added.includes(typed) ? [...added, typed] : added;
  const unsaved = useEdited(domains);
  const reason = domains.some((d) => !looksLikeDomain(d))
    ? t("instance.removeNonDomains", "Remove the entries that aren't domains")
    : required && domains.length === 0
      ? t("instance.addDomain", "Add at least one domain")
      : !adding && domains.join() === current.join()
        ? t("instance.noChange", "No change to save")
        : undefined;
  return (
    <Dialog
      busy={save.isPending}
      open={open}
      onOpenChange={onOpenChange}
      unsaved={unsaved}
      size="sm"
      title={adding ? t("instance.allowDomainsTitle", "Allow email domains") : t("instance.allowedDomains", "Allowed domains")}
      description={t("instance.domainsHint", "People with an address on these domains qualify; *.example.com covers its subdomains.")}
      onSubmit={() => !reason && onSave(domains)}
      footer={
        <>
          <Dialog.Close>
            <Button>{t("common.cancel", "Cancel")}</Button>
          </Dialog.Close>
          <Button
            variant="primary"
            disabled={!!reason}
            {...(reason ? { disabledReason: reason } : {})}
            loading={save.isPending}
            onClick={() => onSave(domains)}
          >
            {adding ? t("instance.allowDomains", "Allow domains") : t("instance.saveDomains", "Save domains")}
          </Button>
        </>
      }
    >
      <TagInput
        label={t("instance.domainsLabel", "Domains")}
        description={t("instance.domainsMany", "One or more, separated by commas or spaces.")}
        placeholder={EXAMPLE_DOMAIN}
        inputMode="url"
        value={added}
        onValueChange={setAdded}
        onInputValueChange={setTyped}
        validate={(tag) => (looksLikeDomain(tag) ? true : t("instance.notADomain", "Not a domain, like example.com or *.example.com"))}
      />
    </Dialog>
  );
}
