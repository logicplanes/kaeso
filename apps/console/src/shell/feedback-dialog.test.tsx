import { describe, expect, it } from "vitest";
import { act, screen, waitFor, within } from "@testing-library/react";
import { ORG, signedIn, whoAmI } from "~/test/fixtures";
import { feedbackInfo, instanceFeedback, updates } from "~/test/fixtures/instance-account";
import { apiError, on, page, requests } from "~/test/network";
import { renderApp } from "~/test/render";
import { notifications } from "~/test/fixtures/org";
import { codePoints, feedbackBody, routePattern } from "./feedback-dialog";
import { openFeedback } from "./feedback-host";

const PATH = `/orgs/${ORG}/projects`;
const CLIENT = { browser: "Firefox 140", system: "macOS" };

async function openDialog(path = PATH) {
  const app = await renderApp(path);
  await app.user.click(await screen.findByRole("button", { name: "Ada Okafor", description: "Settings and sign out" }));
  await app.user.click(await screen.findByRole("menuitem", { name: "Send feedback" }));
  const dialog = await screen.findByRole("dialog", { name: "Send feedback" });
  await within(dialog).findByRole("textbox", { name: "Message" });
  return { ...app, dialog };
}

describe("the account menu", () => {
  it("has no Send feedback when the install doesn't offer it", async () => {
    signedIn({ session: whoAmI({ feedback: false }) });
    const off = await renderApp(PATH);
    await off.user.click(await screen.findByRole("button", { name: "Ada Okafor", description: "Settings and sign out" }));
    expect(within(await screen.findByRole("menu")).queryByRole("menuitem", { name: "Send feedback" })).not.toBeInTheDocument();
  });

  it("offers Send feedback above the legal links", async () => {
    signedIn({ session: whoAmI({ feedback: true, legal: { imprint_url: "https://example.com/imprint", privacy_url: null } }) });
    const on_ = await renderApp(PATH);
    await on_.user.click(await screen.findByRole("button", { name: "Ada Okafor", description: "Settings and sign out" }));
    const items = within(await screen.findByRole("menu"))
      .getAllByRole("menuitem")
      .map((i) => i.textContent);
    expect(items.slice(-3)).toEqual(["Send feedback", "Legal notice", "Sign out"]);
    expect(requests("GET", "me/feedback")).toHaveLength(0);
  });
});

describe("the feedback dialog", () => {
  it("sends exactly what it shows, and gives the reference", async () => {
    signedIn({ session: whoAmI({ feedback: true }) });
    on("GET", "me/feedback", feedbackInfo());
    on("POST", "me/feedback", { id: "fb_7c1a2b3c4d5e", destination: "update.kaeso.app" });
    const { user, dialog } = await openDialog(`/orgs/${ORG}/projects`);
    const send = within(dialog).getByRole("button", { name: "Send feedback" });
    expect(send).toHaveAttribute("aria-disabled", "true");
    expect(within(dialog).getByRole("radio", { name: "Problem" })).toBeChecked();
    await user.click(within(dialog).getByRole("radio", { name: "Idea" }));
    const message = within(dialog).getByRole("textbox", { name: "Message" });
    expect(message).toHaveAttribute("placeholder", "What would you like Kaeso to do?");
    await user.type(message, "Group keys by project");
    expect(within(dialog).getByText("21 of 2,000 characters")).toBeInTheDocument();

    await user.click(within(dialog).getByRole("checkbox", { name: "Kaeso may answer me by email" }));
    const address = within(dialog).getByRole("textbox", { name: "Answer at" });
    expect(address).toHaveValue("ada@example.com");
    await user.click(within(dialog).getByRole("checkbox", { name: /Attach technical details/ }));
    await user.click(within(dialog).getByRole("button", { name: /What's sent/ }));
    expect(dialog.textContent).toContain('"page": "/orgs/$org/projects"');
    expect(dialog.textContent).toContain('"reply_to": "ada@example.com"');
    expect(dialog.textContent).not.toContain(ORG);

    await user.click(send);
    expect(
      await within(dialog).findByText(/update\.kaeso\.app took it as fb_7c1a2b3c4d5e\. If there's a question, the answer goes to ada@example\.com\./),
    ).toBeInTheDocument();
    expect(screen.getByRole("dialog", { name: "Thanks for your feedback" })).toBeInTheDocument();
    const sent = requests("POST", "me/feedback").map((r) => r.body as Record<string, unknown>);
    expect(sent).toHaveLength(1);
    expect(sent[0]).toMatchObject({ schema: 1, kind: "idea", message: "Group keys by project", reply_to: "ada@example.com" });
    expect(Object.keys(sent[0] ?? {})).toEqual(["schema", "kind", "message", "reply_to", "details"]);
    expect(sent[0]?.details).toMatchObject({ version: "40.4.2", deploy: "compose", page: "/orgs/$org/projects" });
    expect(Object.keys(sent[0]?.details as object)).toEqual(["version", "deploy", "browser", "system", "page"]);
    await user.click(screen.getAllByRole("button", { name: "Close" }).at(-1) as HTMLElement);
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
  });

  it("sends no address or details unless they're ticked, and links the privacy policy", async () => {
    signedIn({ session: whoAmI({ feedback: true }) });
    on("GET", "me/feedback", feedbackInfo());
    on("POST", "me/feedback", { id: "fb_000000000001", destination: "update.kaeso.app" });
    const { user, dialog } = await openDialog();
    expect(within(dialog).getByRole("link", { name: /How Kaeso handles feedback/ })).toHaveAttribute("href", "https://kaeso.app/datenschutz#feedback");
    await user.type(within(dialog).getByRole("textbox", { name: "Message" }), "It broke");
    await user.keyboard("{Control>}{Enter}{/Control}");
    await within(dialog).findByText("update.kaeso.app took it as fb_000000000001.");
    expect(requests("POST", "me/feedback").map((r) => r.body)).toEqual([{ schema: 1, kind: "problem", message: "It broke", reply_to: null, details: null }]);
  });

  it("counts characters as the gateway does and won't send a message that's too long", async () => {
    signedIn({ session: whoAmI({ feedback: true }) });
    on("GET", "me/feedback", feedbackInfo({ max_message: 5 }));
    const { user, dialog } = await openDialog();
    const message = within(dialog).getByRole("textbox", { name: "Message" });
    await user.click(message);
    await user.paste("🙂🙂🙂🙂🙂🙂");
    expect(within(dialog).getByText("1 character too many")).toBeInTheDocument();
    await user.click(within(dialog).getByRole("button", { name: "Send feedback" }));
    expect(requests("POST", "me/feedback")).toHaveLength(0);
    expect(codePoints("🙂a")).toBe(2);
  });

  it("says why it can't send while the release server is out of reach", async () => {
    signedIn({ session: whoAmI({ feedback: true }) });
    on("GET", "me/feedback", feedbackInfo({ state: "offline" }));
    const { user, dialog } = await openDialog();
    expect(within(dialog).getByText(/couldn't reach update\.kaeso\.app at its last check/)).toBeInTheDocument();
    await user.type(within(dialog).getByRole("textbox", { name: "Message" }), "Hello");
    expect(within(dialog).getByRole("button", { name: "Send feedback" })).toHaveAttribute("aria-disabled", "true");
  });

  it.each([
    [{ state: "closed", destination: null } as const, "update.kaeso.app isn't taking feedback right now. Try again later."],
    [{ state: "off", stopped_by: "admin" } as const, "Sending feedback is turned off on this install."],
  ])("says why it can't send when the install is %o", async (state, why) => {
    signedIn({ session: whoAmI({ feedback: true }) });
    on("GET", "me/feedback", feedbackInfo(state));
    const { dialog } = await openDialog();
    expect(within(dialog).getByText(why)).toBeInTheDocument();
    expect(within(dialog).getByText(/this install sends it to update\.kaeso\.app\./)).toBeInTheDocument();
  });

  it("names a mirror it sends to, and links no privacy policy of Kaeso's for it", async () => {
    signedIn({ session: whoAmI({ feedback: true }) });
    on("GET", "me/feedback", feedbackInfo({ destination: "releases.example.com" }));
    const { dialog } = await openDialog();
    expect(within(dialog).getByText(/this install sends it to releases\.example\.com\./)).toBeInTheDocument();
    expect(within(dialog).queryByRole("link", { name: /How Kaeso handles feedback/ })).not.toBeInTheDocument();
  });

  it("sends nothing on Ctrl+Enter before there's a message, and Cancel closes it", async () => {
    signedIn({ session: whoAmI({ feedback: true }) });
    on("GET", "me/feedback", feedbackInfo());
    const { user, dialog } = await openDialog();
    await user.keyboard("{Control>}{Enter}{/Control}");
    expect(requests("POST", "me/feedback")).toHaveLength(0);
    await user.click(within(dialog).getByRole("button", { name: "Cancel" }));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Send feedback" })).not.toBeInTheDocument());
  });

  it("keeps what was written when Escape closes it, until it is sent", async () => {
    signedIn({ session: whoAmI({ feedback: true }) });
    on("GET", "me/feedback", feedbackInfo());
    const { user, dialog } = await openDialog();
    await user.type(within(dialog).getByRole("textbox", { name: "Message" }), "The chart is empty");
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Send feedback" })).not.toBeInTheDocument());
    act(openFeedback);
    expect(await screen.findByRole("textbox", { name: "Message" })).toHaveValue("The chart is empty");
  });

  it("keeps what was written when a press beside it closes it", async () => {
    signedIn({ session: whoAmI({ feedback: true }) });
    on("GET", "me/feedback", feedbackInfo());
    const { user, dialog } = await openDialog();
    await user.type(within(dialog).getByRole("textbox", { name: "Message" }), "The chart is empty");
    await user.click(document.querySelector("[data-backdrop]") as Element);
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Send feedback" })).not.toBeInTheDocument());
    act(openFeedback);
    expect(await screen.findByRole("textbox", { name: "Message" })).toHaveValue("The chart is empty");
  });

  it("opens when it was asked for before the shell's listeners loaded", async () => {
    signedIn({ session: whoAmI({ feedback: true }) });
    on("GET", "me/feedback", feedbackInfo());
    openFeedback();
    await renderApp(PATH);
    expect(await screen.findByRole("dialog", { name: "Send feedback" })).toBeInTheDocument();
  });

  it("keeps the cursor in the message while it is sent with Ctrl+Enter", async () => {
    signedIn({ session: whoAmI({ feedback: true }) });
    on("GET", "me/feedback", feedbackInfo());
    on("POST", "me/feedback", () => new Promise(() => {}));
    const { user, dialog } = await openDialog();
    const message = within(dialog).getByRole("textbox", { name: "Message" });
    await user.type(message, "Hello{Control>}{Enter}{/Control}");
    await waitFor(() => expect(message).toHaveAttribute("readonly"));
    expect(message).toBeEnabled();
    expect(message).toHaveFocus();
  });

  it("shows the gateway's refusal and keeps what was written", async () => {
    signedIn({ session: whoAmI({ feedback: true }) });
    on("GET", "me/feedback", feedbackInfo());
    on("POST", "me/feedback", apiError(503, "unavailable", "update.kaeso.app isn't taking feedback right now; try again later."));
    const { user, dialog } = await openDialog();
    await user.type(within(dialog).getByRole("textbox", { name: "Message" }), "Hello");
    await user.click(within(dialog).getByRole("button", { name: "Send feedback" }));
    expect(await within(dialog).findByRole("alert")).toHaveTextContent("update.kaeso.app isn't taking feedback right now; try again later.");
    expect(within(dialog).getByRole("textbox", { name: "Message" })).toHaveValue("Hello");
    await user.type(within(dialog).getByRole("textbox", { name: "Message" }), " again");
    expect(within(dialog).queryByRole("alert")).not.toBeInTheDocument();
  });

  it("puts a refused reply address on its field", async () => {
    signedIn({ session: whoAmI({ feedback: true }) });
    on("GET", "me/feedback", feedbackInfo({ reply_to: null }));
    on("POST", "me/feedback", apiError(400, "invalid_request", "Enter an email address Kaeso can answer at, such as ada@example.com.", { param: "reply_to" }));
    const { user, dialog } = await openDialog();
    await user.type(within(dialog).getByRole("textbox", { name: "Message" }), "Hello");
    await user.click(within(dialog).getByRole("checkbox", { name: "Kaeso may answer me by email" }));
    expect(within(dialog).getByRole("button", { name: "Send feedback" })).toHaveAttribute("aria-disabled", "true");
    await user.type(within(dialog).getByRole("textbox", { name: "Answer at" }), "ada@");
    await user.click(within(dialog).getByRole("button", { name: "Send feedback" }));
    expect(await within(dialog).findByText("Enter an email address Kaeso can answer at, such as ada@example.com.")).toBeInTheDocument();
    expect(within(dialog).queryByRole("alert")).not.toBeInTheDocument();
  });

  it("offers to try again when it can't load", async () => {
    signedIn({ session: whoAmI({ feedback: true }) });
    on("GET", "me/feedback", apiError(500, "internal", "Something went wrong in the gateway; report request r1 to your admin."));
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("button", { name: "Ada Okafor", description: "Settings and sign out" }));
    await user.click(await screen.findByRole("menuitem", { name: "Send feedback" }));
    const dialog = await screen.findByRole("dialog", { name: "Send feedback" });
    expect(await within(dialog).findByText(/Something went wrong in the gateway/, {}, { timeout: 5000 })).toBeInTheDocument();
    on("GET", "me/feedback", feedbackInfo());
    await user.click(within(dialog).getByRole("button", { name: "Try again" }));
    expect(await within(dialog).findByRole("textbox", { name: "Message" })).toBeInTheDocument();
  }, 10_000);
});

describe("what the dialog sends", () => {
  it("names the page by its route, never by an id", () => {
    expect(routePattern("/orgs/$org/projects/$project/logs/")).toBe("/orgs/$org/projects/$project/logs");
    expect(routePattern(undefined)).toBe("/");
    expect(routePattern("/orgs/Acme Corp/$org")).toBe("/orgs/$/$org");
    expect(routePattern("/a/b/c/d/e/f/g/h/i/j/k/l/m/n")).toBe("/a/b/c/d/e/f/g/h/i/j/k/l");
  });

  it("builds the body in the gateway's order", () => {
    const body = feedbackBody({ kind: "other", message: "x", replyTo: null, details: true }, { version: "1.0.0", deploy: "helm" }, "/", CLIENT);
    expect(Object.keys(body)).toEqual(["schema", "kind", "message", "reply_to", "details"]);
    expect(Object.keys(body.details ?? {})).toEqual(["version", "deploy", "browser", "system", "page"]);
  });
});

describe("Instance › Updates", () => {
  it("shows the key and lets an admin hide feedback for everyone", async () => {
    signedIn({ session: whoAmI() });
    on("GET", "instance/updates", updates());
    on("GET", "instance/updates/jobs", page([]));
    on("GET", "instance/feedback", instanceFeedback());
    on("PATCH", "instance/feedback", instanceFeedback({ enabled: false, offered: false }));
    const { user } = await renderApp("/settings/instance/updates");
    const section = (await screen.findByRole("heading", { name: "For Kaeso's maintainers" })).closest("section") as HTMLElement;
    expect(within(section).getByText(/^In the account menu; this install signs and sends it\./)).toBeInTheDocument();
    await user.click(within(section).getByRole("button", { name: "See how it's sent" }));
    const sheet = await screen.findByRole("dialog", { name: "Feedback from the console" });
    expect(within(sheet).getByText("b600306cfa76723f")).toBeInTheDocument();
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    await user.click(within(section).getByRole("switch", { name: "Feedback from the console" }));
    await waitFor(() => expect(requests("PATCH", "instance/feedback").map((r) => r.body)).toEqual([{ enabled: false }]));
  });

  it("turns feedback on again, and says it's hidden while off", async () => {
    signedIn({ session: whoAmI() });
    on("GET", "instance/updates", updates());
    on("GET", "instance/updates/jobs", page([]));
    let current = instanceFeedback({ enabled: false, offered: false });
    on("GET", "instance/feedback", () => current);
    let answer: (value: unknown) => void = () => undefined;
    on("PATCH", "instance/feedback", () => new Promise((resolve) => (answer = resolve)));
    const { user } = await renderApp("/settings/instance/updates");
    const section = (await screen.findByRole("heading", { name: "For Kaeso's maintainers" })).closest("section") as HTMLElement;
    expect(within(section).getByText(/^Hidden from everyone's account menu\./)).toBeInTheDocument();
    const toggle = within(section).getByRole("switch", { name: "Feedback from the console" });
    expect(toggle).not.toBeChecked();
    await user.click(toggle);
    await waitFor(() => expect(toggle).toHaveAttribute("data-saving", "on"));
    expect(toggle, "nobody can send any yet").not.toBeChecked();
    current = instanceFeedback();
    answer(current);
    await waitFor(() => expect(toggle).toBeChecked());
    await waitFor(() => expect(requests("PATCH", "instance/feedback").map((r) => r.body)).toEqual([{ enabled: true }]));
    expect(await notifications().findByText("People can send feedback again")).toBeInTheDocument();
  });

  it("says when the feedback settings can't load", async () => {
    signedIn({ session: whoAmI() });
    on("GET", "instance/updates", updates());
    on("GET", "instance/updates/jobs", page([]));
    on("GET", "instance/feedback", apiError(500, "internal", "Something went wrong."));
    await renderApp("/settings/instance/updates");
    expect(await screen.findByText("The feedback settings couldn't load")).toBeInTheDocument();
  });

  it.each([
    ["config", "Off in the gateway's configuration (KAESO_FEEDBACK)."],
    ["update_checks", "Off while release checks are off in the gateway's configuration."],
    ["release_server", "Off: the release list comes from GitHub, which takes no feedback."],
    ["demo", "Off on a demo install."],
  ] as const)("says what turns it off whatever the switch says (%s)", async (stoppedBy, why) => {
    signedIn({ session: whoAmI() });
    on("GET", "instance/updates", updates());
    on("GET", "instance/updates/jobs", page([]));
    on("GET", "instance/feedback", instanceFeedback({ offered: false, stopped_by: stoppedBy, key: null, last_sent_at: null }));
    const { user } = await renderApp("/settings/instance/updates");
    const section = (await screen.findByRole("heading", { name: "For Kaeso's maintainers" })).closest("section") as HTMLElement;
    expect(within(section).getByText((_, el) => el?.tagName === "SPAN" && !!el.textContent?.startsWith(why))).toBeInTheDocument();
    expect(within(section).getByRole("switch", { name: "Feedback from the console" })).toHaveAttribute("aria-disabled", "true");
    await user.click(within(section).getByRole("button", { name: "See how it's sent" }));
    expect(await screen.findByText("Not made yet")).toBeInTheDocument();
  });
});
