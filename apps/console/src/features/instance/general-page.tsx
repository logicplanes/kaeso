import { useQuery } from "@tanstack/react-query";
import { NumberInput, SettingsGroup, SettingsRow, Section, Status } from "@logicplanes/kaeso-ui";
import { api, data } from "~/api/client";
import type { SettingsView } from "~/api/generated/types";
import { awaitingFirst } from "~/api/first-answer";
import { agentCatalogueQuery, instanceAgentPolicyQuery } from "~/api/queries/agents";
import { instanceSettingsQuery } from "~/api/queries/instance";
import { useApiMutation } from "~/auth/mutation";
import { toast } from "~/shell/toast";
import { SettingsLoading } from "~/shell/settings-page";
import { LoadFailed } from "~/features/org/load-failed";
import { AccountsSettings } from "./accounts-settings";
import { AdminSsoRow } from "./admin-sso-settings";
import { AgentsSettings } from "./agents-settings";
import { ExchangeRatesRows } from "./exchange-rates-settings";
import { InstancePage } from "./instance-page";
import { SavedField, refusal, useDraft } from "~/kaeso/setting-controls";
import { SharedLinksSettings } from "./shared-links-settings";
import { TimeZoneRows } from "./time-zone-settings";
import { t } from "~/i18n";
import { SavedSwitch } from "~/kaeso/saved-switch";

export function InstanceGeneralPage() {
  const settings = useQuery(instanceSettingsQuery);
  // The agents section draws only with its policy (and a row with the catalogue), so drawn without them everything under it
  // dropped when they came. The page waits for their first answers; they load beside the settings.
  const agentPolicy = useQuery(instanceAgentPolicyQuery);
  const agentCatalogue = useQuery(agentCatalogueQuery);
  const s = settings.data;
  return (
    <InstancePage title={t("shell.settings.general", "General")}>
      {settings.isError ? (
        <LoadFailed query={settings} title={t("instance.settingsFailed", "The instance settings couldn't load")} />
      ) : !s || awaitingFirst(agentPolicy) || awaitingFirst(agentCatalogue) ? (
        <SettingsLoading
          sections={[
            {
              title: t("instance.accounts", "Accounts"),
              rows: [
                {
                  title: t("instance.accountCreation", "Account creation"),
                  hint: t("instance.accountCreationHint", "Invited people can always create their account."),
                  control: "select",
                },
                {
                  title: t("instance.orgCreation", "Organization creation"),
                  hint: t("instance.orgCreationHint", "Instance admins can always create organizations."),
                  control: "field",
                },
                {
                  title: t("instance.adminSso.label", "Single sign-on for instance admins"),
                  hint: t("instance.adminSso.noneHint", "Instance admins sign in another way to manage it."),
                  control: "select",
                },
              ],
            },
            {
              title: t("instance.signInPage", "Sign-in page"),
              description: t("instance.setInConfig", "Set in the gateway's configuration."),
              rows: [
                { title: t("instance.password", "Password"), control: "value" },
                { title: t("instance.signInLink", "Sign-in link"), control: "value" },
                {
                  title: t("instance.searchEnginesIndex", "Open to search engines"),
                  hint: t("instance.searchEnginesHint", "KAESO_SEARCH_ENGINES, for the gateway and the console."),
                  control: "value",
                },
              ],
            },
            {
              title: t("instance.timeAndCurrencies", "Time zone and currencies"),
              rows: [
                {
                  title: t("instance.timeZone", "Time zone"),
                  hint: t("instance.timeZoneNow", "For everyone on this install; it is {clock} there.", { clock: "00:00" }),
                  control: "field",
                },
                {
                  title: t("instance.fetchRates", "Fetch exchange rates"),
                  hint: t("instance.fetchRatesHint", "Off keeps the rates Kaeso has; without any, only USD."),
                  control: "switch",
                },
                { title: t("instance.latestRates", "Latest rates"), control: "value" },
              ],
            },
          ]}
        />
      ) : (
        <>
          <AccountsSettings settings={s}>
            <AdminSsoRow settings={s} />
          </AccountsSettings>
          <SignIn settings={s} />
          <Section spacing="settings" title={t("instance.timeAndCurrencies", "Time zone and currencies")}>
            <SettingsGroup>
              <TimeZoneRows settings={s} />
              <ExchangeRatesRows settings={s} />
            </SettingsGroup>
          </Section>
          <SharedLinksSettings settings={s} />
          <AgentsSettings />
          <OrgDeletion settings={s} />
        </>
      )}
    </InstancePage>
  );
}

const GRACE_DAYS = { min: 1, max: 90 };

function OrgDeletion({ settings }: { settings: SettingsView }) {
  const days = useDraft(String(settings.org_deletion_grace_days));
  const save = useApiMutation({
    mutationFn: async (body: { org_deletion?: boolean; org_deletion_grace_days?: number }) => data(await api.PATCH("/platform/v1/instance/settings", { body })),
    answers: instanceSettingsQuery,
    invalidates: [["instance", "settings"], ["session"]],
    onSuccess: (s, body) =>
      toast.success(
        body.org_deletion === undefined
          ? t("instance.deletionsWait", "Deletions wait {count, plural, one {# day} other {# days}}", { count: s.org_deletion_grace_days })
          : s.org_deletion
            ? t("instance.orgsDeletable", "Organizations can be deleted")
            : t("instance.orgsNotDeletable", "Organizations can't be deleted"),
      ),
  });
  const n = Number(days.value);
  const reason =
    !Number.isInteger(n) || n < GRACE_DAYS.min || n > GRACE_DAYS.max ? t("instance.enterGraceDays", "Enter {min} to {max} days", GRACE_DAYS) : undefined;
  return (
    <Section spacing="settings" title={t("instance.deletingOrgs", "Deleting organizations")}>
      <SettingsGroup>
        <SettingsRow
          title={t("instance.orgsDeletable", "Organizations can be deleted")}
          description={t("instance.orgsDeletableHint", "When off, no organization can be deleted, not even here.")}
          control={
            <SavedSwitch
              aria-label={t("instance.orgsDeletable", "Organizations can be deleted")}
              checked={settings.org_deletion}
              save={(on) => save.mutateAsync({ org_deletion: on })}
            />
          }
        />
        <SettingsRow
          title={t("instance.gracePeriod", "Grace period")}
          description={t("instance.gracePeriodHint", "Read-only and restorable until then.")}
          control={
            <SavedField
              number
              changed={days.changed}
              reason={reason}
              error={save.variables?.org_deletion_grace_days === n ? refusal(save.error) : undefined}
              saving={save.isPending && save.variables?.org_deletion_grace_days !== undefined}
              onSave={() => {
                days.edit(String(n));
                if (n !== settings.org_deletion_grace_days) save.mutate({ org_deletion_grace_days: n });
              }}
              onReset={days.reset}
            >
              <NumberInput
                aria-label={t("instance.gracePeriod", "Grace period")}
                size="sm"
                integer
                value={days.value}
                onValueChange={days.edit}
                min={String(GRACE_DAYS.min)}
                max={String(GRACE_DAYS.max)}
                step="1"
                unit={t("instance.daysUnit", "days")}
              />
            </SavedField>
          }
        />
      </SettingsGroup>
    </Section>
  );
}

// What the gateway's configuration decides: shown here, changed there.
function SignIn({ settings }: { settings: SettingsView }) {
  const state = (on: boolean) => <Status tone={on ? "success" : "neutral"}>{on ? t("common.on", "On") : t("common.off", "Off")}</Status>;
  return (
    <Section spacing="settings" title={t("instance.signInPage", "Sign-in page")} description={t("instance.setInConfig", "Set in the gateway's configuration.")}>
      <SettingsGroup>
        <SettingsRow title={t("instance.password", "Password")} control={state(settings.sign_in.password)} />
        <SettingsRow
          title={t("instance.signInLink", "Sign-in link")}
          description={
            settings.sign_in.magic_link && settings.mail.transport === "log"
              ? t("instance.signInLinkNoMail", "Not offered while this install sends no email.")
              : undefined
          }
          control={state(settings.sign_in.magic_link)}
        />
        <SettingsRow
          title={t("instance.searchEnginesIndex", "Open to search engines")}
          description={t("instance.searchEnginesHint", "KAESO_SEARCH_ENGINES, for the gateway and the console.")}
          control={state(settings.search_engines)}
        />
      </SettingsGroup>
    </Section>
  );
}
