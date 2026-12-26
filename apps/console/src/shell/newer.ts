const WAITS = 3_000;

/**
 * Whether Kaeso was updated since this page was opened, so that its files are gone: the console's page names another entry
 * than the one that runs here. `false` too when nobody answers.
 */
export async function wasUpdated(): Promise<boolean> {
  const entry = document.querySelector("script[type=module][src]")?.getAttribute("src");
  if (!entry) return false;
  try {
    const answer = await fetch("/", { cache: "no-store", signal: AbortSignal.timeout(WAITS) });
    return answer.ok && !(await answer.text()).includes(entry);
  } catch {
    return false;
  }
}
