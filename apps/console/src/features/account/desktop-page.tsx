import { Button, Section, SettingsGroup, SettingsRow, Switch } from "@logicplanes/kaeso-ui";
import { t } from "~/i18n";
import { checkForUpdates, chooseAutomaticUpdates, desktopShell, useDesktopUpdates } from "~/shell/desktop";
import { SettingsPage } from "~/shell/settings-page";

export function DesktopPage() {
  const updates = useDesktopUpdates();
  const platform = desktopShell()?.platform;
  const apps = {
    macos: t("account.desktopMac", "Kaeso app for Mac"),
    windows: t("account.desktopWindows", "Kaeso app for Windows"),
    linux: t("account.desktopLinux", "Kaeso app for Linux"),
  };
  const version = updates?.version ? t("account.desktopVersion", "Version {version}", { version: updates.version }) : undefined;
  return (
    <SettingsPage
      title={t("account.desktop", "Desktop")}
      context={t("account.title", "Account")}
      plain
      description={t("account.desktopHint", "The Kaeso app on this computer and how it updates.")}
    >
      {platform && (
        <Section spacing="settings">
          <SettingsGroup>
            <SettingsRow
              title={apps[platform]}
              description={updates ? version : t("account.desktopNoUpdates", "This copy of the app doesn't update itself.")}
              control={
                updates && (
                  <Button size="sm" onClick={() => checkForUpdates()}>
                    {t("account.checkForUpdates", "Check for updates")}
                  </Button>
                )
              }
            />
            {updates && (
              <SettingsRow
                title={t("account.installUpdates", "Install updates automatically")}
                description={t("account.installUpdatesHint", "When off, the app asks first and shows what's new.")}
                control={
                  <Switch
                    aria-label={t("account.installUpdates", "Install updates automatically")}
                    checked={updates.automatic}
                    onCheckedChange={(on) => chooseAutomaticUpdates(on)}
                  />
                }
              />
            )}
          </SettingsGroup>
        </Section>
      )}
    </SettingsPage>
  );
}
