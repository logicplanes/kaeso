import { useState } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { Select, SettingsGroup, SettingsRow, Section, Slider, Switch, icons, useTheme } from "@logicplanes/kaeso-ui";
import { formatPercent } from "@logicplanes/kaeso-ui/format";
import { UI_LOCALE_NAMES, UI_LOCALES } from "@logicplanes/kaeso-ui/i18n";
import { api, data } from "~/api/client";
import { useApiMutation } from "~/auth/mutation";
import { sessionQuery, useSession } from "~/auth/session";
import { resolve, t, type LocaleChoice } from "~/i18n";
import { useChangeLocale } from "~/i18n/provider";
import { chooseAutomaticUpdates, chooseSidebar, chooseTransparency, useDesktopAppearance, useDesktopUpdates } from "~/shell/desktop";
import { SettingsPage } from "~/shell/settings-page";

type Theme = "system" | "light" | "dark";

export function AppearancePage() {
  const { theme, setTheme } = useTheme();
  const session = useSession();
  const changeLocale = useChangeLocale();
  const queryClient = useQueryClient();
  const choose = useApiMutation({
    mutationFn: async (locale: LocaleChoice) => data(await api.PATCH("/platform/v1/me", { body: { locale } })).locale,
    invalidates: [["me"]],
    onSuccess: (locale) => {
      queryClient.setQueryData(sessionQuery.queryKey, (s) => (s ? { ...s, locale } : s));
      return changeLocale(locale);
    },
  });
  const choice = choose.isPending && choose.variables ? choose.variables : session.locale;
  const desktop = useDesktopAppearance();
  const updates = useDesktopUpdates();
  const [dragging, setDragging] = useState<number | null>(null);
  const sidebarLabels: Record<string, string> = {
    translucent: t("account.sidebarTranslucent", "Translucent"),
    glass: t("account.sidebarGlass", "Liquid Glass"),
    solid: t("account.sidebarSolid", "Solid"),
  };
  return (
    <SettingsPage
      title={t("account.appearance", "Appearance")}
      context={t("account.title", "Account")}
      description={t("account.appearanceHint", "The console's theme in this browser, and its language.")}
    >
      <Section spacing="settings">
        <SettingsGroup>
          <SettingsRow
            title={t("account.theme", "Theme")}
            description={t("account.themeHint", "System follows your device; saved in this browser.")}
            control={
              <Select
                aria-label={t("account.theme", "Theme")}
                size="sm"
                value={theme}
                onValueChange={(v) => setTheme(v as Theme)}
                options={[
                  { value: "system", label: t("account.themeSystem", "System"), icon: icons.themeSystem },
                  { value: "light", label: t("account.themeLight", "Light"), icon: icons.themeLight },
                  { value: "dark", label: t("account.themeDark", "Dark"), icon: icons.themeDark },
                ]}
              />
            }
          />
          <SettingsRow
            title={t("account.language", "Language")}
            description={t("account.languageHint", "Automatic follows your browser; saved to your account.")}
            control={
              <Select
                aria-label={t("account.language", "Language")}
                size="sm"
                value={choice}
                disabled={choose.isPending}
                onValueChange={(v) => choose.mutate(v as LocaleChoice)}
                options={[
                  { value: "auto", label: t("account.languageAuto", "Automatic ({language})", { language: UI_LOCALE_NAMES[resolve("auto")] }) },
                  ...UI_LOCALES.map((l) => ({ value: l, label: UI_LOCALE_NAMES[l] })),
                ]}
              />
            }
          />
          {desktop && (
            <SettingsRow
              title={t("account.sidebar", "Sidebar")}
              description={t("account.sidebarHint", "How the sidebar looks in the Kaeso app for Mac.")}
              control={
                <Select
                  aria-label={t("account.sidebar", "Sidebar")}
                  size="sm"
                  value={desktop.sidebar}
                  onValueChange={(v) => chooseSidebar(v)}
                  options={desktop.styles.flatMap((s) => (sidebarLabels[s] ? [{ value: s, label: sidebarLabels[s] }] : []))}
                />
              }
            />
          )}
          {desktop && (
            <SettingsRow
              title={t("account.transparency", "Transparency")}
              description={t("account.transparencyHint", "How much of the desktop shows through the sidebar.")}
              control={
                <Slider
                  aria-label={t("account.transparency", "Transparency")}
                  className="w-200"
                  min={0}
                  max={100}
                  step={5}
                  disabled={desktop.sidebar === "solid"}
                  value={dragging ?? Math.round(desktop.transparency * 100)}
                  formatValue={(v) => formatPercent(v / 100, 0)}
                  onValueChange={(v) => {
                    const amount = [v].flat()[0] ?? 0;
                    setDragging(amount);
                    chooseTransparency(amount / 100);
                  }}
                  onValueCommitted={() => setDragging(null)}
                />
              }
            />
          )}
        </SettingsGroup>
      </Section>
      {updates && (
        <Section spacing="settings" title={t("account.appUpdates", "App updates")}>
          <SettingsGroup>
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
          </SettingsGroup>
        </Section>
      )}
    </SettingsPage>
  );
}
