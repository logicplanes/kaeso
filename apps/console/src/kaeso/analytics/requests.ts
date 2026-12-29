import type { SplitBy } from "~/api/queries/usage-split";
import { keyLogFilter } from "~/features/project/sources/names";

/** Where the requests behind a group stand in a project's request log, or nothing where the log can't be narrowed to it. */
export function requestsOf(only: { [K in SplitBy]?: string }): Record<string, string> | undefined {
  const out: Record<string, string> = {};
  for (const [by, value] of Object.entries(only) as [SplitBy, string][]) {
    if (by === "project") continue;
    if (!value || by === "billed_to") return undefined;
    if (by === "key") Object.assign(out, keyLogFilter(value));
    // The log names a service account `sa:<id>` where usage says `service_account:<id>`.
    else if (by === "member") out.member = value.replace(/^service_account:/, "sa:");
    else if (by === "route") {
      const [ingress = "", egress = "", provider = ""] = value.split(":");
      if (!ingress) return undefined;
      Object.assign(out, { ingress, egress, provider });
    }
    // The gateway's own requests are the API's and the Playground's, which the log filters apart.
    else if (by === "source") {
      if (value === "gateway") return undefined;
      out.source_id = value;
    } else if (by === "error_kind") out.error = value;
    // A branch is named with its repository before it.
    else if (by === "branch") {
      const at = value.lastIndexOf(":");
      Object.assign(out, at > 0 ? { repository: value.slice(0, at), branch: value.slice(at + 1) } : { branch: value });
    } else out[by] = value;
  }
  return out;
}
