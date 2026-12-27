import { forwardRef, Fragment, useSyncExternalStore, type HTMLAttributes, type ReactNode, type Ref } from "react";
import { cn } from "../../utils/cn.js";
import { englishText, useUiText, type UiText } from "../../i18n/context.js";

// A cap is filled and has no ring: a ring is for what can be pressed on the screen. The fill is a share of the key's own
// color, so it shows on every ground, a grey field, an ink button or one that is off.
export const KAESO_KBD_VARIANTS = {
  tone: {
    default: { classes: "rounded-kbd bg-current/10 text-fg-secondary", description: "On a page, in a list or in a field" },
    inherit: { classes: "rounded-kbd bg-current/10", description: "In a button or on ink, in the color of the words beside it" },
    plain: { classes: "min-w-0 px-0", description: "Without a cap, in the color of the row: in a menu, a tooltip or the search window" },
    onInk: { classes: "rounded-kbd bg-current/10 text-on-ink", description: "Deprecated: goes with the next minor release. Use `inherit`" },
  },
} as const;
export const KAESO_KBD_DEFAULT_VARIANTS = { tone: "default" } as const;

// Client hints name the platform where the browser sends them (Chromium); elsewhere `platform` still does. A server render
// and a test without either stay on Ctrl, so their output doesn't depend on the machine.
const isMac = () => {
  if (typeof navigator === "undefined") return false;
  const hinted = (navigator as Navigator & { userAgentData?: { platform?: string | undefined } | undefined }).userAgentData?.platform;
  return /^(?:mac|iphone|ipad|ipod|ios)/i.test(hinted || navigator.platform || "");
};
const subscribePlatform = () => () => undefined;
const useMac = () => useSyncExternalStore(subscribePlatform, isMac, () => false);

function modifiers(t: UiText): Record<string, [mac: string, other: string, name: string, otherName?: string]> {
  const ctrl = t("kbd.ctrl", "Ctrl");
  const option = t("kbd.optionName", "Option");
  const control = t("kbd.controlName", "Control");
  return {
    mod: ["⌘", ctrl, t("kbd.commandName", "Command"), control],
    cmd: ["⌘", ctrl, t("kbd.commandName", "Command"), control],
    ctrl: ["⌃", ctrl, control],
    alt: ["⌥", "Alt", option, "Alt"],
    option: ["⌥", "Alt", option, "Alt"],
    shift: ["⇧", t("kbd.shift", "Shift"), t("kbd.shiftName", "Shift")],
    enter: ["↵", "Enter", t("kbd.enterName", "Enter")],
    esc: ["esc", "Esc", t("kbd.escapeName", "Escape")],
    backspace: ["⌫", t("kbd.backspace", "Backspace"), t("kbd.backspaceName", "Backspace")],
    up: ["↑", "↑", t("kbd.upName", "Up")],
    down: ["↓", "↓", t("kbd.downName", "Down")],
    left: ["←", "←", t("kbd.leftName", "Left")],
    right: ["→", "→", t("kbd.rightName", "Right")],
    tab: ["⇥", "Tab", t("kbd.tabName", "Tab")],
  };
}

const OTHER_NAME: Record<string, string> = { escape: "esc", return: "enter", control: "ctrl", command: "cmd" };

/** The name a key goes by here, also for the ones a browser gives it, such as `Escape` and `ArrowUp`. */
export function keyName(key: string): string {
  const name = key.toLowerCase().replace(/^arrow/, "");
  return OTHER_NAME[name] ?? name;
}

export function keyLabel(key: string, t: UiText = englishText, mac: boolean = isMac()): { visual: string; spoken: string } {
  const m = modifiers(t)[keyName(key)];
  if (!m) return { visual: key.length === 1 ? key.toUpperCase() : key, spoken: key };
  return { visual: mac ? m[0] : m[1], spoken: mac ? m[2] : (m[3] ?? m[2]) };
}

export interface KbdProps extends HTMLAttributes<HTMLElement> {
  children?: ReactNode | undefined;
  keys?: string[][] | string[] | undefined;
  tone?: keyof typeof KAESO_KBD_VARIANTS.tone | undefined;
}

function KeyCap({ children, tone, className, ...props }: KbdProps & { ref?: Ref<HTMLElement> | undefined }) {
  const t = useUiText();
  const mac = useMac();
  const label = typeof children === "string" ? keyLabel(children, t, mac) : null;
  const spoken = label && label.spoken.toLowerCase() !== label.visual.toLowerCase() ? label.spoken : null;
  return (
    <kbd
      className={cn(
        "relative inline-flex h-20 min-w-20 shrink-0 items-center justify-center px-4 font-sans text-caption font-medium tabular",
        KAESO_KBD_VARIANTS.tone[tone ?? "default"].classes,
        className,
      )}
      {...props}
    >
      {spoken ? (
        <>
          <span aria-hidden="true">{label?.visual}</span>
          <span className="sr-only">{spoken}</span>
        </>
      ) : label ? (
        label.visual
      ) : (
        children
      )}
    </kbd>
  );
}

export const Kbd = forwardRef<HTMLElement, KbdProps>(function Kbd({ children, keys, tone = "default", className, ...props }, ref) {
  const t = useUiText();
  if (!keys) {
    return (
      <KeyCap ref={ref} tone={tone} className={className} {...props}>
        {children}
      </KeyCap>
    );
  }
  const steps: string[][] = keys.length > 0 && Array.isArray(keys[0]) ? (keys as string[][]) : [keys as string[]];
  return (
    <span ref={ref} className={cn("inline-flex items-center gap-4 align-middle", className)} {...props}>
      {steps.map((chord, i) => (
        <Fragment key={i}>
          {i > 0 && (
            <span className={cn("text-caption font-medium", tone === "onInk" ? "text-on-ink" : tone === "default" && "text-fg-secondary")}>
              {t("kbd.then", "then")}
            </span>
          )}
          <span className={cn("inline-flex items-center", tone === "plain" ? "gap-4" : "gap-2")}>
            {chord.map((k, j) => (
              <KeyCap key={`${k}-${j}`} tone={tone}>
                {k}
              </KeyCap>
            ))}
          </span>
        </Fragment>
      ))}
    </span>
  );
});
Kbd.displayName = "Kbd";
