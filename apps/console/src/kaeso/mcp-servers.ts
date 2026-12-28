import type { McpProbeProblem, McpServerProbeView, McpServerStatus, McpServerView, McpToolState, ProjectMcpServerView } from "~/api/generated/types";
import { instanceOrigin } from "~/auth/addresses";
import { t } from "~/i18n";
import { withUnseen } from "./unseen";

type Tone = "success" | "warning" | "danger" | "info" | "neutral";
export type Word = { tone: Tone; label: string };

export const HANDLE = /^[a-z0-9]+(?:-[a-z0-9]+)*$/;
export const MAX_HANDLE = 24;

// Clients take only `[a-zA-Z0-9_-]`, and Kaeso writes a handle's hyphens as underscores in tool names.
export const toolPrefix = (handle: string): string => `${(handle || "x").replace(/-/g, "_")}__`;

export const portalUrl = (project: string): string => `${instanceOrigin()}/mcp/${project}`;

export function hostOf(url: string): string {
  try {
    return new URL(url).host;
  } catch {
    return url;
  }
}

/**
 * What a server's connection is, or what stops it: that Kaeso can't reach it or isn't signed in. The organization's list says it
 * here alone, since the time of the last check says nothing about it.
 */
export function serverWord(s: McpServerView): Word {
  const status = statusWord(s.status);
  if (status.tone === "danger") return status;
  // A server without a sign-in, or one whose key the server no longer takes: the connection itself still looks whole.
  return s.status === "signed_out" && s.credential_mode !== "per_user" && s.auth_method === "none" ? status : connectionWord(s);
}

export function connectionWord(s: McpServerView): Word {
  if (s.auth_method === "none") return { tone: "neutral", label: t("orgHome.mcp.connection.none", "No sign-in needed") };
  if (s.credential_mode === "per_user") return { tone: "neutral", label: t("orgHome.mcp.connection.perUser", "Each person signs in") };
  const c = s.connection;
  if (!c) return { tone: "warning", label: t("orgHome.mcp.connection.signedOut", "Signed out") };
  if (c.signed_out || s.status === "signed_out") return { tone: "warning", label: t("orgHome.mcp.connection.signedOut", "Signed out") };
  if (c.kind === "header") return { tone: "neutral", label: t("orgHome.mcp.connection.header", "Sends {header}", { header: c.header_name ?? "" }) };
  return c.account
    ? { tone: "neutral", label: t("orgHome.mcp.connection.account", "Connected as {account}", { account: c.account }) }
    : { tone: "neutral", label: t("orgHome.mcp.connection.connected", "Connected") };
}

/**
 * Whether no call to a server's tools can sign in. The last check can find a key refused while the connection still counts as made;
 * where each person signs in, one of them being signed out says nothing about the others.
 */
export const isSignedOut = (s: ProjectMcpServerView): boolean =>
  s.credential_mode !== "per_user" && (s.status === "signed_out" || (s.auth_method !== "none" && !s.connected));

export function projectServerWord(s: ProjectMcpServerView): Word {
  if (isSignedOut(s)) return statusWord("signed_out");
  if (s.auth_method === "none") return { tone: "neutral", label: t("orgHome.mcp.connection.none", "No sign-in needed") };
  if (s.credential_mode === "per_user") return { tone: "neutral", label: t("orgHome.mcp.connection.perUser", "Each person signs in") };
  return { tone: "neutral", label: t("orgHome.mcp.connection.connected", "Connected") };
}

export type Hint = "read_only" | "destructive" | "open_world";

const HINT_KEYS: Record<Hint, "readOnlyHint" | "destructiveHint" | "openWorldHint"> = {
  read_only: "readOnlyHint",
  destructive: "destructiveHint",
  open_world: "openWorldHint",
};

export const HINTS: Hint[] = ["read_only", "destructive", "open_world"];

export const hintsOf = (annotations: unknown): Hint[] => HINTS.filter((h) => hint(annotations, HINT_KEYS[h]));

export function hintLabel(h: Hint): string {
  if (h === "read_only") return t("project.tools.hint.readOnly", "Read-only");
  if (h === "destructive") return t("project.tools.hint.destructive", "Destructive");
  return t("project.tools.hint.openWorld", "Open world");
}

export function statusWord(status: McpServerStatus): Word {
  switch (status) {
    case "ok":
      return { tone: "success", label: t("orgHome.mcp.status.ok", "Working") };
    case "unreachable":
      return { tone: "danger", label: t("orgHome.mcp.status.unreachable", "Unreachable") };
    case "signed_out":
      return { tone: "warning", label: t("orgHome.mcp.status.signedOut", "Signed out") };
    case "error":
      return { tone: "danger", label: t("orgHome.mcp.status.error", "Answered with an error") };
    default:
      return { tone: "neutral", label: t("orgHome.mcp.status.unchecked", "Not checked yet") };
  }
}

export function toolStateWord(state: McpToolState): Word {
  switch (state) {
    case "changed":
      return { tone: "warning", label: t("orgHome.mcp.tool.changed", "Changed") };
    case "removed":
      return { tone: "neutral", label: t("orgHome.mcp.tool.removed", "Removed") };
    default:
      return { tone: "neutral", label: t("orgHome.mcp.tool.active", "Active") };
  }
}

export function signInLabel(method: "none" | "header" | "oauth"): string {
  switch (method) {
    case "header":
      return t("orgHome.mcp.signIn.header", "Secret header");
    case "oauth":
      return t("orgHome.mcp.signIn.oauth", "OAuth");
    default:
      return t("orgHome.mcp.signIn.none", "No sign-in");
  }
}

export function problemText(probe: Pick<McpServerProbeView, "problem" | "http_status">): string | null {
  const problem: McpProbeProblem | null | undefined = probe.problem;
  switch (problem) {
    case "refused":
      return t("orgHome.mcp.problem.refused", "This install doesn't allow this address.");
    case "unreachable":
      return t("orgHome.mcp.problem.unreachable", "Nothing answered at this address; check it and try again.");
    case "timeout":
      return t("orgHome.mcp.problem.timeout", "The server didn't answer in time; try again.");
    case "status":
      return t("orgHome.mcp.problem.status", "The server answered with HTTP status {status}.", { status: probe.http_status ?? 0 });
    case "not_mcp":
      return t("orgHome.mcp.problem.notMcp", "The server's answer isn't MCP; check the address.");
    case "header_refused":
      return t("orgHome.mcp.problem.headerRefused", "The server refused the header; check its name and value.");
    case "sign_in":
      return t("orgHome.mcp.problem.signIn", "The server asks for an OAuth sign-in Kaeso can't do; try a secret header.");
    default:
      return null;
  }
}

export const fatalProblem = (problem: McpProbeProblem | null | undefined): boolean =>
  problem === "refused" || problem === "unreachable" || problem === "timeout" || problem === "status" || problem === "not_mcp";

export function serverInfoText(info: unknown): string | null {
  if (!info || typeof info !== "object") return null;
  const o = info as Record<string, unknown>;
  const name = withUnseen(typeof o.title === "string" ? o.title : typeof o.name === "string" ? o.name : "");
  if (!name) return null;
  return typeof o.version === "string" ? t("orgHome.mcp.serverVersion", "{name} {version}", { name, version: withUnseen(o.version) }) : name;
}

type Annotation = "readOnlyHint" | "destructiveHint" | "idempotentHint" | "openWorldHint";

/** What a server says for one of its hints; a hint of the wrong type says nothing. */
export function valueOf(annotations: unknown, key: Annotation): boolean | undefined {
  const value = !!annotations && typeof annotations === "object" ? (annotations as Record<string, unknown>)[key] : undefined;
  return typeof value === "boolean" ? value : undefined;
}

export const hint = (annotations: unknown, key: Annotation): boolean => valueOf(annotations, key) === true;
