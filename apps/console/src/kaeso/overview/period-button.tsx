import { forwardRef } from "react";
import { Button, icons, type ButtonProps } from "@logicplanes/kaeso-ui";
import { t } from "~/i18n";
import type { Home } from "./home";
import { WINDOWS } from "./home-search";

export const PeriodButton = forwardRef<HTMLButtonElement, { home: Home } & Omit<ButtonProps, "children">>(function PeriodButton({ home, ...props }, ref) {
  return (
    <Button ref={ref} size="sm" variant="ghost" trailingIcon={icons.chevronDown} {...props} aria-description={t("kaeso.home.window", "Days shown")}>
      {t("kaeso.home.days", "{count}d", { count: WINDOWS[home.window] })}
    </Button>
  );
});
