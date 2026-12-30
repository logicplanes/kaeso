import { Section, SettingsGroup, SettingsRow, Status } from "@logicplanes/kaeso-ui";
import { formatDuration, formatNumber, formatPercent } from "@logicplanes/kaeso-ui/format";
import type { SettingProblem, SettingToCheck } from "~/api/generated/types";
import { t } from "~/i18n";

const WRONG_NOW: SettingProblem[] = ["clock_wrong", "postgres_disk_full", "valkey_full", "clickhouse_disk_full", "clickhouse_password_refused"];

function titleOf({ problem, setting }: SettingToCheck): string {
  switch (problem) {
    case "clock_wrong":
      return t("instance.check.clock", "Server clock");
    case "postgres_disk_full":
      return "PostgreSQL";
    case "valkey_full":
      return "Valkey";
    case "clickhouse_disk_full":
      return "ClickHouse";
    default:
      return setting;
  }
}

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
        "Passwords are off and this install sends no sign-in links, so people can sign in only through single sign-on. Set up an SMTP server.",
      );
    case "clock_wrong": {
      const seconds = Number(value);
      const time = formatDuration(Math.abs(seconds) * 1000);
      return seconds < 0
        ? t(
            "instance.check.clockSlow",
            "The clock of the gateway's server is {time} slow. Codes from authenticator apps and single sign-on can fail, and times in logs and usage are wrong. Turn on the server's time synchronization (NTP).",
            { time },
          )
        : t(
            "instance.check.clockFast",
            "The clock of the gateway's server is {time} fast. Codes from authenticator apps and single sign-on can fail, and times in logs and usage are wrong. Turn on the server's time synchronization (NTP).",
            { time },
          );
    }
    case "postgres_disk_full":
      return t(
        "instance.check.postgresDiskFull",
        "Its disk was full within the last 10 minutes. New entries can't be saved then, and PostgreSQL may stop. Make room or enlarge the disk; Kaeso needs no restart.",
      );
    case "valkey_full":
      return t(
        "instance.check.valkeyFull",
        "{percent} of its memory is in use. When it is full, Kaeso refuses requests under a hard budget, and other limits don't hold. Give Valkey more memory; in the Compose package, raise VALKEY_MAXMEMORY.",
        { percent: formatPercent(Number(value) / 100, 0) },
      );
    case "clickhouse_disk_full":
      return t(
        "instance.check.clickhouseDiskFull",
        "Its disk is full, so request logs wait in the gateway's memory and are lost if the gateway stops. Make room or enlarge the disk; Kaeso needs no restart.",
      );
    case "clickhouse_password_refused":
      return t(
        "instance.check.clickhousePasswordRefused",
        "ClickHouse refuses this user or password, so no request logs are written. Set the one ClickHouse has and restart the gateway, or change it in ClickHouse.",
      );
  }
}

/** What is wrong with the gateway's server or stores, and settings that are likely a mistake, on the System page. */
export function SettingsToCheck({ settings }: { settings: SettingToCheck[] }) {
  if (settings.length === 0) return null;
  return (
    <Section
      spacing="settings"
      title={t("instance.check.title", "What to check")}
      description={t("instance.check.hint", "What is wrong or looks like a mistake in the settings, server or stores.")}
    >
      <SettingsGroup>
        {settings.map((s) => (
          <SettingsRow
            key={`${s.setting} ${s.problem}`}
            title={titleOf(s)}
            description={advice(s)}
            control={
              WRONG_NOW.includes(s.problem) ? (
                <Status tone="danger">{t("instance.check.wrong", "Problem")}</Status>
              ) : (
                <Status tone="warning">{t("instance.check.mark", "Warning")}</Status>
              )
            }
          />
        ))}
      </SettingsGroup>
    </Section>
  );
}
