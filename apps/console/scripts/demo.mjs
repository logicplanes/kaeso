import { execFileSync } from "node:child_process";
import { copyFileSync, mkdtempSync, rmSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "@playwright/test";
import { DEMO, DRAFT_SYSTEM } from "../stack/conversations.mjs";
import { CONNECTED, forgetClaude, severalMakers, untilNow } from "./demo-day.mjs";
import { MAX_SECONDS, pictures, shownAt, way } from "./demo-frames.mjs";
import { inWindow, openTerminal, showPointer, slowTimers, writeTerminal } from "./demo-page.mjs";
import { STACKS } from "./stack.mjs";

const ORIGIN = STACKS.dev.publicUrl;
const ASSETS = join(dirname(fileURLToPath(import.meta.url)), "../../../.github/assets");
// The narrowest window with the sidebar open, so the words are as large as they get in the README. All of Overview
// fits its height, and the picker ends between two rows.
const VIEWPORT = { width: 1120, height: 824 };
// The recording has the size of the GIFs, so no word is drawn smaller afterwards.
const SCALE = 1.5;
// 33 pictures a second: a GIF counts in hundredths of a second.
const PICTURE_MS = 30;
const MAX_MEGABYTES = 2.5;
// One palette from all of the recording, so the logos keep their colours; without dithering, flat surfaces stay flat.
const GIF = "split[frames][copy];[copy]palettegen=max_colors=256:stats_mode=full[palette];[frames][palette]paletteuse=dither=none:diff_mode=rectangle";
// Frames of this size come only some times a second, so all of it is recorded this much slower than it is shown.
const SLOWNESS = 10;
// How long it stands still, in what the README shows: as long as it takes to see what is new.
const FIRST_MS = 1000;
const PAGE_MS = 500;
const PICKER_MS = 900;
const PRESS_MS = 90;
const COMMAND_MS = 400;
const END_MS = 1400;

const OWNER = { email: "owner@example.com", password: "correct horse battery staple" };
const PROVIDER_SECRET = "sk-ant-mock-00000000000000anthropic";
const KEY_NAME = "checkout-api";
const MODEL = "claude-sonnet-5-6";
// `ask.py` stands for a few lines that hand its question to the model with OpenAI's SDK, which takes the address from
// OPENAI_BASE_URL, and print the answer as it comes. `ask` below sends the same request.
const COMMANDS = [
  ["$ ", "prompt"],
  ["export OPENAI_BASE_URL="],
  ["https://kaeso.example.com/v1\n", "address"],
  ["$ ", "prompt"],
  [`python ask.py ${MODEL} "${DEMO.user}"\n`],
];
// The commands, the answer and the next prompt.
const TERMINAL = { lines: 2 + DEMO.reply.split("\n").length + 1, room: 8 };
// Chosen in the log's display options: without status and duration, tokens and cost have room beside the sidebar.
const COLUMNS = ["time", "model", "provider", "tokens", "cost"];
// Their owners allow these marks in the console, but not in a picture of it in the README.
const NOT_IN_THE_PICTURE = /OVHcloud|HeyGen|Retell|Pika|Moark/i;

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const clock = () => Date.now() / 1000;

async function prepare(request) {
  const call = async (method, path, data) => {
    const res = await request.fetch(`${ORIGIN}/platform/v1/${path}`, { method, headers: { origin: ORIGIN }, ...(data ? { data } : {}) });
    if (!res.ok()) throw new Error(`demo: ${method} ${path} answered ${res.status()} ${await res.text()}`);
    return res.status() === 204 ? null : res.json();
  };
  await call("POST", "auth/password", OWNER);
  const home = (await call("GET", "me/memberships")).data[0];
  const project = home?.projects.find((p) => p.name === "Checkout assistant")?.id;
  if (!project) throw new Error("demo: no seeded organization; run `pnpm stack:up` and `pnpm seed` first");
  const org = home.org_id;
  const credentials = (await call("GET", `orgs/${org}/credentials`)).data;
  for (const { id } of credentials.filter((c) => c.provider === "anthropic")) await call("DELETE", `orgs/${org}/credentials/${id}`);
  const missing = CONNECTED.filter(({ provider }) => !credentials.some((c) => c.provider === provider));
  for (const { provider, secret } of missing) await call("POST", `orgs/${org}/credentials`, { provider, name: "Production", secret });
  if (missing.length) await severalMakers();
  else await forgetClaude();
  await untilNow();
  for (const key of (await call("GET", `orgs/${org}/projects/${project}/keys`)).data.filter((k) => k.name === KEY_NAME))
    await call("POST", `orgs/${org}/projects/${project}/keys/${key.id}/archive`);
  const { secret } = await call("POST", `orgs/${org}/projects/${project}/keys`, { name: KEY_NAME, expires_in_days: 30 });
  return { org, project, secret };
}

/** Hands on the answer line by line. */
async function ask(secret, onLine) {
  const res = await fetch(`${ORIGIN}/v1/chat/completions`, {
    method: "POST",
    headers: { authorization: `Bearer ${secret}`, "content-type": "application/json" },
    body: JSON.stringify({
      model: MODEL,
      stream: true,
      messages: [
        { role: "system", content: DRAFT_SYSTEM },
        { role: "user", content: DEMO.user },
      ],
      // The mock provider answers at once unless told otherwise: here in 0.3 seconds, then 100 tokens a second.
      user: `[mock:delay=${300 * SLOWNESS}][mock:tps=${100 / SLOWNESS}][mock:cached=0]`,
    }),
  });
  if (!res.ok) throw new Error(`demo: the request answered ${res.status} ${await res.text()}`);
  let events = "";
  let answer = "";
  for await (const chunk of res.body.pipeThrough(new TextDecoderStream())) {
    const lines = (events + chunk).split("\n");
    events = lines.pop();
    for (const line of lines.filter((l) => l.startsWith("data: {"))) answer += JSON.parse(line.slice(6)).choices[0]?.delta?.content ?? "";
    for (let end; (end = answer.indexOf("\n") + 1); answer = answer.slice(end)) await onLine(answer.slice(0, end));
  }
  await onLine(`${answer}\n`);
}

/** Records what `story` does with the page. All times in it are the film's. */
async function record(page, dir, start, story) {
  const cdp = await page.context().newCDPSession(page);
  await cdp.send("Animation.enable");
  const frames = [];
  const paces = [];
  let at = start;
  const now = () => shownAt(clock(), paces) * 1000;
  const pace = async (slowness) => {
    paces.push({ at: clock(), slowness });
    const shown = slowness === Infinity ? 1 : slowness;
    await cdp.send("Animation.setPlaybackRate", { playbackRate: 1 / shown });
    await page.evaluate((times) => (globalThis.demoSlowness = times), shown);
  };
  const until = async (ms) => {
    while (now() < ms) await sleep(5);
  };
  const pause = (ms) => until(now() + ms);

  await page.mouse.move(at.x, at.y);
  await pace(Infinity);
  await page.screencast.start({
    size: { width: VIEWPORT.width * SCALE, height: VIEWPORT.height * SCALE },
    quality: 100,
    onFrame: ({ data, timestamp }) => {
      const file = `${String(frames.length).padStart(5, "0")}.jpg`;
      writeFileSync(join(dir, file), data);
      frames.push({ file, time: timestamp / 1000 });
    },
  });
  // A page at rest sends no frame.
  await page.mouse.move(at.x + 1, at.y);
  while (!frames.length) await sleep(20);
  await sleep(200);
  await pace(SLOWNESS);
  /** Leaves out what happens. */
  const leaveOut = async (work) => {
    await pace(Infinity);
    await work();
    await pace(SLOWNESS);
  };
  await story({
    pause,
    /** Rests, goes there and presses. Each step of the way falls into a picture of its own. With `unseen`, what the press does is left out until that is done. */
    click: async (locator, rest, unseen) => {
      const left = now() + rest;
      await locator.waitFor();
      await until(left);
      const box = await locator.boundingBox();
      const to = { x: box.x + box.width / 2, y: box.y + box.height / 2 };
      const first = Math.ceil(now() / PICTURE_MS);
      for (const [i, point] of way(at, to, PICTURE_MS).entries()) {
        await until((first + i) * PICTURE_MS);
        await page.mouse.move(point.x, point.y);
      }
      at = to;
      await pause(PRESS_MS);
      const press = async (ms) => {
        await page.mouse.down();
        await sleep(ms);
        await page.mouse.up();
      };
      if (!unseen) return press(2 * PICTURE_MS * SLOWNESS);
      // The rail changes the sidebar as soon as it is pressed.
      return leaveOut(async () => {
        await press(50);
        await unseen();
      });
    },
    leaveOut,
  });
  const seconds = now() / 1000;
  await page.screencast.stop();
  return { frames: frames.map(({ file, time }) => ({ file, time: shownAt(time, paces) })), seconds };
}

async function film(browser, theme, dir) {
  const context = await browser.newContext({ viewport: null, colorScheme: theme, baseURL: ORIGIN, locale: "en-US" });
  await context.addInitScript(showPointer);
  await context.addInitScript(slowTimers);
  await context.addInitScript((columns) => localStorage.setItem("kaeso:logs-columns", JSON.stringify(columns)), COLUMNS);
  const { org, project, secret } = await prepare(context.request);
  const page = await context.newPage();
  const nav = page.getByRole("navigation", { name: "Console" });
  const link = (name) => nav.getByRole("link", { name, exact: true });
  const live = page.getByRole("button", { name: "Live", exact: true });
  const addProvider = page.getByRole("button", { name: "Add provider key" });
  const dialog = page.getByRole("dialog", { name: "Add provider key" });
  const settled = () => sleep(2000);

  // Each page once before, so that all of them are there at once later, and the rail opens the project's log.
  await page.goto(`/orgs/${org}/projects/${project}/logs`);
  await settled();
  const { x, y, width, height } = await live.boundingBox();
  await page.goto(`/orgs/${org}/providers`);
  await settled();
  await addProvider.click();
  await settled();
  const unwanted = (await dialog.getByRole("radio").evaluateAll(inWindow)).filter((name) => NOT_IN_THE_PICTURE.test(name));
  if (unwanted.length) throw new Error(`demo: the picker shows ${unwanted.join(", ")}, whose marks may not be in this picture`);
  await page.keyboard.press("Escape");
  for (const name of ["Project", "Home", "Overview"]) {
    await settled();
    await link(name).click();
  }
  await settled();

  // The pointer begins where it ends, so nothing jumps when it starts over.
  return record(page, dir, { x: x + width / 2, y: y + height / 2 }, async ({ click, pause, leaveOut }) => {
    await click(link("Providers"), FIRST_MS);
    await click(addProvider, PAGE_MS);
    await click(dialog.getByRole("radio", { name: /Anthropic/ }), PICKER_MS);

    const name = dialog.getByLabel("Name", { exact: true });
    const fill = async () => {
      await name.waitFor();
      await pause(100);
      for (const part of PROVIDER_SECRET.match(/.{1,7}/g)) {
        await page.keyboard.insertText(part);
        await pause(2 * PICTURE_MS);
      }
      await name.focus();
      await page.keyboard.insertText("Production");
    };
    // The note about the key stands over the rows for some seconds.
    const added = async () => {
      const note = page.getByText("is the Anthropic default");
      await note.waitFor();
      await note.waitFor({ state: "hidden" });
      await page.getByRole("row", { name: /Anthropic/ }).waitFor();
      await sleep(700);
    };
    // The pointer sets off while the last of it appears.
    await Promise.all([fill(), click(dialog.getByRole("button", { name: "Add key", exact: true }), PAGE_MS, added)]);

    // One sidebar fades into the other there, and for a moment both can be read.
    await click(link("Project"), PAGE_MS, settled);
    await click(live, PAGE_MS);

    await pause(PRESS_MS);
    await page.evaluate(openTerminal, TERMINAL);
    await page.evaluate(writeTerminal, COMMANDS);
    await pause(COMMAND_MS);
    await ask(secret, (line) => page.evaluate(writeTerminal, [[line]]));
    await page.evaluate(writeTerminal, [["$", "prompt"]]);
    await pause(PRESS_MS);
    // The log asks for the finished request every few seconds, and then has its cost.
    const row = page.getByRole("row", { name: new RegExp(MODEL) }).first();
    await leaveOut(() => row.getByText(/\$/).waitFor({ timeout: 25_000 }));
    await pause(END_MS);
  }).finally(() => context.close());
}

const ffmpeg = (...args) => execFileSync("ffmpeg", ["-v", "error", "-y", ...args], { stdio: "inherit" });

function encode({ frames, seconds }, dir, gif) {
  pictures(frames, seconds, PICTURE_MS).forEach((file, i) => copyFileSync(join(dir, file), join(dir, `film-${String(i).padStart(4, "0")}.jpg`)));
  ffmpeg("-framerate", `1000/${PICTURE_MS}`, "-i", join(dir, "film-%04d.jpg"), "-filter_complex", GIF, "-loop", "0", gif);
  return statSync(gif).size / 1024 / 1024;
}

try {
  execFileSync("ffmpeg", ["-version"], { stdio: "ignore" });
} catch {
  throw new Error("demo: ffmpeg makes the GIFs; install it first, for example with `brew install ffmpeg`");
}

// A screencast has the window's own pixels, whatever scale a page is given: so the browser itself runs at the scale.
const browser = await chromium.launch({
  args: [`--force-device-scale-factor=${SCALE}`, `--window-size=${VIEWPORT.width},${VIEWPORT.height}`, "--hide-scrollbars"],
});
try {
  for (const theme of ["light", "dark"]) {
    const dir = mkdtempSync(join(tmpdir(), `kaeso-demo-${theme}-`));
    try {
      const recording = await film(browser, theme, dir);
      const length = `${recording.seconds.toFixed(1)} s`;
      if (recording.seconds >= MAX_SECONDS)
        throw new Error(
          `demo: the ${theme} recording runs ${length} instead of about ten: it stood still somewhere. Record again when the computer is less busy`,
        );
      const gif = join(ASSETS, `demo-${theme}.gif`);
      const megabytes = encode(recording, dir, gif);
      if (megabytes > MAX_MEGABYTES) throw new Error(`demo: ${gif} has ${megabytes.toFixed(1)} MB; keep it under ${MAX_MEGABYTES} MB`);
      console.log(`demo: ${gif} (${megabytes.toFixed(1)} MB, ${length}, ${recording.frames.length} frames)`);
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  }
} finally {
  await browser.close();
}
