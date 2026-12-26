import { useState } from "react";
import { WindowTabs, icons, type WindowTab } from "@logicplanes/kaeso-ui";
import { StateCell, StateMatrix, StateRow, StateSection } from "~/lib/states";

export const meta = {
  title: "WindowTabs",
  description: "Deprecated: the next minor release removes it. The tabs of a desktop app window on its title band, every one as wide as the others.",
  moved: {
    to: "tabs",
    says: "WindowTabs is deprecated: the next minor release removes it. The pages of an app stand in its sidebar, the views of a page in Tabs.",
  },
  entry: "window-tabs",
  import: "WindowTabs",
  keyboard: [
    ["Left Right", "Brings the previous or next tab forward"],
    ["Home End", "Brings the first or last tab forward"],
  ],
  a11y: [
    "role=tablist with one tab stop: the tab in front takes the focus, the others are reached with the arrow keys.",
    "Each tab is named by its page's title, which a tooltip shows in full when the label is cut; a working tab says so with aria-busy.",
    "The close button is named Close tab and shows while the pointer is over the tab; Close tab in the tab's menu and the middle button do the same.",
    "Opening and closing a tab animate its width for 150ms, and dragging moves the others aside; with reduced motion the row changes at once.",
  ],
};
export const examples = [
  { id: "row", title: "Tabs on a title band", fn: "Row" },
  { id: "overflow", title: "More tabs than fit", fn: "Overflow" },
  { id: "compact", title: "A narrow window", fn: "Compact" },
];

const PAGES: WindowTab[] = [
  { id: "overview", title: "Overview", icon: icons.overview },
  { id: "logs", title: "Request logs", icon: icons.requestLog },
  { id: "keys", title: "API keys", icon: icons.key },
  { id: "playground", title: "Playground", icon: icons.playground, busy: true },
  { id: "models", title: "Models", icon: icons.model },
  { id: "limits", title: "Limits", icon: icons.limit },
  { id: "members", title: "Members", icon: icons.member },
  { id: "usage", title: "Usage", icon: icons.usage },
  { id: "providers", title: "Providers", icon: icons.provider },
  { id: "routes", title: "Aliases", icon: icons.route },
  { id: "audit", title: "Audit log", icon: icons.audit },
  { id: "security", title: "Security", icon: icons.security },
];

function Band({ count, width, layout }: { count: number; width: string; layout?: "row" | "compact" }) {
  const [tabs, setTabs] = useState(PAGES.slice(0, count));
  const [current, setCurrent] = useState(PAGES[0]?.id ?? "");
  return (
    <div className={`flex h-38 items-center ${width}`}>
      <WindowTabs
        tabs={tabs}
        current={current}
        layout={layout}
        onSelect={setCurrent}
        onClose={(id) => setTabs((all) => (all.length > 1 ? all.filter((t) => t.id !== id) : all))}
        onNew={() => {
          const id = `overview-${Date.now()}`;
          setTabs((all) => [...all, { id, title: "Overview", icon: icons.overview }]);
          setCurrent(id);
        }}
        onMove={(id, to) =>
          setTabs((all) => {
            const moved = all.find((t) => t.id === id);
            if (!moved) return all;
            const rest = all.filter((t) => t.id !== id);
            rest.splice(to, 0, moved);
            return rest;
          })
        }
        onCloseOthers={(id) => setTabs((all) => all.filter((t) => t.id === id))}
        onDuplicate={(id) =>
          setTabs((all) => {
            const at = all.findIndex((t) => t.id === id);
            const copy = all[at];
            return copy ? [...all.slice(0, at + 1), { ...copy, id: `${copy.id}-${Date.now()}`, busy: false }, ...all.slice(at + 1)] : all;
          })
        }
        onCopyLink={() => undefined}
      />
    </div>
  );
}

export function Row() {
  return <Band count={3} width="w-720" />;
}
export function Overflow() {
  return <Band count={12} width="w-720" />;
}
export function Compact() {
  return <Band count={6} width="w-320" layout="compact" />;
}

function One({ force, busy, front }: { force?: string; busy?: boolean; front?: boolean }) {
  const tabs: WindowTab[] = [
    { id: "keys", title: "API keys", icon: icons.key, busy: busy === true },
    { id: "logs", title: "Request logs", icon: icons.requestLog },
  ];
  return (
    <div className="flex h-38 w-480 items-center">
      <WindowTabs
        tabs={tabs}
        current={front ? "keys" : "logs"}
        onSelect={() => undefined}
        onClose={() => undefined}
        onNew={() => undefined}
        {...(force ? { "data-force": force } : {})}
      />
    </div>
  );
}

const COLUMNS = ["Rest", "Hover", "Pressed", "Focus"];
const FORCES: { id: string; force?: string }[] = [
  { id: "rest" },
  { id: "hover", force: "hover" },
  { id: "pressed", force: "pressed" },
  { id: "focus", force: "focus" },
];

export function States() {
  return (
    <>
      <StateMatrix title="Tabs" columns={COLUMNS}>
        <StateRow label="In front">
          {FORCES.map((f) => (
            <StateCell key={f.id} id={`front-${f.id}`}>
              <One front {...(f.force ? { force: f.force } : {})} />
            </StateCell>
          ))}
        </StateRow>
        <StateRow label="Behind">
          {FORCES.map((f) => (
            <StateCell key={f.id} id={`behind-${f.id}`}>
              <One {...(f.force ? { force: f.force } : {})} />
            </StateCell>
          ))}
        </StateRow>
        <StateRow label="Working">
          <StateCell id="busy-front">
            <One front busy />
          </StateCell>
          <StateCell id="busy-behind">
            <One busy />
          </StateCell>
        </StateRow>
      </StateMatrix>
      <StateSection title="Twelve tabs in a band of 720px: the rest in the menu">
        <Band count={12} width="w-720" />
      </StateSection>
    </>
  );
}
