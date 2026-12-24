import { Button, icons } from "@logicplanes/kaeso-ui";
import { t } from "~/i18n";
import type { Home } from "./home";
import { WINDOWS } from "./home-search";

/** The button that says the period; it stands in its place before its menu's code is in. */
export const periodButton = (home: Home) => {
  const days = t("kaeso.home.days", "{count}d", { count: WINDOWS[home.window] });
  return (
    <Button size="sm" variant="ghost" trailingIcon={icons.chevronDown} aria-label={`${days}, ${t("kaeso.home.window", "Days shown")}`}>
      {days}
    </Button>
  );
};
