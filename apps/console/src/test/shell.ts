import { onTestFinished } from "vitest";

/** The console in a Kaeso app. Returns what the console tells the app; one without `opensLinks` is an earlier app. */
export function inTheApp({ opensLinks }: { opensLinks?: boolean } = { opensLinks: true }): Record<string, unknown>[] {
  const posted: Record<string, unknown>[] = [];
  Object.defineProperty(window, "kaesoShell", {
    configurable: true,
    value: { platform: "macos", post: (message: Record<string, unknown>) => posted.push(message), ...(opensLinks ? { opensLinks } : {}) },
  });
  onTestFinished(() => void Reflect.deleteProperty(window, "kaesoShell"));
  return posted;
}
