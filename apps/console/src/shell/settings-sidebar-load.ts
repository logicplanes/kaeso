import type { SettingsPanel } from "./settings-sidebar";

let loaded: { SettingsPanel: typeof SettingsPanel } | undefined;
let loading: Promise<{ SettingsPanel: typeof SettingsPanel }> | undefined;

export function loadSettingsSidebar() {
  loading ??= import("./settings-sidebar").then((m) => (loaded = { SettingsPanel: m.SettingsPanel }));
  return loading;
}

export const loadedSettingsSidebar = () => loaded;
