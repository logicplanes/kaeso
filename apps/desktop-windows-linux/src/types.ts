export type Problem =
  | { kind: "not-kaeso" }
  | { kind: "host-not-found" }
  | { kind: "unreachable" }
  | { kind: "timed-out" }
  | { kind: "gateway"; status: number }
  | { kind: "certificate" };

export type Front =
  | { kind: "selector" }
  | { kind: "connecting"; instance: string }
  | { kind: "problem"; instance: string; problem: Problem }
  | { kind: "page"; instance: string };

export interface Instance {
  id: string;
  name: string;
  address: string;
}

export interface Snapshot {
  locale: string;
  platform: "windows" | "linux";
  front: Front;
  current: string | null;
  instances: Instance[];
  trouble: "newer" | "broken" | "unusable" | null;
  list: string;
}

export type AddressCheck =
  | { status: "invalid"; reason: "empty" | "insecure" }
  | { status: "known"; id: string; name: string }
  | { status: "kaeso"; url: string }
  | { status: "problem"; url: string; address: string; problem: Problem };

export interface Shell {
  snapshot: () => Promise<Snapshot>;
  checkAddress: (text: string) => Promise<AddressCheck>;
  addInstance: (address: string) => Promise<string>;
  openInstance: (id: string) => Promise<void>;
  retryInstance: (id: string) => Promise<void>;
  renameInstance: (id: string, name: string) => Promise<void>;
  removeInstance: (id: string) => Promise<void>;
  moveInstance: (id: string, to: number) => Promise<void>;
  showSelector: () => Promise<void>;
  closeSelector: () => Promise<void>;
  openInBrowser: (id: string) => Promise<void>;
  copyAddress: (id: string) => Promise<void>;
  onChange: (listener: () => void) => () => void;
}
