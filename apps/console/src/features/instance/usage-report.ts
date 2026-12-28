import type { UsageReportView } from "~/api/generated/types";

export const USAGE_REPORT_DOCS = "/self-hosting/usage-report";

export function reportHost(view: Pick<UsageReportView, "destination">): string {
  if (!view.destination) return "update.kaeso.app";
  try {
    return new URL(view.destination).host;
  } catch {
    return "update.kaeso.app";
  }
}

export function reportJson(view: Pick<UsageReportView, "next">): string {
  return JSON.stringify(view.next, null, 2);
}
