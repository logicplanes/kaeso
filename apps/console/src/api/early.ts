interface EarlyAnswer {
  since: number;
  answer: Promise<Response>;
}

declare global {
  interface Window {
    /** What src/boot.js asked for by the page's address before the console's code was in. */
    kaesoEarly?: Map<string, EarlyAnswer> | undefined;
  }
}

// Shorter than the console takes any answer for new, so one from before a laptop slept isn't shown.
const TAKEN_WITHIN = 30_000;

// The gateway's answers may not be stored (`no-store`), and one of those runs on, and keeps its connection, until somebody reads
// it or refuses it.
const refuse = (answer: Promise<Response>) => void answer.then((response) => response.body?.cancel()).catch(() => undefined);

async function taken(request: Request): Promise<Response | undefined> {
  const all = window.kaesoEarly;
  // After a change, what was asked for before it may say what is no longer so.
  if (request.method !== "GET") dropEarly();
  if (!all?.size || request.method !== "GET") return undefined;
  const { pathname, search } = new URL(request.url);
  const early = all.get(pathname + search);
  if (!early) return undefined;
  all.delete(pathname + search);
  const response = await early.answer.catch(() => undefined);
  // A refusal is asked for again, so what the page says about it is about now. But whoever isn't signed in shouldn't wait for
  // that twice before the sign-in, and a route that isn't there isn't there a moment later either.
  const says =
    response?.ok || (response?.status === 401 && pathname.endsWith("/auth/session")) || (response?.status === 404 && /\/aliases\/[^/]+$/.test(pathname));
  // Nobody gets what was asked for as somebody else.
  if (says && window.kaesoEarly === all && Date.now() - early.since < TAKEN_WITHIN) return response;
  refuse(early.answer);
  return undefined;
}

/** Asks the gateway, or takes the answer that is on its way already: each one once. */
export const askOrTakeEarly = async (request: Request): Promise<Response> => (await taken(request)) ?? fetch(request);

/** Nobody is signed in any more, or somebody else is: what was asked for before is nobody's. */
export function dropEarly(): void {
  for (const { answer } of window.kaesoEarly?.values() ?? []) refuse(answer);
  window.kaesoEarly = undefined;
}
