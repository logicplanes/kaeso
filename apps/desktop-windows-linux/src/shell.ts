import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import type { LogLine, LogShell, Place, Shell } from "./types";

function listen<T>(event: string, listener: (payload: T) => void): () => void {
  const stop = getCurrentWebview().listen<T>(event, ({ payload }) => listener(payload));
  return () => void stop.then((unlisten) => unlisten());
}

export const shell: Shell = {
  snapshot: () => invoke("snapshot"),
  checkAddress: (text) => invoke("check_address", { text }),
  addInstance: (address) => invoke("add_instance", { address }),
  openInstance: (id) => invoke("open_instance", { id }),
  retryInstance: (id, starts) => invoke("retry_instance", { id, starts }),
  renameInstance: (id, name) => invoke("rename_instance", { id, name }),
  removeInstance: (id) => invoke("remove_instance", { id }),
  moveInstance: (id, to) => invoke("move_instance", { id, to }),
  showSelector: () => invoke("show_selector"),
  closeSelector: () => invoke("close_selector"),
  openInBrowser: (id) => invoke("open_in_browser", { id }),
  copyAddress: (id) => invoke("copy_address", { id }),
  onChange: (listener) => listen("changed", listener),
  localState: () => invoke("local_state"),
  localLook: () => invoke("local_look"),
  localSetUp: (name, port, localServers) => invoke("local_set_up", { name, port, localServers }),
  localStart: (name) => invoke("local_start", { name }),
  localStop: (name) => invoke("local_stop", { name }),
  localRestart: (name) => invoke("local_restart", { name }),
  localUpdate: (name, stepsRead) => invoke("local_update", { name, stepsRead }),
  localRemove: (name, address, instance) => invoke("local_remove", { name, address, instance }),
  localCancel: (name) => invoke("local_cancel", { name }),
  localTryNow: (name) => invoke("local_try_now", { name }),
  localWatch: (name) => invoke("local_watch", { name }),
  localDismiss: (name) => invoke("local_dismiss", { name }),
  localSetAutomatic: (name, automatic) => invoke("local_set_automatic", { name, automatic }),
  localSetServers: (name, on) => invoke("local_set_servers", { name, on }),
  localShowLog: (name) => invoke("local_show_log", { name }),
  localReveal: (name) => invoke("local_reveal", { name }),
  localCopyApiAddress: (name) => invoke("local_copy_api_address", { name }),
  localCopyDetails: (name) => invoke("local_copy_details", { name }),
  localOpenGuide: (which) => invoke("local_open_guide", { which }),
  localOpenNotes: (name) => invoke("local_open_notes", { name }),
  onLocal: (listener) => listen("local", listener),
  onGo: (listener) => listen<Place>("go", listener),
};

export const logShell: LogShell = {
  snapshot: () => invoke("snapshot"),
  follow: (service, run) => invoke("local_follow_log", { service, run }),
  read: () => invoke("local_log_read"),
  save: (text) => invoke("local_save_log", { text }),
  onLines: (listener) => listen<{ run: number; lines: LogLine[] }>("local-log", ({ run, lines }) => listener(run, lines)),
  onShown: (listener) => listen("local-log-shown", listener),
};
