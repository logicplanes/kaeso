import { useEffect, useLayoutEffect, useState } from "react";
import { useNavigate } from "@tanstack/react-router";
import { Button, Menu, Tabs, icons } from "@logicplanes/kaeso-ui";
import type { SplitBy } from "~/api/queries/usage-split";
import { t } from "~/i18n";
import { useWordWidth } from "~/kaeso/tiles/word-width";
import { useBar, usePhone } from "~/shell/use-phone";
import { fitting } from "./fitting-tabs";
import { splitName } from "./words";

export interface BoardTabsProps {
  /** Whether it chooses what one open group is split into. */
  within: boolean;
  /** Left out where nothing is to choose, only the way back. */
  chosen: SplitBy | undefined;
  first: readonly SplitBy[];
  more: readonly SplitBy[];
  /** The page that shows the calls of tools, which have neither cost nor tokens and so no board. */
  tools?: string | undefined;
  onChoose: (by: SplitBy) => void;
  back?: { label: string; go: () => void } | undefined;
}

const GAP = 8;
// What stands around the words: in a tab, in the button "More" with its arrow, and in the way back.
const TAB = 28;
const MORE = 40;
const BACK = 48;
const ICON = 32;

/** How much of the page's bar is left between where the tabs begin and the actions at its end; all of it where they stand under the bar. */
function useRoomInBar(under: boolean): [(el: HTMLElement | null) => void, number] {
  const [el, setEl] = useState<HTMLElement | null>(null);
  const [room, setRoom] = useState(Infinity);
  useLayoutEffect(() => {
    if (!el) return;
    // Only the bar and its actions are observed, never the tabs: those change with what is measured here.
    const watch = new ResizeObserver(() => {
      const bar = el.closest("header");
      const end = bar?.querySelector(".page-head-actions")?.getBoundingClientRect();
      setRoom(bar && end && bar.getBoundingClientRect().width > 0 ? Math.floor(end.left - el.getBoundingClientRect().left) - GAP : Infinity);
    });
    // The bar takes the tabs in after they are drawn, still before the frame is.
    queueMicrotask(() => {
      const bar = el.closest("header");
      for (const part of [bar, bar?.querySelector(".page-head-actions")]) if (part) watch.observe(part);
    });
    return () => watch.disconnect();
  }, [el, under]);
  return [setEl, under ? Infinity : room];
}

// Whether somebody has just chosen another split. What was pressed goes: a menu's item is a tab then, and a page of its own has new
// tabs. So the focus goes on to the chosen one.
let chose = false;

/** What a board is split by: as many of the usual ones as tabs as the bar has room for in whole words, every other one behind "More". The chosen one is always a tab. */
export function BoardTabs({ within, chosen, first, more, tools, onChoose, back }: BoardTabsProps) {
  const navigate = useNavigate();
  const [bar, room] = useRoomInBar(useBar());
  useEffect(() => {
    if (!chose) return;
    chose = false;
    // The bar takes the tabs in after they are drawn, which would take the focus from them again.
    const frame = requestAnimationFrame(() => {
      if (document.activeElement === document.body) document.querySelector<HTMLElement>("[role=tab][aria-selected=true]")?.focus();
    });
    return () => cancelAnimationFrame(frame);
  }, [chosen]);
  const choose = (x: SplitBy) => {
    chose = true;
    onChoose(x);
  };
  const wide = useWordWidth();
  const word = t("kaeso.analytics.more", "More");
  const all = [...first, ...more.filter((x) => x === chosen)];
  // Not on a phone, where the tabs have a line of their own.
  const narrow = usePhone() && room < Infinity;
  const free = room - (back ? (narrow ? ICON : wide(back.label) + BACK) + GAP : 0) - wide(word) - MORE - GAP;
  const shown = fitting(all, chosen, (x) => wide(splitName(x)) + TAB, free);
  const hidden = [...first, ...more].filter((x) => !shown.includes(x));
  return (
    <div ref={bar} className="flex items-center gap-8">
      {back && (
        // Under a phone's bar each part brings the page's edges, which a button would draw into itself.
        <span className="bar:-mr-gutter">
          <Button
            size="sm"
            {...(narrow ? { icon: icons.chevronLeft, "aria-label": back.label } : { leadingIcon: icons.chevronLeft, children: back.label })}
            onClick={back.go}
          />
        </span>
      )}
      {chosen && (
        <>
          <Tabs key={within ? "within" : "all"} variant="pill" value={chosen} onValueChange={(v) => choose(v as SplitBy)}>
            <Tabs.List aria-label={within ? t("kaeso.analytics.splitBy", "Split by") : t("project.analytics.views", "Analytics views")}>
              {shown.map((x) => (
                <Tabs.Tab key={x} value={x}>
                  {splitName(x)}
                </Tabs.Tab>
              ))}
            </Tabs.List>
          </Tabs>
          <Menu>
            <Menu.Trigger>
              <Button size="sm" variant="quiet" trailingIcon={icons.chevronDown}>
                {word}
              </Button>
            </Menu.Trigger>
            <Menu.Content>
              {hidden.map((x) => (
                <Menu.Item key={x} onClick={() => choose(x)}>
                  {splitName(x)}
                </Menu.Item>
              ))}
              {tools && <Menu.Item onClick={() => void navigate({ to: tools })}>{t("kaeso.analytics.tools", "Tools")}</Menu.Item>}
            </Menu.Content>
          </Menu>
        </>
      )}
    </div>
  );
}
