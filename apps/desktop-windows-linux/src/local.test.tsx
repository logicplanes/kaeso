import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { App } from "./app";
import { check, fakeShell, failed, failure, home, installed, localOf, snapshotOf, stepsUpTo, work as team, working } from "./test/shell";
import type { Local, Shell, Snapshot, Work } from "./types";

const HERE = installed("local", { instance: "c" });

function show(local: Partial<Local> = {}, snapshot: Partial<Snapshot> = {}, overrides: Partial<Shell> = {}) {
  const fake = fakeShell(overrides);
  const state = localOf(local);
  fake.shell.localState.mockResolvedValue(state);
  fake.shell.snapshot.mockResolvedValue(snapshotOf(snapshot));
  render(<App shell={fake.shell} first={snapshotOf(snapshot)} local={state} />);
  return fake;
}

const press = async (name: string | RegExp) => userEvent.click(await screen.findByRole("button", { name }));
const heading = (name: string) => screen.findByRole("heading", { name });
const listed = { instances: [home, team], current: "c" };
const connecting: Partial<Snapshot> = { instances: [home], front: { kind: "connecting", instance: "c" } };
const unreachable: Partial<Snapshot> = { instances: [home], front: { kind: "problem", instance: "c", problem: { kind: "unreachable" } } };

describe("beginning", () => {
  it("offers to run a Kaeso here or to connect to one", async () => {
    show();
    expect(await heading("Welcome to Kaeso")).toBeInTheDocument();
    await userEvent.click(screen.getByText("Connect to a Kaeso"));
    expect(await heading("Connect to a Kaeso")).toBeInTheDocument();
    expect(screen.getByRole("textbox", { name: "Address of your Kaeso install" })).toBeInTheDocument();
    await press("Back");
    expect(await screen.findByText("Run Kaeso on this computer")).toBeInTheDocument();
  });

  it("offers only the address in a copy that can't run a Kaeso", () => {
    show({ available: false });
    expect(screen.getByRole("textbox", { name: "Address of your Kaeso install" })).toBeInTheDocument();
    expect(screen.queryByText("Run Kaeso on this computer")).not.toBeInTheDocument();
  });

  it("says “this PC” on Windows", async () => {
    show({}, { platform: "windows" });
    await userEvent.click(await screen.findByText("Run Kaeso on this PC"));
    expect(await heading("Set up Kaeso on this PC")).toBeInTheDocument();
  });

  it("opens the demo, and says so when it can't be reached", async () => {
    const { shell } = show();
    await press("Open the demo");
    await waitFor(() => expect(shell.addInstance).toHaveBeenCalledWith("https://demo.kaeso.app"));
    shell.checkAddress.mockResolvedValueOnce({ status: "problem", url: "", address: "", problem: { kind: "unreachable" } });
    await press("Open the demo");
    expect((await screen.findAllByText(/Can’t reach the demo right now/)).length).toBeGreaterThan(0);
  });
});

describe("setting up", () => {
  const begin = async (local: Partial<Local> = {}, overrides: Partial<Shell> = {}) => {
    const fake = show(local, {}, overrides);
    await userEvent.click(await screen.findByText("Run Kaeso on this computer"));
    return fake;
  };

  it("needs one press, and leaves the port to the command", async () => {
    const { shell } = await begin();
    expect(shell.localLook).toHaveBeenCalled();
    expect(screen.getByText(/It runs in Docker, and its data stays on this computer/)).toBeInTheDocument();
    await press("Set up");
    expect(shell.localSetUp).toHaveBeenCalledWith("local", null, false);
  });

  it("starts with Enter alone", async () => {
    const { shell } = await begin();
    expect(screen.getByRole("button", { name: "Set up" })).toHaveFocus();
    await userEvent.keyboard("{Enter}");
    expect(shell.localSetUp).toHaveBeenCalled();
  });

  it("takes a name and a port, and says what doesn't fit", async () => {
    const { shell } = await begin({ installs: [HERE, installed("local-2", { instance: "x" })] });
    await press("Options");
    const name = screen.getByRole("textbox", { name: "Name" });
    const port = screen.getByRole("textbox", { name: "Port" });
    expect(name).toHaveValue("local-3");
    expect(screen.getByText("It will answer at http://localhost:8080.")).toBeInTheDocument();

    await userEvent.clear(name);
    await userEvent.type(name, "My Kaeso");
    expect(screen.getByText("Use 1 to 32 lowercase letters, digits and hyphens.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Set up" })).toBeDisabled();
    await userEvent.clear(name);
    await userEvent.type(name, "local");
    expect(screen.getByText("“local” is already on this computer.")).toBeInTheDocument();
    await userEvent.clear(name);
    await userEvent.type(name, "work");

    for (const wrong of ["80", "70000", "80a"]) {
      await userEvent.clear(port);
      await userEvent.type(port, wrong);
      expect(screen.getByText("Use a number from 1024 to 65535."), wrong).toBeInTheDocument();
    }
    await userEvent.clear(port);
    await userEvent.type(port, "9090{Enter}");
    expect(shell.localSetUp).toHaveBeenCalledWith("work", 9090, false);
  });

  const reach = () => screen.queryByRole("switch", { name: "Reach servers on this computer" });

  it("lets it reach servers on this computer only once somebody turned that on, and keeps that for the next try", async () => {
    const { shell, tell } = await begin();
    expect(reach()).not.toBeInTheDocument();
    await press("Options");
    expect(reach()).not.toBeChecked();
    expect(reach()).toHaveAccessibleDescription(/every server on this computer, such as LM Studio or Ollama, also those that listen only on 127\.0\.0\.1/);
    await userEvent.click(screen.getByText("Reach servers on this computer"));
    await press("Set up");
    expect(shell.localSetUp).toHaveBeenLastCalledWith("local", null, true);

    const allowed = (more: Partial<Work>) => localOf({ work: { local: working({ local_servers: true, ...more }) } });
    tell(allowed({}));
    expect(await screen.findByText("You can minimize this window. It goes on meanwhile.")).toBeInTheDocument();
    tell(allowed({ notes: [failure("local_servers_unreachable")] }));
    expect(await screen.findByText(/stay out of reach for now/)).toBeInTheDocument();
    tell(allowed({ phase: "failed", failure: failure("image_unreachable") }));
    await press("Try again");
    expect(shell.localSetUp).toHaveBeenLastCalledWith("local", null, true);

    tell(allowed({}));
    expect(await heading("Setting up Kaeso")).toBeInTheDocument();
    await press("Cancel");
    tell(localOf());
    expect(await heading("Set up Kaeso on this computer")).toBeInTheDocument();
    expect(reach()).toBeChecked();
  });

  it("names only the servers a Docker right on this computer leads to", async () => {
    await begin({ check: { ...check, local_servers: "open" } });
    await press("Options");
    expect(reach()).toHaveAccessibleDescription(/every server on this computer that doesn’t listen only on 127\.0\.0\.1/);
  });

  it.each([
    ["a Docker that doesn't lead to this computer", { check: { ...check, local_servers: null } }, null],
    ["one whose first start decided it", { installs: [installed("local", { state: "degraded" })] }, 8080],
  ])("doesn't ask about the servers here for %s", async (_, state, port) => {
    const { shell } = await begin(state);
    await press("Options");
    expect(reach()).not.toBeInTheDocument();
    await press("Set up");
    expect(shell.localSetUp).toHaveBeenLastCalledWith("local", port, false);
  });

  it("names the Docker it found, and says when that has little memory", async () => {
    await begin({ check: { ...check, engine: "docker_desktop" } });
    expect(screen.getByText(/It runs in Docker Desktop/)).toBeInTheDocument();
  });

  it("says when Docker has little memory", async () => {
    await begin({ check: { ...check, memory: 2_000_000_000 } });
    expect(screen.getByText(/Docker has less than 4 GB of memory/)).toBeInTheDocument();
  });

  it("shows each step, how much is downloaded, and goes on without a page of its own", async () => {
    const { shell, tell } = await begin();
    await press("Set up");
    const amount = { done: 146_800_640, total: 419_430_400, unit: "bytes" } as const;
    tell(localOf({ work: { local: working({ steps: stepsUpTo("images", amount) }) } }));
    expect(await heading("Setting up Kaeso")).toBeInTheDocument();
    expect(shell.localWatch).toHaveBeenLastCalledWith("local");
    const steps = within(screen.getByRole("list", { name: "Steps" })).getAllByRole("listitem");
    expect(steps.map((step) => step.textContent)).toEqual([
      "Start Docker, Done",
      "Find the newest version, Done",
      "Download Kaeso, In progress147 MB of 419 MB",
      "Start the databases, Waiting",
      "Start the gateway, Waiting",
      "Check that Kaeso answers, Waiting",
    ]);
    expect(screen.getByRole("progressbar", { name: "Download Kaeso" })).toHaveAttribute("aria-valuenow", "35");

    tell(localOf({ work: { local: working({ steps: stepsUpTo("images", { ...amount, done: amount.total }) }) } }));
    expect(await screen.findByText("Unpacking…")).toBeInTheDocument();
    tell(localOf({ work: { local: working({ steps: stepsUpTo("images", { done: 0, total: 3, unit: "images" }) }) } }));
    expect(await screen.findByText("Part 1 of 3")).toBeInTheDocument();

    const asked = shell.localState.mock.calls.length;
    tell(localOf());
    await waitFor(() => expect(shell.localState.mock.calls.length).toBeGreaterThan(asked));
    // The app opens the console now, so nothing else flashes up before it.
    expect(await heading("Setting up Kaeso")).toBeInTheDocument();
    expect(await heading("Welcome to Kaeso")).toBeInTheDocument();
    expect(shell.localWatch).toHaveBeenLastCalledWith(null);
  });

  it("goes back to the set-up when somebody cancels, and says that it goes on from there", async () => {
    const { shell, tell } = await begin();
    await press("Set up");
    tell(localOf({ work: { local: working() } }));
    await press("Cancel");
    expect(shell.localCancel).toHaveBeenCalledWith("local");
    tell(localOf({ work: { local: working({ phase: "stopping" }) } }));
    await waitFor(() => expect(screen.getByRole("button", { name: "Cancel" })).toHaveAttribute("aria-disabled", "true"));
    expect(screen.getByText("Stopping…")).toBeInTheDocument();
    tell(localOf());
    expect(await screen.findByText(/Stopped. What was downloaded stays/)).toBeInTheDocument();
    await press("Set up");
    expect(shell.localSetUp).toHaveBeenLastCalledWith("local", null, false);
  });

  it("says that Docker starts, and that its own window may ask something", async () => {
    const { tell } = await begin();
    await press("Set up");
    const starting = (engine: "docker_desktop" | "engine" | "podman") =>
      localOf({ work: { local: working({ notes: [failure("docker_stopped", { details: { engine } })] }) } });
    tell(starting("docker_desktop"));
    expect(await screen.findByText(/Docker Desktop is starting/)).toBeInTheDocument();
    tell(starting("engine"));
    expect(await screen.findByText(/Your system may ask for your password/)).toBeInTheDocument();
    tell(starting("podman"));
    expect(await screen.findByText("Podman is starting. That can take a minute.")).toBeInTheDocument();
  });

  it("begins by itself when Docker is missing, and waits for it", async () => {
    const { shell, tell } = await begin({ check: { ...check, docker: "missing", engine: null } });
    await waitFor(() => expect(shell.localSetUp).toHaveBeenCalledTimes(1));
    tell(localOf({ work: { local: working({ phase: "waits-for-docker" }) } }));
    expect(await heading("Kaeso needs Docker")).toBeInTheDocument();
    expect(screen.getByText("Looking for Docker…")).toBeInTheDocument();
    await userEvent.click(screen.getByText("Docker Engine"));
    expect(shell.localOpenGuide).toHaveBeenCalledWith("docker");
    await userEvent.click(screen.getByText("Docker Desktop"));
    expect(shell.localOpenGuide).toHaveBeenCalledWith("docker-desktop");
  });

  it("offers a way to a server, with a command that holds only a real domain", async () => {
    const { shell } = await begin();
    await press("Set up on a server instead");
    const domain = await screen.findByRole("textbox", { name: "Domain" });
    const command = () => document.querySelector("pre")?.textContent;
    expect(command()).toContain("curl -fsSL https://kaeso.app/install.sh | sh -s -- --domain kaeso.example.com");
    await userEvent.type(domain, "ai.example.com; rm -rf /");
    expect(command()).toContain("--domain kaeso.example.com");
    expect(screen.getByRole("button", { name: "Connect" })).toBeDisabled();
    await userEvent.clear(domain);
    await userEvent.type(domain, "https://AI.Northwind.example/");
    await waitFor(() => expect(command()).toContain("--domain ai.northwind.example"));

    shell.checkAddress.mockResolvedValueOnce({ status: "problem", url: "", address: "", problem: { kind: "unreachable" } });
    await press("Connect");
    expect(await screen.findByText(/Can’t reach this address/)).toBeInTheDocument();
    await press("Connect");
    await waitFor(() => expect(shell.addInstance).toHaveBeenCalledWith("https://ai.northwind.example"));
  });

  it("goes back from the server to this computer", async () => {
    const { shell } = await begin();
    await press("Set up on a server instead");
    await press(/Installation guide/);
    expect(shell.localOpenGuide).toHaveBeenCalledWith("server");
    await press("Set up on this computer");
    expect(await heading("Set up Kaeso on this computer")).toBeInTheDocument();
    await press("Cancel");
    expect(await heading("Welcome to Kaeso")).toBeInTheDocument();
  });

  it("says that Kaeso is ready while its console opens", () => {
    show({ installs: [HERE] }, { ...connecting, ready: true });
    expect(screen.getByRole("heading", { name: "Kaeso is ready" })).toBeInTheDocument();
  });

  it("opens the set-up from the Instance menu", async () => {
    const { go } = show({ installs: [HERE] }, listed);
    act(() => go({ place: "set-up" }));
    expect(await heading("Set up Kaeso on this computer")).toBeInTheDocument();
  });
});

describe("what can fail", () => {
  const failing = (
    why: Parameters<typeof failed>[1],
    local: Partial<Local> = {},
    action: Parameters<typeof failed>[0] = "start",
    snapshot: Partial<Snapshot> = {},
  ) => show({ installs: [HERE], work: { local: failed(action, why) }, ...local }, { ...unreachable, ...snapshot });

  it.each([
    [failure("docker_not_allowed"), "Docker doesn’t let Kaeso in", /Add it to the group “docker”/],
    [failure("docker_old"), "Docker is too old for Kaeso", /Update Docker, then try again/],
    [failure("compose_missing"), "Docker Compose is missing", /Compose plugin/],
    [failure("windows_containers"), "Docker runs Windows containers", /Kaeso needs Linux containers/],
    [failure("compose_old"), "Docker Compose is too old for Kaeso", /Update Docker/],
    [
      failure("disk_full", { details: { needed: 5e9, free: 1.8e9 } }),
      "Docker’s disk is full",
      /Kaeso needs 5 GB, and 1.8 GB are free.\s+Make room for 3.2 GB more/,
    ],
    [failure("disk_full", { details: { needed: 5e9 } }), "Docker’s disk is full", /Kaeso needs 5 GB. Delete images/],
    [failure("disk_full"), "Docker’s disk is full", /^Delete images you no longer use/],
    [failure("port_taken", { details: { port: 8080 } }), "Port 8080 is taken", /uses the port “Home” answers on/],
    [failure("release_unreachable"), "Can’t download Kaeso", /internet connection/],
    [failure("image_unreachable"), "Can’t download Kaeso", /What is already here stays/],
    [failure("did_not_start", { details: { service: "gateway" } }), "Kaeso didn’t start", /The gateway didn’t get ready/],
    [failure("did_not_start", { details: { service: "console" } }), "Kaeso didn’t start", /The console didn’t get ready/],
    [failure("did_not_start", { details: { service: "caddy" } }), "Kaeso didn’t start", /The web server didn’t get ready/],
    [failure("did_not_start", { details: { service: "valkey" } }), "Kaeso didn’t start", /One of the databases didn’t get ready/],
    [failure("did_not_start"), "Kaeso didn’t start", /One of its parts didn’t get ready/],
    [failure("no_answer"), "Kaeso doesn’t answer yet", /nothing answers at its address/],
    [failure("update_running"), "An update is running", /installing a new version right now/],
    [failure(null, { message: null }), "That stopped halfway", /What is done stays/],
    [failure("release_unknown", { hint: "Look here." }), "That didn’t work", /Kaeso reports/],
  ])("has its own words and a next step: %#", async (why, title, hint) => {
    const { shell } = failing(why);
    expect(await heading(title)).toBeInTheDocument();
    expect(screen.getByText(hint)).toBeInTheDocument();
    await press("Try again");
    expect(shell.localStart).toHaveBeenCalledWith("local");
    await press("Cancel");
    expect(shell.localDismiss).toHaveBeenCalledWith("local");
    await waitFor(() => expect(shell.retryInstance).toHaveBeenCalledWith("c", false));
  });

  it("takes the next free port, or lets the person choose one", async () => {
    const taken = failed("set-up", failure("port_taken", { details: { port: 8080 } }));
    const { shell, tell } = show({ check: { ...check, port: 8081 } });
    await userEvent.click(await screen.findByText("Run Kaeso on this computer"));
    await press("Set up");
    const state = localOf({ check: { ...check, port: 8081 }, work: { local: taken } });
    tell(state);
    await press("Use port 8081");
    expect(shell.localSetUp).toHaveBeenLastCalledWith("local", 8081, false);
    await press("Choose another port…");
    expect(shell.localDismiss).toHaveBeenCalledWith("local");
    expect(await screen.findByRole("textbox", { name: "Port" })).toHaveValue("8081");
    expect(screen.getByRole("textbox", { name: "Name" })).toHaveValue("local");
  });

  it("names the port again when a set-up that stopped halfway goes on", async () => {
    const half = installed("local", { state: "degraded", port: 9090 });
    const taken = failed("set-up", failure("port_taken", { details: { port: 9090 } }));
    const { shell, tell } = show({ installs: [half], check: { ...check, port: 8081 } });
    await userEvent.click(await screen.findByText("Run Kaeso on this computer"));
    await press("Set up");
    expect(shell.localSetUp).toHaveBeenLastCalledWith("local", 9090, false);
    tell(localOf({ installs: [half], check: { ...check, port: 8081 }, work: { local: taken } }));
    await press("Use port 8081");
    expect(shell.localSetUp).toHaveBeenLastCalledWith("local", 8081, false);
    const offline = { ...failed("set-up", failure("image_unreachable")), port: 8081 };
    tell(localOf({ installs: [half], work: { local: offline } }));
    await press("Try again");
    expect(shell.localSetUp).toHaveBeenLastCalledWith("local", 8081, false);
  });

  it("names the Docker that has the data, and how to switch back to it", async () => {
    const place = (engine: "engine" | "docker_desktop", context: string) => ({ engine, context });
    const details = { answers: place("engine", "default"), holds: place("docker_desktop", "desktop-linux") };
    const { tell } = failing(failure("other_docker", { details }), { installs: [HERE] }, "start");
    expect(await heading("“Home” is in another Docker")).toBeInTheDocument();
    expect(screen.getByText(/Its data is in Docker Desktop, and Docker Engine answers now/)).toBeInTheDocument();
    expect(screen.getByRole("main")).toHaveTextContent("docker context use desktop-linux");
    const again = (more: Partial<typeof details>) =>
      tell(localOf({ installs: [HERE], work: { local: failed("start", failure("other_docker", { details: { ...details, ...more } })) } }));
    again({ holds: place("engine", "rootless; rm") });
    expect(await screen.findByText(/Docker Engine \(rootless; rm\), and Docker Engine \(default\) answers/)).toBeInTheDocument();
    expect(screen.getByRole("main")).not.toHaveTextContent("docker context use");
  });

  it("has no second try for a processor Kaeso isn't made for", async () => {
    failing(failure("architecture"));
    expect(await heading("Kaeso can’t run on this computer")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Try again" })).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Cancel" })).toBeInTheDocument();
  });

  it("copies the details of a failure nobody expected, and shows the logs", async () => {
    const { shell } = failing(failure(null, { hint: "Look at the file." }));
    expect(await screen.findByText(/The command's own words.\s+Look at the file./)).toBeInTheDocument();
    await press("Copy details");
    expect(shell.localCopyDetails).toHaveBeenCalledWith("local");
    expect(await screen.findByRole("button", { name: "Copied" })).toBeInTheDocument();
    await press("Show logs");
    expect(shell.localShowLog).toHaveBeenCalledWith("local");
  });

  it("names the steps by hand first, and updates only once they were read", async () => {
    const why = failure("steps_by_hand", { details: { version: "2.0.0" } });
    const { shell } = failing(why, {}, "update");
    expect(await heading("Steps before Kaeso 2.0.0")).toBeInTheDocument();
    await press(/Read the steps/);
    expect(shell.localOpenNotes).toHaveBeenCalledWith("local");
    await press("Update now");
    expect(shell.localUpdate).toHaveBeenCalledWith("local", true);
    await press("Not now");
    expect(shell.localDismiss).toHaveBeenCalledWith("local");
  });

  it.each([
    ["set-up", "localSetUp", ["local", null, false]],
    ["stop", "localStop", ["local"]],
    ["restart", "localRestart", ["local"]],
    ["update", "localUpdate", ["local", false]],
    ["local-servers", "localSetServers", ["local", false]],
  ] as const)("tries the same again: %s", async (action, called, args) => {
    const { shell } = failing(failure("image_unreachable"), {}, action);
    await press("Try again");
    expect(shell[called]).toHaveBeenCalledWith(...args);
  });

  it("asks again before it deletes after a failure", async () => {
    const { shell } = show({ installs: [HERE], work: { local: failed("remove", failure(null)) } }, unreachable);
    expect(await heading("“Home” wasn’t deleted")).toBeInTheDocument();
    shell.snapshot.mockResolvedValue(snapshotOf(listed));
    await press("Try again");
    expect(shell.localDismiss).toHaveBeenCalledWith("local");
    expect(shell.showSelector).toHaveBeenCalled();
    expect(shell.localRemove).not.toHaveBeenCalled();
  });

  it("tries a Docker that didn't start again at once", async () => {
    const waits = working({ action: "start", phase: "waits-for-docker-to-run" });
    const { shell, tell } = show({ installs: [HERE], work: { local: waits } }, connecting);
    expect(await heading("Docker didn’t start")).toBeInTheDocument();
    expect(screen.getByText(/confirm when your system asks for your password/)).toBeInTheDocument();
    await press("Try again");
    expect(shell.localTryNow).toHaveBeenCalledWith("local");
    tell(localOf({ installs: [HERE], work: { local: waits }, check: { ...check, engine: "docker_desktop" } }));
    expect(await screen.findByText(/Open Docker Desktop and see whether it asks for something/)).toBeInTheDocument();
  });
});

describe("coming back", () => {
  it("goes where the menu of a console says, whichever of the two the page hears first", async () => {
    const { shell, change, go } = show({ installs: [HERE] }, { ...listed, front: { kind: "page", instance: "c" } });
    shell.snapshot.mockResolvedValue(snapshotOf(listed));
    act(() => go({ place: "set-up" }));
    act(change);
    expect(await heading("Set up Kaeso on this computer")).toBeInTheDocument();
    await waitFor(() => expect(shell.snapshot).toHaveBeenCalledTimes(2));
    expect(await heading("Set up Kaeso on this computer")).toBeInTheDocument();
  });

  it("leaves the other instances in reach of a restart, and an update alone once it is past its download", async () => {
    const steps = (at: "images" | "databases") => stepsUpTo(at, null, ["docker", "release", "images", "settings", "databases"]);
    const { shell, tell } = show({ installs: [HERE], work: { local: working({ action: "restart" }) } }, connecting);
    await press("Switch instance");
    expect(shell.showSelector).toHaveBeenCalled();
    tell(localOf({ installs: [HERE], work: { local: working({ action: "update", steps: steps("images") }) } }));
    expect(await heading("Updating “Home”")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Cancel" })).toBeInTheDocument();
    tell(localOf({ installs: [HERE], work: { local: working({ action: "update", steps: steps("databases") }) } }));
    await waitFor(() => expect(screen.queryByRole("button", { name: "Cancel" })).not.toBeInTheDocument());
  });

  it("shows a set-up under way among the ways to begin, and goes back to it", async () => {
    show({ work: { local: working({ steps: stepsUpTo("gateway") }) } });
    expect(await screen.findByText("Start the gateway")).toBeInTheDocument();
    await userEvent.click(screen.getByText("Setting up “local”"));
    expect(await heading("Setting up Kaeso")).toBeInTheDocument();
  });

  it("shows that one needs help", async () => {
    show({ work: { local: failed("set-up", failure("image_unreachable")) } });
    expect(await screen.findByText("Needs attention")).toBeInTheDocument();
    await userEvent.click(screen.getByText("Setting up “local”"));
    expect(await heading("Can’t download Kaeso")).toBeInTheDocument();
    await press("Cancel");
  });

  it("opens a set-up under way from the list of instances", async () => {
    show({ installs: [HERE], work: { shop: working({ steps: [] }) } }, listed);
    await userEvent.click(screen.getByText("Setting up “shop”"));
    expect(await heading("Setting up Kaeso")).toBeInTheDocument();
  });

  it("goes to the other instances while it works, and leaves the page when somebody comes back from one", async () => {
    const setting = { installs: [HERE], work: { shop: working() } };
    const { shell, change, go } = show(setting, listed);
    await userEvent.click(screen.getByText("Setting up “shop”"));
    await press("Switch instance");
    expect(await heading("Instances")).toBeInTheDocument();
    await userEvent.click(screen.getByText("Setting up “shop”"));
    act(() => go({ place: "list" }));
    expect(await heading("Instances")).toBeInTheDocument();
    await userEvent.click(screen.getByText("Setting up “shop”"));
    shell.snapshot.mockResolvedValueOnce(snapshotOf({ ...listed, front: { kind: "page", instance: "a" } }));
    act(change);
    await waitFor(() => expect(shell.snapshot).toHaveBeenCalledTimes(2));
    shell.snapshot.mockResolvedValueOnce(snapshotOf(listed));
    act(change);
    expect(await heading("Instances")).toBeInTheDocument();
  });

  it("opens the demo that is there already, and says when nothing could be saved", async () => {
    const { shell } = show();
    shell.checkAddress.mockResolvedValueOnce({ status: "known", id: "d", name: "Demo" });
    await press("Open the demo");
    await waitFor(() => expect(shell.openInstance).toHaveBeenCalledWith("d"));
    shell.addInstance.mockRejectedValueOnce(undefined);
    await press("Open the demo");
    expect((await screen.findAllByText(/The change couldn’t be saved/)).length).toBeGreaterThan(0);
  });

  it("stays on the page when the app refuses to begin", async () => {
    const { shell } = show();
    await userEvent.click(await screen.findByText("Run Kaeso on this computer"));
    shell.localSetUp.mockRejectedValueOnce("busy");
    await press("Set up");
    await press("Set up");
    await waitFor(() => expect(shell.localSetUp).toHaveBeenCalledTimes(2));
  });

  it("connects to a server that is in the list already", async () => {
    const { shell } = show();
    await userEvent.click(await screen.findByText("Run Kaeso on this computer"));
    await press("Set up on a server instead");
    const domain = await screen.findByRole("textbox", { name: "Domain" });
    await userEvent.type(domain, "ai.example.com");
    shell.checkAddress.mockResolvedValueOnce({ status: "invalid", reason: "empty" });
    await press("Connect");
    expect(await screen.findByText(/Enter a web address/)).toBeInTheDocument();
    shell.checkAddress.mockResolvedValueOnce({ status: "known", id: "s", name: "Server" });
    await press("Connect");
    await waitFor(() => expect(shell.openInstance).toHaveBeenCalledWith("s"));
  });
});

describe("Docker that is gone from an install", () => {
  it("names the install that starts by itself, on Windows with Docker Desktop alone", async () => {
    const gone = { installs: [{ ...HERE, state: "unknown" as const }], work: { local: working({ action: "start", phase: "waits-for-docker" }) } };
    const { shell } = show(gone, { ...connecting, platform: "windows" });
    expect(await screen.findByText(/Docker isn’t on this PC anymore.\s+Install it, and “Home” starts by itself/)).toBeInTheDocument();
    expect(screen.queryByText("Docker Engine")).not.toBeInTheDocument();
    await press("Cancel");
    expect(shell.localCancel).toHaveBeenCalledWith("local");
  });

  it("says on Windows that Docker Desktop may want a restart, and what to do when it doesn't start", async () => {
    const starting = working({ action: "start", notes: [failure("docker_stopped", { details: { engine: "docker_desktop" } })] });
    const { tell } = show({ installs: [HERE], work: { local: starting } }, { ...connecting, platform: "windows" });
    expect(await screen.findByText(/such as a restart/)).toBeInTheDocument();
    tell(localOf({ check: { ...check, engine: null }, installs: [HERE], work: { local: working({ action: "start", phase: "waits-for-docker-to-run" }) } }));
    expect(await screen.findByText(/Open Docker Desktop/)).toBeInTheDocument();
    tell(localOf({ installs: [HERE], work: { local: failed("start", failure("compose_missing")) } }));
    expect(await screen.findByText(/Docker Desktop brings it along/)).toBeInTheDocument();
  });

  it("speaks of the plain Docker where nobody can say which one it is", async () => {
    const stopped = { ...HERE, state: "unknown" } as const;
    const off = { ...check, docker: "stopped", engine: null } as const;
    show({ installs: [stopped], check: off }, { ...unreachable, platform: "windows" });
    expect(await screen.findByText(/and so is Docker Desktop/)).toBeInTheDocument();
  });
});

describe("an install on this computer", () => {
  it("shows where it is and what it does, beside the others", () => {
    const lab = { id: "l", name: "Lab", address: "localhost:8082" };
    const shop = { id: "s", name: "Shop", address: "localhost:8083" };
    show(
      {
        installs: [HERE, installed("lab", { instance: "l", update: "1.5.0" }), installed("shop", { instance: "s", state: "degraded" })],
        work: { shop: failed("start", null), new: working() },
      },
      { instances: [home, team, lab, shop], current: "c" },
    );
    expect(screen.getByText("Running")).toBeInTheDocument();
    expect(screen.getByText("Running, update available")).toBeInTheDocument();
    expect(screen.getByText("Needs attention")).toBeInTheDocument();
    expect(screen.getByText("kaeso.example.com")).toBeInTheDocument();
    expect(screen.queryByText("localhost:8080")).not.toBeInTheDocument();
    expect(screen.getByText("Setting up “new”")).toBeInTheDocument();
  });

  it.each([
    ["starting", "Starting…"],
    ["degraded", "Partly running"],
    ["stopped", "Stopped"],
    ["unknown", "Stopped"],
  ] as const)("says in words that it is %s", (state, word) => {
    show({ installs: [{ ...HERE, state }] }, listed);
    expect(screen.getByText(word)).toBeInTheDocument();
  });

  it("isn't running: one press starts it, and Docker with it", async () => {
    const stopped = { ...HERE, state: "stopped" } as const;
    const { shell, tell } = show({ installs: [stopped], check: { ...check, docker: "stopped", engine: "docker_desktop" } }, unreachable);
    expect(await heading("“Home” isn’t running")).toBeInTheDocument();
    expect(screen.getByText(/and so is Docker Desktop/)).toBeInTheDocument();
    await press("Start");
    expect(shell.localStart).toHaveBeenCalledWith("local");
    tell(
      localOf({
        installs: [stopped],
        work: { local: working({ action: "start", steps: stepsUpTo("gateway", null, ["docker", "databases", "gateway", "answer"]) }) },
      }),
    );
    expect(await heading("Starting “Home”")).toBeInTheDocument();
    expect(screen.getByText("Starting the gateway…")).toBeInTheDocument();
    await press("Cancel");
    expect(shell.localCancel).toHaveBeenCalledWith("local");
  });

  it("can switch to another instance while it is stopped", async () => {
    const { shell } = show({ installs: [{ ...HERE, state: "stopped" }] }, unreachable);
    expect(screen.getByText(/Its data is kept/)).toBeInTheDocument();
    await press("Switch instance");
    expect(shell.showSelector).toHaveBeenCalled();
  });

  it("keeps the usual words for one that runs and doesn't answer", async () => {
    show({ installs: [HERE] }, unreachable);
    expect(await heading("Can’t reach Home")).toBeInTheDocument();
  });

  it("shows the download when a start needs one, and the version of an update", async () => {
    const { tell } = show({ installs: [{ ...HERE, update: "1.5.0" }], work: { local: working({ action: "start", steps: stepsUpTo("images") }) } }, connecting);
    expect(await screen.findByRole("list", { name: "Steps" })).toBeInTheDocument();
    tell(localOf({ installs: [{ ...HERE, update: "1.5.0" }], work: { local: working({ action: "update" }) } }));
    expect(await heading("Updating “Home” to 1.5.0")).toBeInTheDocument();
    tell(localOf({ installs: [HERE], work: { local: working({ action: "update" }) } }));
    expect(await heading("Updating “Home”")).toBeInTheDocument();
    tell(localOf({ installs: [HERE], work: { local: working({ action: "stop", steps: [] }) } }));
    expect(await heading("Stopping “Home”")).toBeInTheDocument();
    expect(screen.getByText("Getting ready…")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Cancel" })).not.toBeInTheDocument();
  });

  it("opens work under way from the list", async () => {
    show({ installs: [HERE], work: { local: working({ action: "restart" }) } }, listed);
    await userEvent.click(screen.getByText("Home"));
    expect(await heading("Restarting “Home”")).toBeInTheDocument();
  });

  const menu = async (item: string | RegExp) => {
    await press("Actions for Home");
    await userEvent.click(
      within(await screen.findByRole("menu")).getByRole(/automatically|servers/.test(String(item)) ? "menuitemcheckbox" : "menuitem", { name: item }),
    );
  };

  it.each([
    ["Stop", "localStop", ["local"]],
    ["Restart", "localRestart", ["local"]],
    ["Update to 1.5.0", "localUpdate", ["local", false]],
    ["What’s new in 1.5.0", "localOpenNotes", ["local"]],
    ["Show logs", "localShowLog", ["local"]],
    ["Copy API address", "localCopyApiAddress", ["local"]],
    ["Show in Files", "localReveal", ["local"]],
  ] as const)("can be asked to: %s", async (item, called, args) => {
    const { shell } = show({ installs: [{ ...HERE, update: "1.5.0" }] }, listed);
    await menu(item);
    expect(shell[called]).toHaveBeenCalledWith(...args);
  });

  it("starts from the menu while it is stopped", async () => {
    const { shell } = show({ installs: [{ ...HERE, state: "stopped" }] }, listed);
    await menu("Start");
    expect(shell.localStart).toHaveBeenCalledWith("local");
  });

  it("installs updates by itself only after somebody read what that means", async () => {
    const { shell, tell } = show({ installs: [HERE] }, listed);
    await menu(/automatically/);
    const dialog = await screen.findByRole("alertdialog");
    expect(dialog).toHaveTextContent(/Kaeso restarts for it, and requests running at that moment end/);
    expect(shell.localSetAutomatic).not.toHaveBeenCalled();
    await userEvent.click(within(dialog).getByRole("button", { name: "Install automatically" }));
    expect(shell.localSetAutomatic).toHaveBeenCalledWith("local", true);
    tell(localOf({ installs: [HERE], updates_itself: ["local"] }));
    await waitFor(() => expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument());
    await menu(/automatically/);
    expect(shell.localSetAutomatic).toHaveBeenLastCalledWith("local", false);
  });

  it("leaves that choice to an install with an updater of its own", async () => {
    show({ installs: [{ ...HERE, updater: true }] }, listed);
    await press("Actions for Home");
    expect(within(await screen.findByRole("menu")).queryByRole("menuitemcheckbox", { name: /automatically/ })).not.toBeInTheDocument();
  });

  it("reaches servers on this computer only after somebody read what that means, and no more at once", async () => {
    const { shell, tell } = show({ installs: [HERE] }, listed);
    await menu(/servers/);
    const dialog = await screen.findByRole("alertdialog", { name: "Let “Home” reach servers on this computer?" });
    expect(dialog).toHaveTextContent(/also those that listen only on 127\.0\.0\.1\.\s*Kaeso restarts for this/);
    expect(shell.localSetServers).not.toHaveBeenCalled();
    await userEvent.click(within(dialog).getByRole("button", { name: "Allow" }));
    expect(shell.localSetServers).toHaveBeenCalledWith("local", true);
    const steps = stepsUpTo("gateway", null, ["docker", "databases", "gateway", "answer"]);
    tell(localOf({ installs: [HERE], work: { local: working({ action: "local-servers", local_servers: true, steps }) } }));
    expect(await heading("Changing “Home”")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Cancel" })).not.toBeInTheDocument();
    tell(localOf({ installs: [{ ...HERE, local_servers: "on" }] }));
    expect(await heading("Instances")).toBeInTheDocument();
    await menu(/servers/);
    expect(shell.localSetServers).toHaveBeenLastCalledWith("local", false);
    expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument();
  });

  it("asks no longer once another install has the name", async () => {
    const { shell, tell } = show({ installs: [HERE] }, listed);
    await menu(/servers/);
    expect(await screen.findByRole("alertdialog")).toBeInTheDocument();
    tell(localOf({ installs: [{ ...HERE, address: "http://localhost:9090" }] }));
    await waitFor(() => expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument());
    expect(shell.localSetServers).not.toHaveBeenCalled();
  });

  it.each([
    ["port_taken", /Quit it, then try again/],
    ["did_not_start", /The logs say why/],
    [null, /Kaeso reports/],
  ] as const)("says that a choice may not count yet after a failure: %s", async (reason, words) => {
    const notes = [failure("local_servers_not_in_effect")];
    const work = working({ action: "local-servers", phase: "failed", failure: failure(reason), notes });
    show({ installs: [HERE], work: { local: work } }, unreachable);
    expect(await screen.findByText(words)).toHaveTextContent(/Until Kaeso restarts, what was chosen before about servers on this computer may still count/);
  });

  it("says when a start can't reach the servers here any more", async () => {
    const steps = stepsUpTo("gateway", null, ["docker", "databases", "gateway", "answer"]);
    const work = working({ action: "start", steps, notes: [failure("local_servers_unreachable")] });
    show({ installs: [HERE], work: { local: work } }, connecting);
    expect(await screen.findByText(/stay out of reach for now/)).toBeInTheDocument();
  });

  it("says what its Docker leads to, and nothing of a restart while it is stopped", async () => {
    show({ check: { ...check, local_servers: "open" }, installs: [{ ...HERE, state: "stopped" }] }, listed);
    await menu(/servers/);
    const dialog = await screen.findByRole("alertdialog");
    expect(dialog).toHaveTextContent(/that doesn’t listen only on 127\.0\.0\.1/);
    expect(dialog).not.toHaveTextContent(/restarts/);
  });

  it.each<[string, Partial<Local>, RegExp, boolean]>([
    ["a file somebody changed by hand", { installs: [{ ...HERE, local_servers: "by_hand" }] }, /Set by hand in compose\.override\.yaml/, false],
    ["a rootless Docker", { installs: [HERE], check: { ...check, local_servers: null } }, /its own settings have to allow it first/, true],
  ])("explains %s beside that choice", async (_, state, words, works) => {
    show(state, listed);
    await press("Actions for Home");
    const item = within(await screen.findByRole("menu")).getByRole("menuitemcheckbox", { name: /servers/ });
    expect(item).toHaveTextContent(words);
    expect(item.hasAttribute("data-disabled")).toBe(!works);
  });

  it("offers nothing about servers with a command that doesn't know that choice", async () => {
    show({ installs: [{ ...HERE, local_servers: null }] }, listed);
    await press("Actions for Home");
    expect(within(await screen.findByRole("menu")).queryByRole("menuitemcheckbox", { name: /servers/ })).not.toBeInTheDocument();
  });

  it("is deleted only once its name is typed", async () => {
    const { shell } = show({ installs: [HERE] }, listed);
    await menu("Delete…");
    const dialog = await screen.findByRole("alertdialog", { name: "Delete “Home” from this computer?" });
    expect(dialog).toHaveTextContent(/deleted for good/);
    const confirm = within(dialog).getByRole("button", { name: "Delete" });
    expect(confirm).toHaveAttribute("aria-disabled", "true");
    await userEvent.click(confirm);
    await userEvent.type(within(dialog).getByRole("textbox"), "loc{Enter}");
    expect(within(dialog).getByRole("alert")).toHaveTextContent("Enter it exactly as shown, capitals too");
    expect(shell.localRemove).not.toHaveBeenCalled();
    await userEvent.type(within(dialog).getByRole("textbox"), "al");
    await userEvent.click(confirm);
    expect(shell.localRemove).toHaveBeenCalledWith("local", "http://localhost:8080", "c");
  });

  it("isn't deleted when another took its place while the question was open", async () => {
    const { shell, tell, go } = show({ installs: [HERE] }, listed);
    act(() => go({ place: "delete", name: "local" }));
    const dialog = await screen.findByRole("alertdialog", { name: "Delete “Home” from this computer?" });
    await userEvent.type(within(dialog).getByRole("textbox"), "local");
    tell(localOf({ installs: [{ ...HERE, address: "http://localhost:9090" }] }));
    shell.localRemove.mockRejectedValueOnce("unknown");
    await userEvent.click(within(dialog).getByRole("button", { name: "Delete" }));
    expect(shell.localRemove).toHaveBeenCalledWith("local", "http://localhost:8080", "c");
    expect((await screen.findAllByText(/Nothing was deleted/)).length).toBeGreaterThan(0);
  });

  it("asks for the name also when the Instance menu deletes it", async () => {
    const { shell, go } = show({ installs: [HERE] }, listed);
    act(() => go({ place: "delete", name: "local" }));
    const dialog = await screen.findByRole("alertdialog", { name: "Delete “Home” from this computer?" });
    await userEvent.click(within(dialog).getByRole("button", { name: "Cancel" }));
    await waitFor(() => expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument());
    expect(shell.localRemove).not.toHaveBeenCalled();
  });

  it("gets a second one beside it", async () => {
    show({ installs: [HERE] }, listed);
    await press("New Kaeso on this computer…");
    expect(await heading("Set up Kaeso on this computer")).toBeInTheDocument();
  });
});
