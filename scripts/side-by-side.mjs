// Whether the gateways of earlier releases serve beside a release's own, on the databases it has migrated, as they do
// while an update hands over from one to the other.
//
//   node scripts/side-by-side.mjs --image <gateway image> --console <console image> --releases <newest first, comma-separated> --out <file>
//
// For each earlier release it starts that release's own Compose package, uses it, starts the new gateway beside the
// running one, which migrates the databases, and then checks both ways that what is changed through one gateway holds at
// the other. It stops at the first release that fails. An update switches the console first, so before that it opens the new
// console's pages with the earlier gateway alone behind them; what fails there is written down and decides nothing, as requests
// matter more than a page. The file gets `{ "runs_beside": <the oldest that passed, or null>, "releases": [{ "release", "problems",
// "console" }] }`. Needs Docker with Compose, a Chromium for Playwright, and the ports of nothing.
import { execFileSync, spawnSync } from "node:child_process";
import { randomBytes } from "node:crypto";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { brokenPages, pagesOf, startBrowser } from "./side-by-side/pages.mjs";

const PROJECT = "kaeso-side-by-side";
const NEW = `${PROJECT}-new`;
const CONSOLE = `${PROJECT}-console`;
const ORIGIN = "https://kaeso.example.com";
const PASSWORD = "correct horse battery staple 7";
const FILTERED = "swordfish";
// A change reaches the other gateway by a message, well before the entry it cached would run out.
const SOON = 5_000;
const STREAM_SECONDS = 45;

const sleep = (ms) => new Promise((done) => setTimeout(done, ms));

/** The oldest release of those tried, newest first, that passed together with every newer one. */
export function oldestBeside(tried) {
  const failed = tried.findIndex(({ problems }) => problems.length > 0);
  return tried.slice(0, failed === -1 ? undefined : failed).at(-1)?.release ?? null;
}

/** What went wrong, as lines for a log: `check` runs one thing and goes on after a failure. */
export function findings() {
  const problems = [];
  return {
    problems,
    check: async (what, run) => {
      try {
        await run();
      } catch (error) {
        problems.push(`${what}: ${error.message}`);
      }
    },
  };
}

/** Repeats `look` until it returns `wanted`, and says what it returned last when it never does. */
export async function until(look, wanted, { within = SOON, every = 100 } = {}) {
  const end = Date.now() + within;
  let last;
  do {
    last = await look();
    if (last === wanted) return;
    await sleep(every);
  } while (Date.now() < end);
  throw new Error(`${JSON.stringify(last)} instead of ${JSON.stringify(wanted)} after ${within / 1000} s`);
}

const docker = (...args) => execFileSync("docker", args, { encoding: "utf8", maxBuffer: 1 << 28, stdio: ["ignore", "pipe", "pipe"] });

function logsOf(container) {
  const { stdout, stderr } = spawnSync("docker", ["logs", container], { encoding: "utf8", maxBuffer: 1 << 28 });
  return `${stdout}\n${stderr}`;
}

const lastOf = (container) => logsOf(container).trim().split("\n").slice(-20).join("\n");

function addressOf(container, port = 8080) {
  const networks = JSON.parse(docker("inspect", container, "--format", "{{json .NetworkSettings.Networks}}"));
  return `http://${networks[`${PROJECT}_provider`].IPAddress}:${port}`;
}

/** A gateway, and somebody who is signed in to it: the session holds at the other gateway too. */
class Gateway {
  constructor(name, container) {
    this.name = name;
    this.container = container;
    this.address = addressOf(container);
  }

  async call(method, path, { body, headers = {}, session } = {}) {
    const response = await fetch(this.address + path, {
      method,
      headers: { origin: ORIGIN, "content-type": "application/json", ...(session?.cookie && { cookie: session.cookie }), ...headers },
      body: body && JSON.stringify(body),
      signal: AbortSignal.timeout(60_000),
    });
    const cookies = response.headers.getSetCookie().map((cookie) => cookie.split(";")[0]);
    if (session && cookies.length) session.cookie = cookies.join("; ");
    const text = await response.text();
    let json = null;
    try {
      json = JSON.parse(text);
    } catch {
      json = null;
    }
    return { status: response.status, id: response.headers.get("kaeso-request-id"), text, json };
  }

  /** A Platform API call that has to work. */
  async ask(session, method, path, body) {
    const { status, text, json } = await this.call(method, `/platform/v1${path}`, { session, body });
    if (status >= 300) throw new Error(`${method} ${path} at the ${this.name} gateway answered ${status}: ${text.slice(0, 300)}`);
    return json;
  }

  message(key, model, content = "hello", more = {}) {
    return this.call("POST", "/v1/messages", {
      headers: { authorization: `Bearer ${key}`, "anthropic-version": "2023-06-01" },
      body: { model, max_tokens: 64, messages: [{ role: "user", content }], ...more },
    });
  }

  async status(...args) {
    return (await this.message(...args)).status;
  }
}

/** Everything a pair of gateways has in common: the owner, a project with two models, and a key. */
async function furnish(gateway) {
  const owner = {};
  const link = docker("exec", gateway.container, "kaeso-instance", "setup-link");
  const token = /token=([\w-]+)/.exec(link)[1];
  const account = { email: "owner@example.com", name: "Owner", password: PASSWORD, org_name: "Example" };
  await gateway.ask(owner, "POST", "/auth/setup", { token, ...account });
  const [{ org_id: org }] = (await gateway.ask(owner, "GET", "/me/memberships")).data;
  await gateway.ask(owner, "POST", `/orgs/${org}/credentials`, { provider: "anthropic", name: "Mock", secret: `sk-ant-api03-${"0".repeat(40)}` });
  const project = (await gateway.ask(owner, "POST", `/orgs/${org}/projects`, { name: "Agents" })).id;
  const at = `/orgs/${org}/projects/${project}`;
  const known = (await gateway.ask(owner, "GET", `${at}/models/search?q=claude&provider=anthropic&limit=50`)).data;
  const names = known.filter((m) => m.provider === "anthropic" && !m.deprecated).map((m) => m.model_id);
  if (names.length < 2) throw new Error("the catalogue has no two models of Anthropic to use");
  const models = [];
  for (const name of names.slice(0, 2)) {
    const { id } = await gateway.ask(owner, "POST", `${at}/models`, { provider: "anthropic", model_id: name });
    models.push({ id, name });
  }
  const key = (await gateway.ask(owner, "POST", `${at}/keys`, { name: "all along", access: "inference" })).secret;
  return { owner, org, project, at, models, key };
}

/** Changes everything through one gateway and looks for it at both. */
async function changesHold({ through, other, install, check }) {
  const { owner, org, project, at, models, key } = install;
  const [first, second] = models;
  const both = [other, through];
  const tag = through.name;
  const ask = (method, path, body) => through.ask(owner, method, path, body);
  const everywhere = async (look, wanted) => {
    for (const gateway of both) {
      await until(() => look(gateway), wanted).catch((error) => {
        throw new Error(`at the ${gateway.name} gateway, ${error.message}`);
      });
    }
  };
  const named = (what) => `${what} through the ${tag} gateway`;

  await check(named("a key made and archived"), async () => {
    const made = await ask("POST", `${at}/keys`, { name: `of the ${tag}`, access: "inference" });
    await everywhere((g) => g.status(made.secret, first.name), 200);
    await ask("POST", `${at}/keys/${made.id}/archive`);
    await everywhere((g) => g.status(made.secret, first.name), 401);
  });

  await check(named("a member invited and removed"), async () => {
    const email = `${tag}@example.com`;
    await ask("POST", `/orgs/${org}/invites`, { email, role: "member", project_roles: [{ project_id: project, role: "developer" }] });
    let token;
    await until(
      async () => {
        const mails = (await (await fetch(`${install.provider}/mail`)).text()).split(/^To: /im);
        token = /token=([\w-]+)/.exec(mails.find((mail) => mail.includes(email)))?.[1];
        return Boolean(token);
      },
      true,
      { within: 60_000, every: 500 },
    );
    const member = {};
    await through.ask(member, "POST", "/auth/invites/accept", { token, name: "Member", password: PASSWORD });
    const { id } = await through.ask(member, "GET", "/me");
    const made = await through.ask(member, "POST", `${at}/keys`, { name: "a member's", access: "inference" });
    const sees = async (g) => (await g.call("GET", `/platform/v1${at}`, { session: { ...member } })).status;
    await everywhere((g) => g.status(made.secret, first.name), 200);
    await everywhere(sees, 200);
    await ask("DELETE", `/orgs/${org}/members/${id}`);
    await everywhere((g) => g.status(made.secret, first.name), 401);
    await everywhere(async (g) => (await sees(g)) >= 400, true);
  });

  await check(named("what is logged"), async () => {
    const logged = async (g) => {
      const { status, id } = await g.message(key, first.name);
      if (status !== 200) return `the request got ${status}`;
      let content;
      await until(
        async () => {
          const row = await through.call("GET", `/platform/v1${at}/logs/${id}`, { session: { ...owner } });
          content = row.json?.has_content;
          return row.status;
        },
        200,
        { within: 30_000, every: 500 },
      );
      return content;
    };
    await ask("PATCH", `${at}/logs/settings`, { content_logging: false });
    await everywhere(logged, false);
    await ask("PATCH", `${at}/logs/settings`, { content_logging: true });
    await everywhere(logged, true);
  });

  await check(named("a guardrail"), async () => {
    const rules = { custom: [{ name: "word", pattern: FILTERED, action: "block" }] };
    const { guardrail } = await ask("POST", `/orgs/${org}/guardrails`, { name: `of the ${tag}`, kind: "rules", phases: ["request"], rules });
    const use = (guardrails) => ask("PUT", `/orgs/${org}/guardrails/projects`, { project, guardrails });
    const passes = async (g) => (await g.status(key, first.name, `the ${FILTERED}`)) === 200;
    await everywhere(passes, true);
    await use([guardrail.id]);
    await everywhere(passes, false);
    await everywhere((g) => g.status(key, first.name), 200);
    await use([]);
    await everywhere(passes, true);
  });

  await check(named("an alias"), async () => {
    const name = `alias-of-the-${tag}`;
    const route = (model) => ({ type: "model", model: model.id });
    const answers = async (g) => (await g.message(key, name)).json?.content?.[0]?.text ?? null;
    const { id } = await ask("POST", `${at}/aliases`, { name, route: route(first) });
    await everywhere(answers, first.name);
    await ask("PATCH", `${at}/aliases/${id}`, { route: route(second) });
    await everywhere(answers, second.name);
    await ask("DELETE", `${at}/aliases/${id}`);
    await everywhere(answers, null);
  });

  await check(named("a budget"), async () => {
    const made = await ask("POST", `${at}/keys`, { name: `three by the ${tag}`, access: "inference" });
    await ask("POST", `${at}/limits`, { level: "key", key: made.id, kind: "request_budget", period: "month", amount: "3" });
    const got = [];
    for (const gateway of [through, other, through, other, through]) got.push(await gateway.status(made.secret, first.name));
    if (got.join() !== "200,200,200,429,429") throw new Error(`three requests are allowed over both gateways, but they answered ${got.join(", ")}`);
  });
}

/** Whether the project's usage has every request of both gateways, each once. */
async function usageCounts(gateways, { owner, at, key, models }) {
  const [gateway] = gateways;
  const counted = async () => (await gateway.ask(owner, "GET", `${at}/usage`)).data.reduce((sum, row) => sum + row.requests, 0);
  let before;
  // What came before is written by and by.
  await until(
    async () => {
      const last = before;
      before = await counted();
      return before === last;
    },
    true,
    { within: 60_000, every: 5_000 },
  );
  for (const one of gateways) for (let i = 0; i < 5; i += 1) await one.message(key, models[0].name);
  await until(counted, before + 5 * gateways.length, { within: 60_000, every: 1_000 });
  await sleep(5_000);
  await until(counted, before + 5 * gateways.length, { within: 1 });
}

/** Sends one request after the other until it is told to end; every one has to be answered. */
function keepAsking(gateway, { key, models }) {
  const got = { answered: 0, failed: [] };
  let on = true;
  const running = (async () => {
    while (on) {
      const answer = await gateway.message(key, models[0].name).catch((error) => ({ status: 0, text: String(error.cause ?? error) }));
      if (answer.status === 200) got.answered += 1;
      else got.failed.push(`${answer.status} ${answer.text.slice(0, 200)}`);
      await sleep(50);
    }
  })();
  return async () => {
    on = false;
    await running;
    if (got.failed.length) throw new Error(`${got.failed.length} of ${got.answered + got.failed.length} requests failed, first with ${got.failed[0]}`);
  };
}

/** The new console's pages that the old gateway's answers break. */
async function pagesHold(gateway, install, image) {
  docker("run", "--detach", "--name", CONSOLE, "--network", `${PROJECT}_provider`, image);
  const files = addressOf(CONSOLE, 3000);
  const answers = async (address) => (await fetch(address).catch(() => null))?.status ?? 0;
  await until(() => answers(`${files}/healthz`), 200, { within: 60_000 });
  // Overview draws a day only where there is one, and usage is written by and by.
  const { owner, at, key, models } = install;
  for (let i = 0; i < 5; i += 1) await gateway.message(key, models[0].name);
  const counted = async () => (await gateway.ask(owner, "GET", `${at}/usage`)).data.some((row) => row.requests > 0);
  await until(counted, true, { within: 60_000, every: 1_000 });
  const chromium = await startBrowser();
  try {
    return await brokenPages(chromium, { origin: ORIGIN, files, gateway: gateway.address, cookie: owner.cookie, pages: pagesOf(install) });
  } finally {
    await chromium.close();
  }
}

const override = (provider, folder) => `services:
  gateway:
    environment:
      KAESO_SMTP_HOST: provider
      KAESO_SMTP_PORT: 2525
      KAESO_SMTP_TLS: none
      KAESO_KPMR_SYNC: "false"
      KAESO_UPDATES_CHECK: "false"
      KAESO_USAGE_REPORT: "false"
      KAESO_PROVIDERS_ANTHROPIC_BASE_URL: http://provider:8080
    networks: [edge, data, updates, provider]
  provider:
    image: ${provider}
    command: [node, /provider.mjs]
    volumes: ["${folder}/provider.mjs:/provider.mjs:ro"]
    networks: [provider]
networks:
  provider: {}
`;

function composeOf(release, folder) {
  const here = fileURLToPath(new URL(".", import.meta.url));
  const [, provider] = /^FROM (node:\S+)/m.exec(readFileSync(join(here, "../deploy/console.Dockerfile"), "utf8"));
  writeFileSync(join(folder, "provider.mjs"), readFileSync(join(here, "side-by-side/provider.mjs")));
  writeFileSync(join(folder, "compose.override.yaml"), override(provider, folder));
  const secret = () => randomBytes(32).toString("hex");
  const settings = {
    COMPOSE_PROJECT_NAME: PROJECT,
    KAESO_DIR: folder,
    KAESO_DOMAIN: ":80",
    KAESO_PUBLIC_URL: ORIGIN,
    KAESO_SMTP_FROM: "Kaeso <kaeso@example.com>",
    KAESO_UPDATER_TOKEN: secret(),
    ...Object.fromEntries(["POSTGRES_PASSWORD", "POSTGRES_SUPERUSER_PASSWORD", "CLICKHOUSE_PASSWORD", "VALKEY_PASSWORD"].map((name) => [name, secret()])),
  };
  writeFileSync(
    join(folder, ".env"),
    Object.entries(settings)
      .map(([name, value]) => `${name}=${value}\n`)
      .join(""),
  );
  const files = ["-f", join(folder, "compose.yaml"), "-f", join(folder, "compose.override.yaml")];
  return (...args) => docker("compose", "--progress", "quiet", "--project-directory", folder, ...files, ...args);
}

async function download(release, folder) {
  const url = `https://github.com/logicplanes/kaeso/releases/download/v${release}/compose.yaml`;
  const response = await fetch(url, { signal: AbortSignal.timeout(60_000) });
  if (!response.ok) throw new Error(`${url} answered ${response.status}`);
  const text = await response.text();
  writeFileSync(join(folder, "compose.yaml"), text);
  return /ghcr\.io\/logicplanes\/kaeso-gateway:\S+/.exec(text)[0];
}

async function beside(release, image, consoleImage) {
  const folder = mkdtempSync(join(tmpdir(), "side-by-side-"));
  mkdirSync(folder, { recursive: true });
  const gatewayImage = await download(release, folder);
  const compose = composeOf(release, folder);
  const { problems, check } = findings();
  const pages = [];
  const clear = () => {
    spawnSync("docker", ["rm", "--force", NEW, CONSOLE]);
    compose("down", "--volumes", "--remove-orphans", "--timeout", "5");
  };
  try {
    // Readable for the gateway's own user, which isn't this one.
    writeFileSync(join(folder, "master-keys"), docker("run", "--rm", gatewayImage, "master-key", "generate"), { mode: 0o444 });
    clear();
    try {
      compose("up", "--detach", "--wait", "--wait-timeout", "300", "gateway", "provider");
    } catch (error) {
      throw new Error(`the old gateway doesn't start: ${error.stderr}\n${lastOf(`${PROJECT}-gateway-1`)}`, { cause: error });
    }
    const old = new Gateway("old", `${PROJECT}-gateway-1`);
    const install = { ...(await furnish(old)), provider: addressOf(`${PROJECT}-provider-1`) };
    pages.push(...(await pagesHold(old, install, consoleImage).catch((error) => [`its pages weren't opened: ${error.message}`])));
    const stopAsking = keepAsking(old, install);
    const stream = old.message(install.key, install.models[0].name, `${STREAM_SECONDS} parts`, { stream: true });
    // Taken care of below; until then a failure isn't an unhandled one.
    stream.catch(() => {});

    writeFileSync(join(folder, "new.yaml"), `services:\n  gateway:\n    image: ${image}\n`);
    compose("-f", join(folder, "new.yaml"), "run", "--detach", "--no-deps", "--name", NEW, "gateway");
    const health = () => docker("inspect", NEW, "--format", "{{.State.Health.Status}}").trim();
    await until(health, "healthy", { within: 180_000, every: 500 }).catch((error) => {
      throw new Error(`the new gateway doesn't start: ${error.message}\n${lastOf(NEW)}`);
    });
    const next = new Gateway("new", NEW);
    const stopAskingNew = keepAsking(next, install);
    await changesHold({ through: next, other: old, install, check });
    await changesHold({ through: old, other: next, install, check });
    await check("a stream the old gateway had begun before", async () => {
      const { status, text } = await stream;
      if (status !== 200 || !text.includes(`part ${STREAM_SECONDS - 1} `) || !text.includes("message_stop"))
        throw new Error(`it broke off, ${status}: ${text.slice(-300)}`);
    });
    await check("requests at the old gateway all along", stopAsking);
    await check("requests at the new gateway", stopAskingNew);
    await check("usage", () => usageCounts([old, next], install));
    for (const gateway of [old, next]) {
      const errors = logsOf(gateway.container)
        .split("\n")
        .filter((line) => line.includes('"level":"ERROR"'));
      if (errors.length) problems.push(`the ${gateway.name} gateway logged ${errors.length} errors, first ${errors[0].slice(0, 400)}`);
    }
  } finally {
    clear();
    rmSync(folder, { recursive: true, force: true });
  }
  return { problems, console: pages };
}

function options(argv) {
  const out = {};
  for (let i = 0; i < argv.length; i += 2) out[argv[i].replace(/^--/, "")] = argv[i + 1];
  return out;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const { image, console: consoleImage, releases, out } = options(process.argv.slice(2));
  if (!image || !consoleImage || releases === undefined || !out) {
    console.error(
      "usage: node scripts/side-by-side.mjs --image <gateway image> --console <console image> --releases <newest first, comma-separated> --out <file>",
    );
    process.exit(2);
  }
  const tried = [];
  for (const release of releases.split(",").filter(Boolean)) {
    const { problems, console: pages } = await beside(release, image, consoleImage).catch((error) => ({
      problems: [error.stderr?.toString().trim() || error.message],
      console: [],
    }));
    tried.push({ release, problems, console: pages });
    if (pages.length) console.log(`The new console doesn't work with ${release}'s gateway:\n${pages.map((p) => `- ${p}`).join("\n")}`);
    console.log(problems.length ? `${release} can't serve beside it:\n${problems.map((p) => `- ${p}`).join("\n")}` : `${release} serves beside it.`);
    if (problems.length) break;
  }
  writeFileSync(out, `${JSON.stringify({ runs_beside: oldestBeside(tried), releases: tried }, null, 2)}\n`);
  // Requests that were cut off keep nothing alive.
  process.exit(0);
}
