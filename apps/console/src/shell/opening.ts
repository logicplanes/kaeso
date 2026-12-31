import { desktopShell } from "./desktop";

// Tabs of one browser tell each other that they are there, over a channel of this install's own origin.
const CHANNEL = "kaeso-tabs";
const ANSWER_MS = 250;

type Message = { type: "here"; to: number } | { type: "who"; since: number };

/** Asks whether no other tab of the console is open, and answers the ones that ask later for as long as this page lives. */
export function openedAlone(): Promise<boolean> {
  if (desktopShell() || typeof BroadcastChannel === "undefined") return Promise.resolve(true);
  const channel = new BroadcastChannel(CHANNEL);
  // Two tabs never have the same, also where a browser rounds its clock.
  const since = performance.timeOrigin + performance.now() + Math.random();
  let deciding = true;
  let alone = true;
  channel.onmessage = ({ data }: MessageEvent<Message>) => {
    if (data.type === "here") alone &&= data.to !== since;
    else if (!deciding || since < data.since) channel.postMessage({ type: "here", to: data.since } satisfies Message);
  };
  channel.postMessage({ type: "who", since } satisfies Message);
  return new Promise((decided) => {
    setTimeout(() => {
      deciding = false;
      decided(alone);
    }, ANSWER_MS);
  });
}

let alone: Promise<boolean> | undefined;

/**
 * Whether somebody opened Kaeso with this page: no other tab of it was there, or an app started. A link opened in a second
 * tab in the middle of work is no opening. When a browser brings several tabs back at once, the first of them is it.
 */
export const pageIsOpening = (): Promise<boolean> => (alone ??= openedAlone());
