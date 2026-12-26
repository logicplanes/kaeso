import { forwardRef } from "react";
import { icons } from "../../icons/vocabulary.js";
import { useTheme, type ThemePreference } from "../../theme/theme-provider.js";
import { Button } from "../button/button.js";
import { Menu } from "../menu/menu.js";
import { Segmented } from "../segmented/segmented.js";
import { useUiText } from "../../i18n/context.js";

export const KAESO_THEME_MENU_VARIANTS = {
  variant: {
    ghost: { classes: "", description: "A ghost circle (default)" },
    secondary: { classes: "", description: "A raised circle" },
  },
} as const;
export const KAESO_THEME_MENU_DEFAULT_VARIANTS = { variant: "ghost" } as const;

export interface ThemeMenuProps {
  display?: "menu" | "segmented" | undefined;
  variant?: keyof typeof KAESO_THEME_MENU_VARIANTS.variant | undefined;
  size?: "sm" | "md" | undefined;
  side?: "top" | "bottom" | undefined;
  align?: "start" | "end" | undefined;
  "data-force"?: string | undefined;
}

/** @deprecated The next minor release removes it; `Segmented` with `useTheme`. */
export const ThemeMenu = forwardRef<HTMLButtonElement, ThemeMenuProps>(function ThemeMenu(
  { display = "menu", variant = "ghost", size = "sm", side = "bottom", align = "end", "data-force": force },
  ref,
) {
  const { theme, resolvedTheme, setTheme } = useTheme();
  const t = useUiText();
  if (display === "segmented")
    return (
      <Segmented
        aria-label={t("themeMenu.theme", "Theme")}
        size={size}
        value={theme}
        onValueChange={(v) => setTheme(v as ThemePreference)}
        data-force={force}
        options={[
          { value: "system", icon: icons.themeSystem, "aria-label": t("themeMenu.system", "System") },
          { value: "light", icon: icons.themeLight, "aria-label": t("themeMenu.light", "Light") },
          { value: "dark", icon: icons.themeDark, "aria-label": t("themeMenu.dark", "Dark") },
        ]}
      />
    );
  return (
    <Menu>
      <Menu.Trigger>
        <Button
          ref={ref}
          icon={resolvedTheme === "dark" ? icons.themeDark : icons.themeLight}
          aria-label={t("themeMenu.theme", "Theme")}
          variant={variant}
          size={size}
          data-force={force}
        />
      </Menu.Trigger>
      <Menu.Content side={side} align={align} className="min-w-180">
        <Menu.RadioGroup value={theme} onValueChange={(v) => setTheme(v as ThemePreference)}>
          <Menu.RadioItem value="system" closeOnClick icon={icons.themeSystem}>
            {t("themeMenu.system", "System")}
          </Menu.RadioItem>
          <Menu.RadioItem value="light" closeOnClick icon={icons.themeLight}>
            {t("themeMenu.light", "Light")}
          </Menu.RadioItem>
          <Menu.RadioItem value="dark" closeOnClick icon={icons.themeDark}>
            {t("themeMenu.dark", "Dark")}
          </Menu.RadioItem>
        </Menu.RadioGroup>
      </Menu.Content>
    </Menu>
  );
});
ThemeMenu.displayName = "ThemeMenu";
