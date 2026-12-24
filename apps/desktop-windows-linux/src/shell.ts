import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import type { Shell } from "./types";

export const shell: Shell = {
  snapshot: () => invoke("snapshot"),
  checkAddress: (text) => invoke("check_address", { text }),
  addInstance: (address) => invoke("add_instance", { address }),
  openInstance: (id) => invoke("open_instance", { id }),
  retryInstance: (id) => invoke("retry_instance", { id }),
  renameInstance: (id, name) => invoke("rename_instance", { id, name }),
  removeInstance: (id) => invoke("remove_instance", { id }),
  moveInstance: (id, to) => invoke("move_instance", { id, to }),
  showSelector: () => invoke("show_selector"),
  closeSelector: () => invoke("close_selector"),
  openInBrowser: (id) => invoke("open_in_browser", { id }),
  copyAddress: (id) => invoke("copy_address", { id }),
  onChange: (listener) => {
    const stop = getCurrentWebview().listen("changed", listener);
    return () => void stop.then((unlisten) => unlisten());
  },
};
