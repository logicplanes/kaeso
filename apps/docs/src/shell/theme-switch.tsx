import { Segmented, icons, useTheme, type ThemePreference } from "@logicplanes/kaeso-ui";
import { useText } from "../i18n/text";

export function ThemeSwitch() {
  const t = useText();
  const { theme, setTheme } = useTheme();
  return (
    <Segmented
      aria-label={t("search.theme")}
      size="sm"
      value={theme}
      onValueChange={(value) => setTheme(value as ThemePreference)}
      options={[
        { value: "system", icon: icons.themeSystem, "aria-label": t("theme.systemName") },
        { value: "light", icon: icons.themeLight, "aria-label": t("theme.lightName") },
        { value: "dark", icon: icons.themeDark, "aria-label": t("theme.darkName") },
      ]}
    />
  );
}
