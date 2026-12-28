import { cleanup, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Toaster } from "@logicplanes/kaeso-ui";
import { describe, expect, it } from "vitest";
import { Selector } from "./selector";
import { fakeShell, home, lab, snapshotOf, without, work } from "./test/shell";
import { translator } from "./text";
import type { Shell, Snapshot } from "./types";

const t = translator("en", "linux");

function show(snapshot: Partial<Snapshot> = {}, overrides: Partial<Shell> = {}) {
  const fake = fakeShell(overrides);
  render(
    <>
      <Selector t={t} shell={fake.shell} snapshot={snapshotOf(snapshot)} local={without} onSetUp={() => {}} onWork={() => {}} />
      <Toaster />
    </>,
  );
  return fake.shell;
}

const three = { instances: [work, lab, home], current: "a" };
const search = () => screen.getByRole("searchbox", { name: "Search or enter an address" });
const saveFailed = async () => (await screen.findAllByText("The change couldn’t be saved. Check that your disk has free space, then try again."))[0];
const add = () => screen.getByRole("button", { name: "Add" });

async function menuOf(name: string) {
  await userEvent.click(screen.getByRole("button", { name: `Actions for ${name}` }));
  return within(await screen.findByRole("menu"));
}

describe("the first start", () => {
  it("asks for an address with the field focused, and adds the install that answers", async () => {
    const shell = show();
    const field = screen.getByRole("textbox", { name: "Address of your Kaeso install" });
    expect(field).toHaveFocus();
    expect(field).toHaveAttribute("placeholder", "kaeso.example.com");
    expect(screen.getByRole("heading", { name: "Welcome to Kaeso" })).toBeInTheDocument();
    expect(add()).toBeDisabled();
    await userEvent.type(field, "kaeso.example.com{Enter}");
    await waitFor(() => expect(shell.addInstance).toHaveBeenCalledExactlyOnceWith("https://kaeso.example.com"));
    expect(shell.checkAddress).toHaveBeenCalledExactlyOnceWith("kaeso.example.com");
    await waitFor(() => expect(field).toHaveValue(""));
  });

  it("opens the demo", async () => {
    const shell = show();
    await userEvent.click(screen.getByRole("button", { name: "Open the demo" }));
    await waitFor(() => expect(shell.addInstance).toHaveBeenCalledExactlyOnceWith("https://demo.kaeso.app"));
  });

  it("says that the demo can't be reached, and not that the empty address field is wrong", async () => {
    const shell = show({}, { checkAddress: async (text) => ({ status: "problem", url: `https://${text}`, address: text, problem: { kind: "unreachable" } }) });
    await userEvent.click(screen.getByRole("button", { name: "Open the demo" }));
    expect((await screen.findAllByText("Can’t reach the demo right now. Check your connection, then try again."))[0]).toBeInTheDocument();
    expect(screen.getByRole("textbox", { name: "Address of your Kaeso install" })).not.toHaveAttribute("aria-invalid");
    expect(screen.queryByRole("button", { name: "Add anyway" })).not.toBeInTheDocument();
    expect(shell.addInstance).not.toHaveBeenCalled();
  });

  it("can't be closed with Escape, because there is no instance to go back to", async () => {
    const shell = show();
    await userEvent.keyboard("{Escape}");
    expect(shell.closeSelector).not.toHaveBeenCalled();
  });
});

describe("an address that can't be added as typed", () => {
  it("can be corrected where it stands: the field keeps the focus and every key as the notice comes and goes", async () => {
    show({}, { checkAddress: async (text) => ({ status: "problem", url: `https://${text}`, address: text, problem: { kind: "unreachable" } }) });
    const field = screen.getByRole("textbox", { name: "Address of your Kaeso install" });
    const looksFine = () => {
      expect(field).not.toHaveAttribute("aria-invalid");
      expect(field).not.toHaveAttribute("aria-describedby");
      expect(field.closest("[data-invalid]")).toBeNull();
      expect(field.closest(".field-notes")?.children).toHaveLength(1);
    };
    looksFine();
    await userEvent.type(field, "kaeso.example.org{Enter}");
    expect(await screen.findByText("Can’t reach this address. Check the address, or add it anyway.")).toBeInTheDocument();
    expect(field).toHaveFocus();
    expect(field).toBeInvalid();
    await userEvent.keyboard("{Backspace}{Backspace}{Backspace}com");
    expect(field).toHaveValue("kaeso.example.com");
    expect(field).toHaveFocus();
    looksFine();
  });

  it.each([
    ["empty", "Enter a web address, such as kaeso.example.com."],
    ["insecure", "Addresses on the internet need https://."],
  ] as const)("explains an address that is %s", async (reason, message) => {
    const shell = show({}, { checkAddress: () => Promise.resolve({ status: "invalid", reason }) });
    await userEvent.type(screen.getByRole("textbox"), "http://kaeso.example.com{Enter}");
    expect(await screen.findByText(message)).toBeInTheDocument();
    expect(shell.addInstance).not.toHaveBeenCalled();
    expect(screen.queryByRole("button", { name: "Add anyway" })).not.toBeInTheDocument();
    await userEvent.type(screen.getByRole("textbox"), "s");
    expect(screen.queryByText(message)).not.toBeInTheDocument();
  });

  it.each([
    [{ kind: "not-kaeso" }, "No Kaeso install answers at this address. Check the address, or add it anyway."],
    [{ kind: "unreachable" }, "Can’t reach this address. Check the address, or add it anyway."],
    [{ kind: "certificate" }, "Can’t reach this address. Check the address, or add it anyway."],
  ] as const)("offers to add an address anyway when the check finds %o", async (problem, message) => {
    const shell = show(
      {},
      { checkAddress: () => Promise.resolve({ status: "problem", url: "https://kaeso.example.com", address: "kaeso.example.com", problem }) },
    );
    await userEvent.type(screen.getByRole("textbox"), "kaeso.example.com{Enter}");
    expect(await screen.findByText(message)).toBeInTheDocument();
    expect(shell.addInstance).not.toHaveBeenCalled();
    await userEvent.click(screen.getByRole("button", { name: "Add anyway" }));
    await waitFor(() => expect(shell.addInstance).toHaveBeenCalledExactlyOnceWith("https://kaeso.example.com"));
    expect(screen.queryByText(message)).not.toBeInTheDocument();
  });

  it("opens the instance that already has this address instead of adding it twice", async () => {
    const shell = show(three, { checkAddress: () => Promise.resolve({ status: "known", id: "b", name: "Lab" }) });
    await userEvent.type(search(), "https://LAB.example.com:8443/{Enter}");
    await waitFor(() => expect(shell.openInstance).toHaveBeenCalledExactlyOnceWith("b"));
    expect(shell.addInstance).not.toHaveBeenCalled();
  });

  it("says so when the list can't be saved", async () => {
    show({}, { addInstance: () => Promise.reject(new Error("disk full")) });
    await userEvent.type(screen.getByRole("textbox"), "kaeso.example.com{Enter}");
    expect(await saveFailed()).toBeInTheDocument();
    expect(add()).toBeEnabled();
  });
});

describe("the list of instances", () => {
  it("lists every instance by name and address and marks the open one", () => {
    show(three);
    expect(screen.getByText("Instances")).toBeInTheDocument();
    for (const instance of [work, lab, home]) {
      expect(screen.getByText(instance.name)).toBeInTheDocument();
      expect(screen.getByText(instance.address)).toBeInTheDocument();
    }
    expect(screen.getAllByText("Current")).toHaveLength(1);
    expect(screen.queryByRole("status")).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Open the demo" })).not.toBeInTheDocument();
  });

  it("filters by name or address, opens the only match on Enter, and clears", async () => {
    const shell = show(three);
    await userEvent.type(search(), "LAB");
    expect(screen.getByText("Lab")).toBeInTheDocument();
    expect(screen.queryByText("Work")).not.toBeInTheDocument();
    await userEvent.keyboard("{Enter}");
    expect(shell.openInstance).toHaveBeenCalledExactlyOnceWith("b");
    expect(shell.checkAddress).not.toHaveBeenCalled();
    await userEvent.clear(search());
    await userEvent.type(search(), "localhost");
    expect(screen.getByText("Home")).toBeInTheDocument();
    expect(screen.queryByText("Lab")).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Clear search" }));
    expect(search()).toHaveValue("");
    expect(screen.getByText("Work")).toBeInTheDocument();
  });

  it("adds what was typed from the Add button, even when it is part of a saved address", async () => {
    const shell = show(three, { checkAddress: () => Promise.resolve({ status: "kaeso", url: "https://example.com:8443" }) });
    await userEvent.type(search(), "example.com:8443");
    expect(screen.queryByText("Work")).not.toBeInTheDocument();
    await userEvent.click(add());
    await waitFor(() => expect(shell.addInstance).toHaveBeenCalledExactlyOnceWith("https://example.com:8443"));
    expect(shell.openInstance).not.toHaveBeenCalled();
  });

  it("opens the only match by a name with punctuation", async () => {
    const shell = show({ instances: [{ ...work, name: "Work / Production" }, lab], current: "b" });
    await userEvent.type(search(), "work / prod{Enter}");
    expect(shell.openInstance).toHaveBeenCalledExactlyOnceWith("a");
    expect(shell.checkAddress).not.toHaveBeenCalled();
  });

  it("opens the only match when its whole address is typed", async () => {
    const shell = show(three);
    await userEvent.type(search(), "Lab.Example.com:8443{Enter}");
    expect(shell.openInstance).toHaveBeenCalledExactlyOnceWith("b");
    expect(shell.checkAddress).not.toHaveBeenCalled();
  });

  it("says when nothing matches, and adds what was typed as a new address", async () => {
    const shell = show(three);
    await userEvent.type(search(), "new.example.com");
    expect(screen.getByText("No matching instances")).toBeInTheDocument();
    await userEvent.click(add());
    await waitFor(() => expect(shell.addInstance).toHaveBeenCalledExactlyOnceWith("https://new.example.com"));
  });

  it("checks an address that matches several instances rather than guessing one", async () => {
    const shell = show(three);
    await userEvent.type(search(), "example.com{Enter}");
    await waitFor(() => expect(shell.checkAddress).toHaveBeenCalledExactlyOnceWith("example.com"));
    expect(shell.openInstance).not.toHaveBeenCalled();
  });

  it("opens an instance on click", async () => {
    const shell = show(three);
    await userEvent.click(screen.getByText("Home"));
    expect(shell.openInstance).toHaveBeenCalledExactlyOnceWith("c");
  });

  it("goes back to the current instance on Escape, but not while a menu is open", async () => {
    const shell = show(three);
    await menuOf("Lab");
    await userEvent.keyboard("{Escape}");
    expect(shell.closeSelector).not.toHaveBeenCalled();
    await waitFor(() => expect(document.querySelector("[role=menu]")).toBeNull());
    await userEvent.click(search());
    await userEvent.keyboard("{Escape}");
    expect(shell.closeSelector).toHaveBeenCalledOnce();
  });

  it("goes back to the current instance with Back, which is there only when there is one", async () => {
    const shell = show(three);
    await userEvent.click(screen.getByRole("button", { name: "Back" }));
    expect(shell.closeSelector).toHaveBeenCalledOnce();
    cleanup();
    show({ instances: [work], current: null });
    expect(screen.queryByRole("button", { name: "Back" })).not.toBeInTheDocument();
  });

  it("stays open on Escape when the current instance was removed", async () => {
    const shell = show({ instances: [work], current: "gone" });
    await userEvent.keyboard("{Escape}");
    expect(shell.closeSelector).not.toHaveBeenCalled();
  });
});

describe("the actions of an instance", () => {
  it("moves an instance up or down, except past the ends", async () => {
    const shell = show(three);
    let menu = await menuOf("Work");
    expect(menu.getByRole("menuitem", { name: "Move up" })).toHaveAttribute("aria-disabled", "true");
    await userEvent.click(menu.getByRole("menuitem", { name: "Move down" }));
    expect(shell.moveInstance).toHaveBeenLastCalledWith("a", 1);
    menu = await menuOf("Home");
    expect(menu.getByRole("menuitem", { name: "Move down" })).toHaveAttribute("aria-disabled", "true");
    await userEvent.click(menu.getByRole("menuitem", { name: "Move up" }));
    expect(shell.moveInstance).toHaveBeenLastCalledWith("c", 1);
  });

  it("opens an instance in the browser and copies its address", async () => {
    const shell = show(three);
    await userEvent.click((await menuOf("Lab")).getByRole("menuitem", { name: "Open in browser" }));
    expect(shell.openInBrowser).toHaveBeenCalledExactlyOnceWith("b");
    await userEvent.click((await menuOf("Lab")).getByRole("menuitem", { name: "Copy address" }));
    expect(shell.copyAddress).toHaveBeenCalledExactlyOnceWith("b");
  });

  it("renames an instance, trimming the name and refusing an empty one", async () => {
    const shell = show(three);
    await userEvent.click((await menuOf("Lab")).getByRole("menuitem", { name: "Rename…" }));
    const dialog = within(await screen.findByRole("dialog", { name: "Rename instance" }));
    expect(dialog.getByText("The name shows in this app and in the kaeso command; the install keeps its own.")).toBeInTheDocument();
    const name = dialog.getByRole("textbox", { name: "Name" });
    expect(name).toHaveValue("Lab");
    await userEvent.clear(name);
    expect(dialog.getByRole("button", { name: "Rename" })).toBeDisabled();
    await userEvent.type(name, "   {Enter}");
    expect(shell.renameInstance).not.toHaveBeenCalled();
    await userEvent.clear(name);
    await userEvent.type(name, "  Laboratory ");
    await userEvent.click(dialog.getByRole("button", { name: "Rename" }));
    expect(shell.renameInstance).toHaveBeenCalledExactlyOnceWith("b", "Laboratory");
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
  });

  it("says when another instance already has the name", async () => {
    show(three, { renameInstance: () => Promise.reject("taken") });
    await userEvent.click((await menuOf("Lab")).getByRole("menuitem", { name: "Rename…" }));
    const dialog = within(await screen.findByRole("dialog", { name: "Rename instance" }));
    const name = dialog.getByRole("textbox", { name: "Name" });
    await userEvent.clear(name);
    await userEvent.type(name, "Work{Enter}");
    expect((await screen.findAllByText("Another instance is already called “Work”. Choose a different name."))[0]).toBeInTheDocument();
  });

  it("says when a new name couldn't be saved", async () => {
    show(three, { renameInstance: () => Promise.reject("unsaved") });
    await userEvent.click((await menuOf("Lab")).getByRole("menuitem", { name: "Rename…" }));
    const dialog = within(await screen.findByRole("dialog", { name: "Rename instance" }));
    await userEvent.type(dialog.getByRole("textbox", { name: "Name" }), "2{Enter}");
    expect(await saveFailed()).toBeInTheDocument();
  });

  it.each([
    [
      "newer",
      "A newer version of Kaeso changed your instance list",
      "This version can’t read /home/owner/.config/kaeso/instances.json, so it shows no changes and saves none. Update the app to use your instances again.",
    ],
    [
      "broken",
      "Your instance list can’t be read",
      "The app left /home/owner/.config/kaeso/instances.json as it is and saves no changes. Repair the file, or move it away to start a new list.",
    ],
    [
      "unusable",
      "Your instance list can’t be opened or saved",
      "Check that you may read and write /home/owner/.config/kaeso/instances.json and that your disk has free space.",
    ],
  ] as const)("says why the list can't be used when it is %s", (trouble, title, hint) => {
    show({ ...three, trouble });
    const notice = within(screen.getByRole("status"));
    expect(notice.getByText(title)).toBeInTheDocument();
    expect(notice.getByText(hint)).toBeInTheDocument();
    expect(screen.getByText("Work")).toBeInTheDocument();
  });

  it("keeps the name when renaming is cancelled", async () => {
    const shell = show(three);
    await userEvent.click((await menuOf("Lab")).getByRole("menuitem", { name: "Rename…" }));
    const dialog = within(await screen.findByRole("dialog", { name: "Rename instance" }));
    await userEvent.type(dialog.getByRole("textbox", { name: "Name" }), "x");
    await userEvent.click(dialog.getByRole("button", { name: "Cancel" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    expect(shell.renameInstance).not.toHaveBeenCalled();
  });

  it("removes an instance only after it is confirmed", async () => {
    const shell = show(three);
    await userEvent.click((await menuOf("Lab")).getByRole("menuitem", { name: "Remove…" }));
    let dialog = within(await screen.findByRole("alertdialog", { name: "Remove “Lab”?" }));
    expect(
      dialog.getByText(
        "The app and the kaeso command sign you out of this instance on this computer and forget its address. The install itself doesn’t change.",
      ),
    ).toBeInTheDocument();
    await userEvent.click(dialog.getByRole("button", { name: "Cancel" }));
    await waitFor(() => expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument());
    expect(shell.removeInstance).not.toHaveBeenCalled();
    await userEvent.click((await menuOf("Lab")).getByRole("menuitem", { name: "Remove…" }));
    dialog = within(await screen.findByRole("alertdialog", { name: "Remove “Lab”?" }));
    await userEvent.click(dialog.getByRole("button", { name: "Remove" }));
    await waitFor(() => expect(shell.removeInstance).toHaveBeenCalledExactlyOnceWith("b"));
  });

  it.each([
    ["renaming", "Rename…", "Rename", "dialog"],
    ["removing", "Remove…", "Remove", "alertdialog"],
  ] as const)("says so when %s can't be saved", async (_, item, confirm, role) => {
    const refuse = () => Promise.reject(new Error("disk full"));
    show(three, { renameInstance: refuse, removeInstance: refuse });
    await userEvent.click((await menuOf("Lab")).getByRole("menuitem", { name: item }));
    await userEvent.click(within(await screen.findByRole(role)).getByRole("button", { name: confirm }));
    expect(await saveFailed()).toBeInTheDocument();
  });

  it("says so when moving can't be saved", async () => {
    show(three, { moveInstance: () => Promise.reject(new Error("disk full")) });
    await userEvent.click((await menuOf("Lab")).getByRole("menuitem", { name: "Move up" }));
    expect(await saveFailed()).toBeInTheDocument();
  });
});
