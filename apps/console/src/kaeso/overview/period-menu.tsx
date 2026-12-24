import { Menu } from "@logicplanes/kaeso-ui";
import { t } from "~/i18n";
import type { Home } from "./home";
import { WINDOWS, type Window } from "./home-search";
import { PeriodButton } from "./period-button";

/** The overview's periods behind one quiet button, for the bar of a small window. */
export function PeriodMenu({ home }: { home: Home }) {
  return (
    <Menu>
      <Menu.Trigger>
        <PeriodButton home={home} />
      </Menu.Trigger>
      <Menu.Content align="end" title={t("kaeso.home.window", "Days shown")}>
        <Menu.RadioGroup value={home.window} onValueChange={(v) => home.setWindow(v as Window)}>
          {(Object.keys(WINDOWS) as Window[]).map((w) => (
            <Menu.RadioItem key={w} value={w}>
              {t("kaeso.home.lastDays", "Last {count} days", { count: WINDOWS[w] })}
            </Menu.RadioItem>
          ))}
        </Menu.RadioGroup>
      </Menu.Content>
    </Menu>
  );
}
