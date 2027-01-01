import type { UseQueryResult } from "@tanstack/react-query";
import { Section, Segmented, SettingsGroup, SettingsRow, Text } from "@logicplanes/kaeso-ui";
import { api, data } from "~/api/client";
import type { InstanceAnnouncementsView, UpdateChannel, UpdateMode, UpdateSchedule, UpdatesView, UpdateWeekday } from "~/api/generated/types";
import { useApiMutation } from "~/auth/mutation";
import { useSession } from "~/auth/session";
import { hourLabel, weekdayName } from "~/format/time-zones";
import { t } from "~/i18n";
import { SavedSelect } from "~/kaeso/saved-select";
import { SavedSwitch } from "~/kaeso/saved-switch";
import { useSaved } from "~/kaeso/use-saved";
import { chooseInstallUpdates, useDesktopInstall } from "~/shell/desktop";
import { SettingsLoading } from "~/shell/settings-page";
import { toast } from "~/shell/toast";
import { AnnouncementsRow, announcementsHint } from "./announcements-row";
import { onOwnComputer } from "./update-status";
import { WEEKDAYS, windowForReader } from "./update-when";

type SettingsChange = {
  channel?: UpdateChannel;
  mode?: UpdateMode;
  schedule?: UpdateSchedule;
};

function savedText(body: SettingsChange): string {
  if (body.mode !== undefined)
    return body.mode === "automatic"
      ? t("instance.updates.autoOn", "Updates now install automatically")
      : t("instance.updates.autoOff", "You now install each update yourself");
  if (body.schedule) return t("instance.updates.scheduleSaved", "Update window saved");
  return body.channel === "prerelease"
    ? t("instance.updates.preOn", "Pre-releases are offered too")
    : t("instance.updates.preOff", "Only stable releases are offered");
}

const HOURS = Array.from({ length: 24 }, (_, h) => h);
const DAILY = "daily";

function Mode({ value, noUpdater, save }: { value: UpdateMode; noUpdater: boolean; save: (mode: UpdateMode) => Promise<unknown> }) {
  const { asked, choose } = useSaved<UpdateMode>(value, save);
  return (
    <Segmented
      aria-label={t("instance.updates.mode", "How updates install")}
      size="sm"
      value={asked ? asked.value : value}
      onValueChange={(next) => next !== value && choose(next === "automatic" ? "automatic" : "manual")}
      options={[
        { value: "automatic", label: t("instance.updates.automatic", "Automatically"), disabled: noUpdater && value !== "automatic" },
        { value: "manual", label: t("instance.updates.manual", "Manually") },
      ]}
    />
  );
}

/** How and when updates install: who starts them, in which window, and which releases count. */
export function UpdateSettings({ u, announcements }: { u: UpdatesView; announcements: UseQueryResult<InstanceAnnouncementsView> }) {
  const save = useApiMutation({
    mutationFn: async (body: SettingsChange) => data(await api.PATCH("/platform/v1/instance/updates/settings", { body })),
    invalidates: [["instance", "updates"]],
    onSuccess: (_, body) => toast.success(savedText(body)),
  });
  const s = u.settings;
  const { frequency, weekday, hour, timezone } = s.schedule;
  const plan = (change: Partial<UpdateSchedule>) => save.mutateAsync({ schedule: { frequency, weekday, hour, ...change } });
  const yours = windowForReader(s);
  const helm = u.installed_with === "helm";
  const noUpdater = u.updater.state === "not_installed";
  const app = useDesktopInstall();
  const ownComputer = onOwnComputer(u, app);
  return (
    <Section
      spacing="settings"
      title={helm || (ownComputer && !app) ? t("instance.updates.channel", "Releases") : t("instance.updates.howAndWhen", "How and when")}
    >
      <SettingsGroup>
        {ownComputer && app && (
          <SettingsRow
            title={t("instance.updates.mode", "How updates install")}
            description={
              app.automatic
                ? t("instance.updates.appNote", "The app installs them once it has been in the background for 10 minutes.")
                : t("instance.updates.manualNote", "Nothing installs until an admin presses Update now.")
            }
            control={
              <Segmented
                aria-label={t("instance.updates.mode", "How updates install")}
                size="sm"
                value={app.automatic ? "automatic" : "manual"}
                onValueChange={(next) => chooseInstallUpdates(next === "automatic")}
                options={[
                  { value: "automatic", label: t("instance.updates.automatic", "Automatically") },
                  { value: "manual", label: t("instance.updates.manual", "Manually") },
                ]}
              />
            }
          />
        )}
        {!helm && !ownComputer && (
          <SettingsRow
            title={t("instance.updates.mode", "How updates install")}
            description={
              s.mode === "automatic"
                ? t("instance.updates.automaticNote", "A new major version always waits for you.")
                : noUpdater
                  ? t("instance.updates.manualNoUpdater", "Without the updater, you run the installer.")
                  : t("instance.updates.manualNote", "Nothing installs until an admin presses Update now.")
            }
            control={<Mode value={s.mode} noUpdater={noUpdater} save={(mode) => save.mutateAsync({ mode })} />}
          />
        )}
        {!helm && !ownComputer && s.mode === "automatic" && (
          <SettingsRow
            title={t("instance.updates.window", "Update window")}
            description={t("instance.updates.windowNote", "Kaeso may be away for a minute; times are {zone}.", { zone: timezone })}
            control={
              <div className="flex">
                <div className="flex w-fit max-w-full flex-col items-end gap-4">
                  <div className="flex flex-wrap items-center gap-8">
                    <div className="w-140">
                      <SavedSelect
                        aria-label={t("instance.updates.day", "Day")}
                        size="sm"
                        fullWidth
                        value={frequency === "weekly" ? weekday : DAILY}
                        waits={save.isPending}
                        save={(d) => plan(d === DAILY ? { frequency: "daily" } : { frequency: "weekly", weekday: d as UpdateWeekday })}
                        options={[
                          { value: DAILY, label: t("instance.updates.everyDay", "Every day") },
                          ...WEEKDAYS.map((value, i) => ({ value, label: t("instance.updates.everyWeekday", "Every {day}", { day: weekdayName(i) }) })),
                        ]}
                      />
                    </div>
                    <div className="w-96">
                      <SavedSelect
                        aria-label={t("instance.updates.time", "Time")}
                        size="sm"
                        fullWidth
                        value={String(hour)}
                        waits={save.isPending}
                        save={(h) => plan({ hour: Number(h) })}
                        options={HOURS.map((h) => ({ value: String(h), label: hourLabel(h) }))}
                      />
                    </div>
                  </div>
                  {yours && (
                    <Text variant="small" tone="secondary" tabular>
                      {t("instance.updates.forYou", "{time} for you", { time: yours })}
                    </Text>
                  )}
                </div>
              </div>
            }
          />
        )}
        <SettingsRow
          title={t("instance.updates.prereleases", "Pre-releases too")}
          description={t("instance.updates.prereleasesNote", "Also offers release candidates.")}
          control={
            <SavedSwitch
              aria-label={t("instance.updates.prereleases", "Pre-releases too")}
              checked={s.channel === "prerelease"}
              save={(on) => save.mutateAsync({ channel: on ? "prerelease" : "stable" })}
            />
          }
        />
        <AnnouncementsRow query={announcements} />
      </SettingsGroup>
    </Section>
  );
}

/** The section while the settings load, with the rows it has when updates install by themselves, as most installs do. */
export function UpdateSettingsLoading() {
  const { timezone } = useSession();
  return (
    <SettingsLoading
      sections={[
        {
          title: t("instance.updates.howAndWhen", "How and when"),
          rows: [
            {
              title: t("instance.updates.mode", "How updates install"),
              hint: t("instance.updates.automaticNote", "A new major version always waits for you."),
              control: "field",
            },
            {
              title: t("instance.updates.window", "Update window"),
              hint: t("instance.updates.windowNote", "Kaeso may be away for a minute; times are {zone}.", { zone: timezone }),
              control: "field",
            },
            {
              title: t("instance.updates.prereleases", "Pre-releases too"),
              hint: t("instance.updates.prereleasesNote", "Also offers release candidates."),
              control: "switch",
            },
            {
              title: t("instance.announcements.title", "Announcements from Kaeso"),
              hint: announcementsHint(),
              control: "switch",
            },
          ],
        },
      ]}
    />
  );
}
