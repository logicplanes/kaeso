import { Section, SettingsGroup, SettingsRow, Status } from "@logicplanes/kaeso-ui";
import { formatNumber } from "@logicplanes/kaeso-ui/format";
import type { SettingToCheck } from "~/api/generated/types";
import { t } from "~/i18n";

function advice({ problem, found, limit }: SettingToCheck): string {
  const value = found ?? "";
  switch (problem) {
    case "proxy_not_trusted":
      return t(
        "instance.check.proxyNotTrusted",
        "Requests come from {value}, which passes them on for others and isn't listed here, so allowed networks and limits per address see it instead of the caller. If it is your proxy, add its address.",
        { value },
      );
    case "every_proxy_trusted":
      return t(
        "instance.check.everyProxyTrusted",
        "{value} covers every address, so a caller can choose the address Kaeso sees, past allowed networks and limits per address. List only your proxies' networks.",
        { value },
      );
    case "every_network_allowed":
      return t("instance.check.everyNetworkAllowed", "{value} covers every address, your private networks included. List only the networks that are needed.", {
        value,
      });
    case "valkey_evicts_keys":
      return t(
        "instance.check.valkeyEvictsKeys",
        "With its policy {value}, a full Valkey drops keys, and limits and budgets then start again from zero. Set its maxmemory-policy to noeviction.",
        { value },
      );
    case "too_few_postgres_connections":
      return t(
        "instance.check.tooFewPostgresConnections",
        "The gateways may open {needed} connections, but PostgreSQL takes {limit}. Lower the pool size or raise max_connections.",
        { needed: formatNumber(Number(value)), limit: formatNumber(limit ?? 0) },
      );
    case "sender_is_localhost":
      return t(
        "instance.check.senderIsLocalhost",
        "Emails are sent from {value}, which most mail servers refuse. Use an address your mail server may send for.",
        {
          value,
        },
      );
    case "smtp_password_without_tls":
      return t("instance.check.smtpPasswordWithoutTls", "The SMTP password goes to {value} without encryption. Use starttls or tls.", { value });
    case "sign_in_links_not_sent":
      return t(
        "instance.check.signInLinksNotSent",
        "Passwords are off, and sign-in links only go to the gateway's log, so people can sign in only through single sign-on. Set up an SMTP server.",
      );
  }
}

/** Settings of the gateway or its stores that are likely a mistake, on the System page. */
export function SettingsToCheck({ settings }: { settings: SettingToCheck[] }) {
  if (settings.length === 0) return null;
  return (
    <Section
      spacing="settings"
      title={t("instance.check.title", "Settings to check")}
      description={t("instance.check.hint", "Valid, but likely a mistake, in the gateway's configuration or in one of its stores.")}
    >
      <SettingsGroup>
        {settings.map((s) => (
          <SettingsRow
            key={`${s.setting} ${s.problem}`}
            title={s.setting}
            description={advice(s)}
            control={<Status tone="warning">{t("instance.check.mark", "Check")}</Status>}
          />
        ))}
      </SettingsGroup>
    </Section>
  );
}
