import { Menu } from "@logicplanes/kaeso-ui";
import { t } from "~/i18n";
import type { Home } from "./home";
import { WINDOWS, type Window } from "./home-search";
import { periodButton } from "./period-button";

/** The overview's periods behind one quiet button, for the bar of a small window. */
export function PeriodMenu({ home, open, onOpenChange }: { home: Home; open: boolean; onOpenChange: (open: boolean) => void }) {
  return (
    <Menu open={open} onOpenChange={onOpenChange}>
      <Menu.Trigger>{periodButton(home)}</Menu.Trigger>
      <Menu.Content align="end" title={t("kaeso.home.window", "Days shown")}>
        <Menu.RadioGroup value={home.window} onValueChange={(v) => home.setWindow(v as Window)}>
          {(Object.keys(WINDOWS) as Window[]).map((w) => (
            <Menu.RadioItem key={w} value={w} closeOnClick>
              {t("kaeso.home.lastDays", "Last {count} days", { count: WINDOWS[w] })}
            </Menu.RadioItem>
          ))}
        </Menu.RadioGroup>
      </Menu.Content>
    </Menu>
  );
}
