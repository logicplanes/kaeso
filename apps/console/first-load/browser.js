// Runs in the page before the console does. It lets the file of one loading frame arrive at a chosen moment, counted in the
// steps React's scheduler takes. A frame that arrived between two of React's attempts to show it once left the console
// empty, in about 1 of 17 first loads over an ordinary line, and in none on a quick one.
export function inPage({ frame, step }) {
  // The router shows a frame after a second. Twenty times as fast, it shows one at every load here.
  const now = Date.now.bind(Date);
  const start = now();
  Date.now = () => start + (now() - start) * 20;
  const later = window.setTimeout.bind(window);
  window.setTimeout = (run, delay = 0, ...rest) => later(run, delay / 20, ...rest);

  let steps = 0;
  let arrived = !frame;
  // Until the frame is there, answers come one at a time, each once the page has gone as far as it can without it. So the
  // frame stands before the first one, and a step is the same moment in every load, on a slow machine too.
  const calm = async () => {
    for (let quiet = 0, before = steps, since = now(); !arrived && (quiet < 8 || now() - since < 60); before = steps) {
      await new Promise((resolve) => later(resolve, 10));
      quiet = steps === before ? quiet + 1 : 0;
    }
  };
  let turn = Promise.resolve();
  const ask = window.fetch;
  window.fetch = (...request) => {
    if (arrived) return ask(...request);
    const answer = turn.then(calm).then(() => ask(...request));
    turn = answer.catch(() => {});
    return answer;
  };

  let asked = null;
  let arrive = null;
  // The served file waits for this before it runs.
  window.frameArrives = () => new Promise((resolve) => (arrive = resolve));
  const append = Node.prototype.appendChild;
  // The build adds a link for a file the moment the console asks for it.
  Node.prototype.appendChild = function (node) {
    if (asked === null && node.href?.endsWith?.(frame)) asked = steps;
    return append.call(this, node);
  };
  if (frame) document.addEventListener("DOMContentLoaded", () => void import(frame).catch(() => {}));

  const Channel = window.MessageChannel;
  window.MessageChannel = function () {
    const channel = new Channel();
    const port1 = { onmessage: null };
    channel.port1.onmessage = (event) => {
      steps++;
      if (arrived || asked === null || steps < asked + step) return port1.onmessage?.(event);
      arrived = true;
      // React's step waits until the file is in the page, so it arrives with this step and with no other.
      const arrives = () => {
        if (!arrive) return later(arrives, 1);
        arrive();
        port1.onmessage?.(event);
      };
      arrives();
    };
    return { port1, port2: { postMessage: () => channel.port2.postMessage(null) } };
  };
  // Without another step to wait for, the frame arrives late, as on a slow line.
  const late = () => {
    if (!arrive) return later(late, 10);
    arrived = true;
    arrive();
  };
  if (frame) later(late, 1500);
}

/** What src/boot.js asked for early and nobody has taken, by address; undefined once it was thrown away. */
export const earlyLeft = () => (window.kaesoEarly ? [...window.kaesoEarly.keys()] : undefined);

/** Notes the theme the page has at the first moment it can be drawn. */
export function noteFirstTheme() {
  new MutationObserver((_, watch) => {
    if (!document.body) return;
    watch.disconnect();
    window.firstTheme = document.documentElement.dataset.theme;
  }).observe(document, { childList: true, subtree: true });
}

/** That theme, and the red, green and blue the page stands on. */
export const firstTheme = () => ({
  theme: window.firstTheme,
  ground: (getComputedStyle(document.documentElement).backgroundColor.match(/[\d.]+/g) ?? []).slice(0, 3).map(Number),
});

/** Notes the moment a text of the page's content is there. */
export function noteContent(text) {
  performance.setResourceTimingBufferSize(2000);
  new MutationObserver((_, watch) => {
    if (!document.querySelector("main")?.textContent.includes(text)) return;
    watch.disconnect();
    window.contentAt = performance.now();
  }).observe(document, { childList: true, subtree: true, characterData: true });
}

/** The console's scripts and styles that were asked for before that moment, by address; all of them while it hasn't come. */
export const askedBeforeContent = () =>
  performance
    .getEntriesByType("resource")
    .filter(({ name, startTime }) => /\.(js|css)$/.test(name) && startTime < (window.contentAt ?? Infinity))
    .map(({ name }) => new URL(name).pathname);

/** Hands every error in the log and every failure nobody caught to the test, at once. */
export function tellErrors() {
  const log = console.error;
  console.error = (...said) => {
    window.logged?.(said.map((each) => each?.message ?? String(each)).join(" "));
    log(...said);
  };
  for (const kind of ["error", "unhandledrejection"])
    window.addEventListener(kind, (e) => window.logged?.(String((e.reason ?? e.error)?.message ?? e.message)));
}

/** Goes to another page of the console as a pressed link does, without a load. */
export function goTo(path) {
  window.went = { path, at: performance.now() };
  history.pushState({}, "", path);
}

/** Notes from now on, in every frame, which page's name stands in the page's place; an empty one when none does. */
export function noteNames() {
  window.names = [];
  const look = () => {
    const names = [...document.querySelectorAll("main h1")].filter((each) => each.checkVisibility()).map((each) => each.textContent);
    const name = names.join(" and ");
    const last = window.names.at(-1);
    if (last?.name !== name) window.names.push({ name, after: window.went?.path, ms: Math.round(performance.now() - (window.went?.at ?? 0)) });
    requestAnimationFrame(look);
  };
  look();
}

/**
 * Each name once for as long as it stood, with the page gone to last and the milliseconds since then. It is read a frame later, as
 * `noteNames` looks once a frame, and on a busy computer a name can be there well before the next one.
 * @returns {Promise<{ name: string, after?: string, ms: number }[]>}
 */
export const seenNames = () => new Promise((resolve) => requestAnimationFrame(() => resolve(window.names)));
