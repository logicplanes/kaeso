import { Button, Segmented, icons, useTheme, type ThemePreference } from "@logicplanes/kaeso-ui";

export function ThemeControl() {
  const { theme, setTheme } = useTheme();
  return (
    <Segmented
      aria-label="Theme"
      size="sm"
      value={theme}
      onValueChange={(value) => setTheme(value as ThemePreference)}
      options={[
        { value: "system", icon: icons.themeSystem, "aria-label": "System" },
        { value: "light", icon: icons.themeLight, "aria-label": "Light" },
        { value: "dark", icon: icons.themeDark, "aria-label": "Dark" },
      ]}
    />
  );
}

export function DarkModeOffer() {
  const { resolvedTheme, setTheme } = useTheme();
  if (resolvedTheme === "dark") return null;
  return <Button onClick={() => setTheme("dark")}>Use dark mode</Button>;
}
