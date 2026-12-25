import { Button, ThemeMenu, useTheme } from "@logicplanes/kaeso-ui";

export function ThemeControl() {
  return <ThemeMenu />;
}

export function DarkModeOffer() {
  const { resolvedTheme, setTheme } = useTheme();
  if (resolvedTheme === "dark") return null;
  return <Button onClick={() => setTheme("dark")}>Use dark mode</Button>;
}
