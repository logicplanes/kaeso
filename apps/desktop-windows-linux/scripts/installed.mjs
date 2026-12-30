// The installed app for Windows, as somebody meets it: the installer runs, the app sets Kaeso up, says so in a notification
// and opens it. `examples/stand-in` plays the kaeso command, because the runner has no Docker for Linux containers. The app's
// page is reached through WebView2's debugging port; pictures of the whole screen and a log go into the last argument.
import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { appendFileSync, copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, renameSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";

const [installer, standIn, version, out] = process.argv.slice(2);
assert.ok(out, "Usage: installed.mjs <installer> <stand-in> <version> <folder for the pictures and the log>");
const DEBUGGING = 9333;
// The runner's account is an administrator, for whose programs WebView2 reads its arguments only from here.
const POLICY = String.raw`HKLM\Software\Policies\Microsoft\Edge\WebView2\AdditionalBrowserArguments`;
const root = new URL("../../../", import.meta.url);
const fixture = (path) => readFileSync(new URL(`crates/kaeso-cli/tests/fixtures/${path}`, root), "utf8");
const { identifier } = JSON.parse(readFileSync(new URL("../src-tauri/tauri.conf.json", import.meta.url), "utf8"));
const installed = join(process.env.LOCALAPPDATA, "Kaeso");
const app = join(installed, "kaeso-desktop.exe");
const command = join(installed, "command", "kaeso.exe");
const folder = mkdtempSync(join(tmpdir(), "kaeso-"));
mkdirSync(out, { recursive: true });

const say = (line) => {
  console.log(line);
  appendFileSync(join(out, "log.txt"), `${new Date().toISOString()} ${line}\n`);
};
const powershell = (script, timeout) =>
  execFileSync("powershell.exe", ["-NoProfile", "-NonInteractive", "-Command", `$ErrorActionPreference = "Stop"; ${script}`], {
    encoding: "utf8",
    timeout,
  }).trim();

async function until(what, holds, seconds = 30) {
  const end = Date.now() + seconds * 1000;
  let why = "";
  while (Date.now() < end) {
    try {
      const found = await holds();
      if (found) {
        say(`ok: ${what}`);
        return found;
      }
    } catch (error) {
      why = ` (${error.message})`;
    }
    await sleep(250);
  }
  throw new Error(`not within ${seconds} seconds: ${what}${why}`);
}

// A picture helps whoever reads the run; its absence proves nothing about the app.
function picture(name) {
  const file = join(out, `${name}.png`).replaceAll("'", "''");
  try {
    powershell(`Add-Type -AssemblyName System.Windows.Forms, System.Drawing
      $area = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
      $image = New-Object System.Drawing.Bitmap $area.Width, $area.Height
      [System.Drawing.Graphics]::FromImage($image).CopyFromScreen($area.Location, [System.Drawing.Point]::Empty, $area.Size)
      $image.Save('${file}')`);
  } catch (error) {
    say(`no picture ${name}: ${error.message}`);
  }
}

const colorInTheMiddle = () =>
  powershell(`Add-Type -AssemblyName System.Windows.Forms, System.Drawing
    $area = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $image = New-Object System.Drawing.Bitmap 1, 1
    $middle = New-Object System.Drawing.Point ([int]($area.Width / 2)), ([int]($area.Height / 2))
    [System.Drawing.Graphics]::FromImage($image).CopyFromScreen($middle, [System.Drawing.Point]::Empty, $image.Size)
    $image.GetPixel(0, 0).Name`).toUpperCase();

// Fails with what Docker says when it isn't running.
const docker = () => execFileSync("docker", ["info"], { encoding: "utf8", stdio: "pipe", timeout: 15_000 });

// The runner's Docker is a service, and now and then it isn't running when the job comes here.
async function startDocker() {
  try {
    docker();
    return say("ok: Docker runs");
  } catch (error) {
    say(`Docker isn't running, so its service starts: ${error.message.trim()}`);
  }
  try {
    powershell("Start-Service docker", 60_000);
    await until("Docker runs", docker, 120);
  } catch (error) {
    throw new Error(`Docker isn't running on this runner and didn't start, which says nothing about the app: ${error.message}`, { cause: error });
  }
}

const commands = () => Number(powershell(`@(Get-CimInstance Win32_Process -Filter "Name='kaeso.exe'" | Where-Object ExecutablePath -eq '${command}').Count`));
const notifications = () =>
  powershell(`[void][Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime]
    [Windows.UI.Notifications.ToastNotificationManager]::History.GetHistory('${identifier}') | ForEach-Object { $_.Content.GetXml() }`);

async function page(address = "tauri.localhost/") {
  const targets = await (await fetch(`http://127.0.0.1:${DEBUGGING}/json`)).json();
  const target = targets.find((one) => one.type === "page" && one.url.includes(address));
  if (!target) return undefined;
  const socket = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((open, failed) => {
    socket.addEventListener("open", open);
    socket.addEventListener("error", () => failed(new Error("the debugging port refused")));
  });
  let last = 0;
  const run = (expression) => {
    const id = ++last;
    return new Promise((resolve) => {
      const hear = ({ data }) => {
        const message = JSON.parse(data);
        if (message.id !== id) return;
        socket.removeEventListener("message", hear);
        resolve(message.result?.result?.value);
      };
      socket.addEventListener("message", hear);
      socket.send(JSON.stringify({ id, method: "Runtime.evaluate", params: { expression, returnByValue: true } }));
    });
  };
  return {
    run,
    shows: (text) => run(`document.body.innerText.includes(${JSON.stringify(text)})`),
    press: (text) =>
      run(`(() => {
        const found = [...document.querySelectorAll("main *")].filter((one) => one.textContent.trim() === ${JSON.stringify(text)}).at(-1);
        found?.click();
        return found !== undefined;
      })()`),
  };
}

const open = async () => {
  const running = spawn(app, {
    env: {
      ...process.env,
      KAESO_CONFIG_DIR: folder,
    },
    stdio: "ignore",
  });
  const ui = await until("the app shows its page", () => page(), 60);
  await until("it offers to run Kaeso on this PC", () => ui.press("Run Kaeso on this PC"));
  return { running, ui };
};

const heard = [];
const server = createServer((request, response) => {
  heard.push(request.url);
  const methods = request.url.startsWith("/platform/v1/auth/methods");
  response.writeHead(200, { "content-type": methods ? "application/json" : "text/html" });
  response.end(
    methods
      ? JSON.stringify({ password: true, magic_link: false, set_up: false, app_handoff: true })
      : `<!doctype html><title>Kaeso</title><body style="background:#00aa77"><h1>Create your account</h1><script>fetch("/heard?" + location.hash.slice(1))</script>`,
  );
});
await new Promise((listening) => server.listen(0, listening));
const { port } = server.address();

const here = (text) => text.replaceAll("8080", String(port)).replaceAll('"version":"1.4.0"', `"version":"${version}"`);
const events = here(fixture("events/first-install.jsonl"));
const upTo = (step) => events.slice(0, events.indexOf("\n", events.indexOf(step)) + 1);
const [install] = JSON.parse(here(fixture("looking/list-running.json"))).installs;
writeFileSync(join(folder, "whole.jsonl"), events);
writeFileSync(join(folder, "part.jsonl"), upTo('"done":146800640'));
const plays = (installs) => {
  const next = join(folder, "next.json");
  writeFileSync(
    next,
    JSON.stringify({
      check: [{ print: here(fixture("looking/check-running.json")) }],
      list: [{ print: JSON.stringify({ installs }) }],
      logs: [{ print: '{"service":"gateway","line":"listening"}\n', ends: "hangs" }],
      up: [
        { play: join(folder, "part.jsonl"), ends: "hangs" },
        { play: join(folder, "whole.jsonl"), pause: 1000 },
      ],
    }),
  );
  renameSync(next, join(folder, "stand-in.json"));
};

try {
  execFileSync("reg", ["add", POLICY, "/v", "kaeso-desktop.exe", "/d", `--remote-debugging-port=${DEBUGGING} --remote-allow-origins=*`, "/f"]);
  execFileSync(installer, ["/S"]);
  const own = () => execFileSync(command, ["--version"], { encoding: "utf8" }).trim() === `kaeso ${version}`;
  await until("the installer brings the app and its command", () => existsSync(app) && own(), 60);

  // The runner's own Docker runs only Windows containers.
  await startDocker();
  const wrong = await open();
  await until("the set-up begins with the app's own command", () => wrong.ui.press("Set up"));
  await until("it says what is wrong with this Docker", () => wrong.ui.shows("Docker runs Windows containers"), 60);
  picture("0-windows-containers");
  execFileSync("taskkill", ["/F", "/PID", String(wrong.running.pid)]);
  await until("nothing of it stays", () => commands() === 0);

  // It stands aside while the app looks for one.
  const dockers = execFileSync("where.exe", ["docker"], { encoding: "utf8" }).trim().split(/\r?\n/);
  for (const docker of dockers) renameSync(docker, `${docker}.aside`);
  const alone = await open();
  await until("the app's own command finds no Docker", () => alone.ui.shows("Kaeso needs Docker"));
  picture("0-needs-docker");
  execFileSync("taskkill", ["/F", "/PID", String(alone.running.pid)]);
  await until("nothing of it stays", () => commands() === 0);
  for (const docker of dockers) renameSync(`${docker}.aside`, docker);

  copyFileSync(standIn, command);
  plays([]);

  const first = await open();
  picture("1-set-up");
  await until("the set-up begins", () => first.ui.press("Set up"));
  await until("the command runs", () => commands() === 1);
  await until("the page shows the download", () => first.ui.shows("MB of 419 MB"));
  picture("2-downloading");
  execFileSync("taskkill", ["/F", "/PID", String(first.running.pid)]);
  await until("the command ends with an app that was killed", () => commands() === 0);

  const second = await open();
  await until("the set-up begins again", () => second.ui.press("Set up"));
  await until("the page shows the download", () => second.ui.shows("MB of 419 MB"));
  picture("3-downloading");
  powershell("(New-Object -ComObject Shell.Application).MinimizeAll()");
  picture("4-taskbar");
  const { id, name } = install.instance;
  const instance = { id, name, url: install.url, added_at: "2026-01-01T00:00:00Z", last_opened_at: null };
  writeFileSync(join(folder, "instances.json"), JSON.stringify({ version: 1, current: id, instances: [instance] }));
  plays([install]);
  const shown = await until("Windows shows the notification", notifications, 60);
  say(shown);
  picture("5-notification");
  powershell("(New-Object -ComObject Shell.Application).UndoMinimizeALL()");
  await until("the set-up link opens in the instance's own page", () => heard.includes("/heard?token=first-start"), 60);
  await until("the window shows that page", () => colorInTheMiddle() === "FF00AA77");
  picture("6-open");
  await second.ui.run(`window.__TAURI_INTERNALS__.invoke("local_show_log", { name: "local" })`);
  const log = await until("the logs open in a window of their own", () => page("log=local"));
  await until("the window shows the line", () => log.shows("listening"));
  picture("7-logs");
  execFileSync("taskkill", ["/F", "/PID", String(second.running.pid)]);

  const busy = spawn(command, ["hold", "busy"], { env: { ...process.env, KAESO_CONFIG_DIR: folder }, stdio: "ignore" });
  await until("a command is still running", () => commands() === 1);
  execFileSync(installer, ["/S"]);
  await until("the installer replaces a command that still runs", own);
  busy.kill();
  execFileSync(join(installed, "uninstall.exe"), ["/S"]);
  await until("the uninstaller takes the app and its command away", () => !existsSync(app) && !existsSync(join(installed, "command")), 60);
} catch (error) {
  picture("failed");
  say(error.stack);
  say(
    powershell(`Get-CimInstance Win32_Process -Filter "Name like 'kaeso%' or Name='msedgewebview2.exe'" |
      ForEach-Object { "$($_.ProcessId) of $($_.ParentProcessId): $($_.CommandLine)" }`),
  );
  process.exitCode = 1;
} finally {
  execFileSync("reg", ["delete", POLICY, "/v", "kaeso-desktop.exe", "/f"]);
  server.close();
  server.closeAllConnections();
}
process.exit();
