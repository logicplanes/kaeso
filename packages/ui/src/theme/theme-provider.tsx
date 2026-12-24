import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { PhoneSheetsContext } from "../utils/phone-sheets.js";

export type ThemePreference = "system" | "light" | "dark";
export type ResolvedTheme = "light" | "dark";

export const THEME_STORAGE_KEY = "kaeso:theme";
const THEME_EVENT = "kaeso:theme-change";

const modalitySource = `if(!window.__kModality){window.__kModality=1;document.addEventListener("pointerdown",function(){d.setAttribute("data-k-pointer","")},true);document.addEventListener("keydown",function(e){if(!e.metaKey&&!e.ctrlKey&&!e.altKey){d.removeAttribute("data-k-pointer")}},true)}`;

export function installFocusModality(): void {
  if (typeof document === "undefined") return;
  const w = window as unknown as { __kModality?: number | undefined };
  if (w.__kModality) return;
  w.__kModality = 1;
  const d = document.documentElement;
  document.addEventListener("pointerdown", () => d.setAttribute("data-k-pointer", ""), true);
  document.addEventListener(
    "keydown",
    (e) => {
      if (!e.metaKey && !e.ctrlKey && !e.altKey) d.removeAttribute("data-k-pointer");
    },
    true,
  );
}

const themeScriptFor = (key: string) =>
  `(function(){var d=document.documentElement;try{var t=localStorage.getItem("${key}");if(t==="light"||t==="dark"){d.setAttribute("data-theme",t)}}catch(e){}${modalitySource}})();`;

export const themeScript = themeScriptFor(THEME_STORAGE_KEY);

interface ThemeContextValue {
  theme: ThemePreference;
  resolvedTheme: ResolvedTheme;
  setTheme: (theme: ThemePreference) => void;
}

const ThemeContext = createContext<ThemeContextValue | null>(null);

function readStored(fallback: ThemePreference): ThemePreference {
  try {
    const v = localStorage.getItem(THEME_STORAGE_KEY);
    return v === "light" || v === "dark" ? v : fallback;
  } catch {
    return fallback;
  }
}

function systemTheme(): ResolvedTheme {
  if (typeof window === "undefined" || !window.matchMedia) return "light";
  return window.matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light";
}

export interface ThemeProviderProps {
  children: ReactNode;
  defaultTheme?: ThemePreference | undefined;
  target?: (() => HTMLElement) | undefined;
  /** `false` keeps menus, selects and popovers beside their button on a phone; by default they come from the foot of its screen. */
  sheetsOnPhone?: boolean | undefined;
}

// Every color changes at once; without this, each control's color transition replays the switch on its own,
// showing light controls on a dark page for a moment.
function holdTransitions(el: HTMLElement): () => void {
  el.setAttribute("data-k-theming", "");
  void getComputedStyle(el).color;
  const settled = requestAnimationFrame(() => el.removeAttribute("data-k-theming"));
  return () => {
    cancelAnimationFrame(settled);
    el.removeAttribute("data-k-theming");
  };
}

export function ThemeProvider({ children, defaultTheme = "system", target, sheetsOnPhone = true }: ThemeProviderProps) {
  const [chosen, setThemeState] = useState<ThemePreference | null>(null);
  const [system, setSystem] = useState<ResolvedTheme>("light");
  const theme = chosen ?? defaultTheme;
  const root = useRef(target);
  root.current = target;

  useEffect(() => {
    installFocusModality();
    setThemeState(readStored(defaultTheme));
    setSystem(systemTheme());
    const mq = window.matchMedia?.("(prefers-color-scheme: dark)");
    const onChange = () => {
      holdTransitions(root.current ? root.current() : document.documentElement);
      setSystem(mq.matches ? "dark" : "light");
    };
    const follow = (event: Event) => setThemeState((event as CustomEvent<ThemePreference>).detail);
    mq?.addEventListener("change", onChange);
    window.addEventListener(THEME_EVENT, follow);
    return () => {
      mq?.removeEventListener("change", onChange);
      window.removeEventListener(THEME_EVENT, follow);
    };
  }, [defaultTheme]);

  useEffect(() => {
    if (chosen === null) return;
    const el = target ? target() : document.documentElement;
    const next = chosen === "system" ? null : chosen;
    // On mount the head script has usually applied this theme already. Holding transitions then would restyle the
    // whole page twice for nothing, which on a large page is the longest task of its load.
    if (el.getAttribute("data-theme") === next) return;
    const release = holdTransitions(el);
    if (next === null) el.removeAttribute("data-theme");
    else el.setAttribute("data-theme", next);
    return release;
  }, [chosen, target]);

  const setTheme = useCallback((next: ThemePreference) => {
    setThemeState(next);
    try {
      if (next === "system") localStorage.removeItem(THEME_STORAGE_KEY);
      else localStorage.setItem(THEME_STORAGE_KEY, next);
    } catch {}
    window.dispatchEvent(new CustomEvent<ThemePreference>(THEME_EVENT, { detail: next }));
  }, []);

  const value = useMemo<ThemeContextValue>(() => ({ theme, resolvedTheme: theme === "system" ? system : theme, setTheme }), [theme, system, setTheme]);
  return (
    <ThemeContext.Provider value={value}>
      <PhoneSheetsContext.Provider value={sheetsOnPhone}>{children}</PhoneSheetsContext.Provider>
    </ThemeContext.Provider>
  );
}
ThemeProvider.displayName = "ThemeProvider";

export function useTheme(): ThemeContextValue {
  const ctx = useContext(ThemeContext);
  if (!ctx) {
    return { theme: "system", resolvedTheme: "light", setTheme: () => undefined };
  }
  return ctx;
}
