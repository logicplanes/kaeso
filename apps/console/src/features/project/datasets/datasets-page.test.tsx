import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { Icon, icons } from "@logicplanes/kaeso-ui";
import type { DatasetItemView, DatasetView, FromLogsAdded } from "~/api/generated/types";
import { applyLanguage } from "~/test/language";
import { signedIn, without } from "~/test/fixtures";
import { hoverReason, notifications } from "~/test/fixtures/org";
import { projectData, projectPath } from "~/test/fixtures/project";
import { logContent, logEntry, logRow, logsData } from "~/test/fixtures/project-logs";
import { apiError, on, page, requests } from "~/test/network";
import { asPhone } from "~/test/phone";
import { renderApp } from "~/test/render";
import { leftOut } from "./from-logs-dialog";
import { expectedText, itemTitle, uploadLine } from "./text";

const DATASETS = "orgs/:org/projects/:project/datasets";
const DATASET = `${DATASETS}/:dataset`;
const ITEMS = `${DATASET}/items`;
const ITEM = `${ITEMS}/:item`;

const dataset = (d: Partial<DatasetView> = {}): DatasetView => ({
  id: "dset_support",
  project_id: "proj_checkout",
  name: "Support mail",
  description: "Mail the support team answered.",
  item_count: 2,
  created_by: "usr_owner",
  created_at: "2026-10-14T09:00:00Z",
  updated_at: "2026-10-15T09:00:00Z",
  archived_at: null,
  ...d,
});

const item = (i: Partial<DatasetItemView> = {}): DatasetItemView => ({
  id: "ditem_1",
  dataset_id: "dset_support",
  input: {
    messages: [
      { role: "system", content: "Be brief." },
      { role: "user", content: "Where is my parcel?" },
    ],
  },
  expected: "It arrives tomorrow.",
  variables: { company: "Acme" },
  metadata: { request_id: "req_0001" },
  source_request_id: "req_0001",
  bytes: 180,
  created_by: "usr_owner",
  created_at: "2026-10-14T09:00:00Z",
  updated_at: "2026-10-14T09:00:00Z",
  ...i,
});

const second = item({
  id: "ditem_2",
  input: { messages: [{ role: "user", content: [{ type: "text", text: "Refund?" }] }] },
  expected: { refund: true },
  variables: {},
  metadata: {},
});

function datasetsApi(list: DatasetView[] = [dataset()], items: DatasetItemView[] = [item(), second]) {
  on("GET", DATASETS, page(list));
  on(
    "GET",
    DATASET,
    ({ params }: { params: Record<string, string> }) =>
      list.find((d) => d.id === params.dataset) ?? apiError(404, "not_found", "No such dataset, or you cannot see it."),
  );
  on("GET", ITEMS, page(items));
}

const body = (method: string, path: string) => requests(method, path).at(-1)?.body;

describe("dataset text", () => {
  it("names an item by its last user message and writes what it expects", () => {
    expect(itemTitle({ messages: [{ role: "user", content: "  Hi\nthere " }] })).toBe("Hi there");
    expect(itemTitle({ messages: [{ role: "user", content: [{ type: "image_url" }, { type: "text", text: "Look" }] }] })).toBe("Look");
    expect(itemTitle({ messages: [{ role: "user", content: 3 }] })).toBe("A request without text");
    expect(itemTitle({ messages: "no" })).toBe("A request without text");
    expect(itemTitle(null)).toBe("A request without text");
    expect(expectedText(null)).toBe("");
    expect(expectedText(undefined)).toBe("");
    expect(expectedText("Yes")).toBe("Yes");
    expect(expectedText({ a: 1 })).toBe('{\n  "a": 1\n}');
    expect(uploadLine("lines[4].input")).toBe(5);
    expect(uploadLine("body")).toBeUndefined();
    expect(uploadLine(null)).toBeUndefined();
  });

  it("says what copying left out, and nothing when nothing was", () => {
    const none: FromLogsAdded = { added: 3, no_content: 0, not_text: 0, unwritable: 0, too_large: 0, not_found: 0, capped: false };
    expect(leftOut(none)).toBeUndefined();
    expect(leftOut({ added: 0, no_content: 2, not_text: 1, unwritable: 1, too_large: 1, not_found: 1, capped: true })).toBe(
      "Left out: Only the newest 1,000 requests were copied; 2 without logged content; 1 that generates no text; 1 Chat Completions can't hold; 1 larger than 256 KiB; 1 not in the log",
    );
  });

  it("joins what copying left out with the reader's semicolon", async () => {
    await applyLanguage("zh-CN");
    expect(leftOut({ added: 0, no_content: 2, not_text: 0, unwritable: 0, too_large: 0, not_found: 1, capped: false })).toBe(
      "已省略：2 个没有记录内容；1 个不在日志中",
    );
  });
});

describe("DatasetsPage", () => {
  it("lists the active datasets with their size, and the archived ones on their tab", async () => {
    signedIn();
    projectData();
    datasetsApi([
      dataset(),
      dataset({ id: "dset_empty", name: "Empty", description: "", item_count: 0 }),
      dataset({ id: "dset_old", name: "Old mail", archived_at: "2026-10-01T00:00:00Z", item_count: 1 }),
    ]);
    const { user } = await renderApp(projectPath("evals?tab=datasets"));
    const grid = await screen.findByRole("grid", { name: "Datasets" });
    const rows = within(grid).getAllByRole("gridcell");
    expect(rows).toHaveLength(2);
    expect(rows[0]).toHaveTextContent("Empty");
    expect(rows[0]).toHaveTextContent("No description");
    expect(rows[0]).toHaveTextContent("0 items");
    expect(rows[1]).toHaveTextContent("Support mail");
    expect(rows[1]).toHaveTextContent("2 items");
    await user.click(screen.getByRole("tab", { name: "Archived" }));
    await waitFor(() => expect(within(screen.getByRole("grid", { name: "Datasets" })).getAllByRole("gridcell")).toHaveLength(1));
    expect(screen.getByRole("grid", { name: "Datasets" })).toHaveTextContent("1 item");
    await user.click(screen.getByRole("tab", { name: "All" }));
    await waitFor(() => expect(within(screen.getByRole("grid", { name: "Datasets" })).getAllByRole("gridcell")).toHaveLength(3));
  });

  it("on a phone, chooses active or archived from a menu under the page's own tabs", async () => {
    asPhone();
    signedIn();
    projectData();
    datasetsApi([dataset(), dataset({ id: "dset_old", name: "Old mail", archived_at: "2026-10-01T00:00:00Z" })]);
    const { user } = await renderApp(projectPath("evals?tab=datasets"));
    const cells = () => within(screen.getByRole("grid", { name: "Datasets" })).getAllByRole("gridcell");
    await screen.findByRole("grid", { name: "Datasets" });
    for (const [name, count] of [
      ["All", 2],
      ["Archived", 1],
      ["Active", 1],
    ] as const) {
      await user.click(screen.getByRole("combobox", { name: "Datasets" }));
      await user.click(await screen.findByRole("option", { name }));
      await waitFor(() => expect(cells()).toHaveLength(count));
    }
  });

  it("offers the first dataset, and says when none is archived", async () => {
    signedIn();
    projectData();
    datasetsApi([]);
    const { user } = await renderApp(projectPath("evals?tab=datasets"));
    expect(await screen.findByText("No datasets yet")).toBeInTheDocument();
    expect(screen.getByRole("link", { name: /Read about datasets/ })).toHaveAttribute("href", expect.stringContaining("/console/datasets"));
    // Nothing to filter yet, so the scope stays out of the way.
    expect(screen.queryByRole("tab", { name: "Archived" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("tab", { name: "Evals" }));
    expect(await screen.findByRole("tab", { name: "Evals", selected: true })).toBeInTheDocument();
  });

  it("says when none is archived", async () => {
    signedIn();
    projectData();
    datasetsApi([dataset()]);
    const { user } = await renderApp(projectPath("evals?tab=datasets"));
    await user.click(await screen.findByRole("tab", { name: "Archived" }));
    expect(await screen.findByText("No archived datasets")).toBeInTheDocument();
    await user.click(screen.getByRole("tab", { name: "Active" }));
    await user.click(await screen.findByRole("button", { name: "Create dataset" }));
    expect(await screen.findByRole("dialog", { name: /Create dataset/ })).toBeInTheDocument();
  });

  it("finds datasets when every one is archived", async () => {
    signedIn();
    projectData();
    datasetsApi([dataset({ archived_at: "2026-10-16T00:00:00Z" })]);
    const { user } = await renderApp(projectPath("evals?tab=datasets"));
    expect(await screen.findByText("No datasets yet")).toBeInTheDocument();
    await user.click(screen.getByRole("tab", { name: "Archived" }));
    expect(await screen.findByText("Support mail")).toBeInTheDocument();
  });

  it("says why the datasets couldn't load", async () => {
    signedIn();
    projectData();
    on("GET", DATASETS, apiError(400, "invalid_request", "That project can't list datasets."));
    await renderApp(projectPath("evals?tab=datasets"));
    expect((await notifications().findAllByText("That project can't list datasets.")).length).toBeGreaterThan(0);
    expect(await screen.findByText("The datasets couldn't load")).toBeInTheDocument();
  });

  it("adds a dataset and opens it", async () => {
    signedIn();
    projectData();
    datasetsApi([]);
    const created = dataset({ id: "dset_new", name: "Refunds", item_count: 0 });
    let refuse = true;
    on("POST", DATASETS, () => {
      if (refuse) {
        refuse = false;
        return apiError(400, "invalid_request", "`description` holds at most 300 characters.", { param: "description" });
      }
      return created;
    });
    on("GET", `${DATASETS}/dset_new`, created);
    on("GET", `${DATASETS}/dset_new/items`, page([]));
    const { user, router } = await renderApp(projectPath("evals?tab=datasets&add=true"));
    const dialog = await screen.findByRole("dialog", { name: /Create dataset/ });
    const add = within(dialog).getByRole("button", { name: "Create dataset" });
    await hoverReason(user, add, /Give it a name/);
    await user.type(within(dialog).getByRole("textbox", { name: "Name" }), " Refunds ");
    await user.type(within(dialog).getByRole("textbox", { name: /^Description/ }), "Long");
    await user.click(add);
    expect(await within(dialog).findByText("`description` holds at most 300 characters.")).toBeInTheDocument();
    await user.click(add);
    await waitFor(() => expect(router.state.location.search).toMatchObject({ dataset: "dset_new" }));
    expect(body("POST", DATASETS)).toEqual({ name: "Refunds", description: "Long" });
    const sheet = await screen.findByRole("dialog", { name: "Refunds" });
    expect(await within(sheet).findByText("No items yet; add them here or from the request log.")).toBeInTheDocument();
    expect(within(sheet).getByRole("button", { name: "Export" })).toHaveAttribute("aria-disabled", "true");
  });

  it("offers no adding or changing a dataset without the right", async () => {
    signedIn({ projectRights: without("datasets.manage") });
    projectData();
    datasetsApi();
    const { user } = await renderApp(projectPath("evals?tab=datasets&dataset=dset_support&add=true"));
    const sheet = await screen.findByRole("dialog", { name: "Support mail" });
    expect(screen.queryByRole("dialog", { name: /Create dataset/ })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Create dataset" })).not.toBeInTheDocument();
    await within(sheet).findByText("Where is my parcel?");
    for (const name of ["Add item", "Upload", "Edit", "Archive dataset"]) expect(within(sheet).queryByRole("button", { name })).not.toBeInTheDocument();
    await user.click(within(sheet).getByText("Where is my parcel?"));
    const open = await screen.findByRole("dialog", { name: "Edit item" });
    expect(within(open).getByRole("textbox", { name: /^Expected reply/ })).toHaveAttribute("readonly");
    expect(within(open).queryByRole("button", { name: "Remove item" })).not.toBeInTheDocument();
  });

  it("shows a dataset's items, adds one, changes one and removes one", async () => {
    signedIn();
    projectData();
    datasetsApi();
    on("POST", ITEMS, () =>
      apiError(400, "invalid_request", "Kaeso can't read this as a Chat Completions request; check the field it names.", {
        param: "input.messages[1].content",
      }),
    );
    on("PATCH", ITEM, item());
    on("DELETE", ITEM, undefined);
    const { user } = await renderApp(projectPath("evals?tab=datasets&dataset=dset_support"));
    const sheet = await screen.findByRole("dialog", { name: "Support mail" });
    expect(await within(sheet).findByText("Where is my parcel?")).toBeInTheDocument();
    expect(within(sheet).getByText("It arrives tomorrow.")).toBeInTheDocument();
    expect(within(sheet).getByText("Refund?")).toBeInTheDocument();
    expect(sheet).toHaveTextContent("Mail the support team answered.");

    await user.click(within(sheet).getByRole("button", { name: "Add item" }));
    let dialog = await screen.findByRole("dialog", { name: "Add item" });
    const add = within(dialog).getByRole("button", { name: "Add item" });
    await hoverReason(user, add, /Write the message/);
    const more = within(dialog).getByRole("button", { name: "System message and variables Optional" });
    await user.click(more);
    await user.type(within(dialog).getByRole("textbox", { name: "System message" }), "Be brief.");
    await user.type(within(dialog).getByRole("textbox", { name: "Message" }), "When?");
    await user.type(within(dialog).getByRole("textbox", { name: /^Prompt variables/ }), "[[1]");
    expect(within(dialog).getByText(/Write a JSON object/)).toBeInTheDocument();
    await hoverReason(user, add, /Write a JSON object/);
    await user.click(more);
    expect(more, "closed, its head says that something inside is wrong").toHaveAccessibleName("System message and variables Check the fields inside");
    await user.click(more);
    await user.clear(within(dialog).getByRole("textbox", { name: /^Prompt variables/ }));
    await user.type(within(dialog).getByRole("textbox", { name: /^Prompt variables/ }), '{{"company": "Acme"}');
    await user.type(within(dialog).getByRole("textbox", { name: /^Expected reply/ }), '{{"when": "tomorrow"}');
    await user.click(add);
    expect(await within(dialog).findByText(/can't read this as a Chat Completions request/)).toBeInTheDocument();
    expect(body("POST", ITEMS)).toEqual({
      input: {
        messages: [
          { role: "system", content: "Be brief." },
          { role: "user", content: "When?" },
        ],
      },
      expected: { when: "tomorrow" },
      variables: { company: "Acme" },
    });
    on("POST", ITEMS, item({ id: "ditem_3" }));
    await user.clear(within(dialog).getByRole("textbox", { name: /^System message/ }));
    await user.clear(within(dialog).getByRole("textbox", { name: /^Prompt variables/ }));
    await user.clear(within(dialog).getByRole("textbox", { name: /^Expected reply/ }));
    await user.type(within(dialog).getByRole("textbox", { name: /^Expected reply/ }), "42");
    await user.click(add);
    expect(await notifications().findByText("Item added")).toBeInTheDocument();
    expect(body("POST", ITEMS)).toEqual({ input: { messages: [{ role: "user", content: "When?" }] }, expected: "42", variables: {} });

    await user.click(within(sheet).getByText("Where is my parcel?"));
    dialog = await screen.findByRole("dialog", { name: "Edit item" });
    expect(dialog).toHaveTextContent('"Be brief."');
    expect(dialog).toHaveTextContent('"request_id": "req_0001"');
    const expected = within(dialog).getByRole("textbox", { name: /^Expected reply/ });
    expect(expected).toHaveValue("It arrives tomorrow.");
    await user.clear(expected);
    await user.type(within(dialog).getByRole("textbox", { name: /^Prompt variables/ }), "x");
    await hoverReason(user, within(dialog).getByRole("button", { name: "Save" }), /Write a JSON object/);
    await user.clear(within(dialog).getByRole("textbox", { name: /^Prompt variables/ }));
    await user.click(within(dialog).getByRole("button", { name: "Save" }));
    expect(await notifications().findByText("Item saved")).toBeInTheDocument();
    expect(body("PATCH", ITEM)).toEqual({ expected: null, variables: {} });

    await user.click(within(sheet).getByText("Refund?"));
    dialog = await screen.findByRole("dialog", { name: "Edit item" });
    expect(within(dialog).getByRole("textbox", { name: /^Expected reply/ })).toHaveValue('{\n  "refund": true\n}');
    expect(within(dialog).getByRole("textbox", { name: /^Prompt variables/ })).toHaveValue("");
    await user.click(within(dialog).getByRole("button", { name: "Remove item" }));
    const confirm = await screen.findByRole("alertdialog", { name: "Remove this item?" });
    await user.click(within(confirm).getByRole("button", { name: "Remove item" }));
    expect(await notifications().findByText("Item removed")).toBeInTheDocument();
    expect(requests("DELETE", ITEM)[0]?.path).toMatch(/ditem_2$/);
  });

  it("shows more items on request", async () => {
    signedIn();
    projectData();
    datasetsApi([dataset({ item_count: 51 })]);
    on("GET", ITEMS, ({ query }: { query: URLSearchParams }) => (query.get("after") ? page([second]) : page([item()], "ditem_1")));
    const { user } = await renderApp(projectPath("evals?tab=datasets&dataset=dset_support"));
    const sheet = await screen.findByRole("dialog", { name: "Support mail" });
    await within(sheet).findByText("Where is my parcel?");
    await user.click(within(sheet).getByRole("button", { name: "Load more" }));
    expect(await within(sheet).findByText("Refund?")).toBeInTheDocument();
    expect(within(sheet).queryByRole("button", { name: "Load more" })).not.toBeInTheDocument();
  });

  it("uploads JSON Lines, naming the line the gateway refused", async () => {
    signedIn();
    projectData();
    datasetsApi();
    on("POST", `${ITEMS}/upload`, () =>
      apiError(400, "invalid_request", "`input` is a Chat Completions request body: a JSON object with `messages`.", { param: "lines[1].input" }),
    );
    const { user } = await renderApp(projectPath("evals?tab=datasets&dataset=dset_support"));
    const sheet = await screen.findByRole("dialog", { name: "Support mail" });
    await user.click(await within(sheet).findByRole("button", { name: "Upload" }));
    const dialog = await screen.findByRole("dialog", { name: "Upload items" });
    await hoverReason(user, within(dialog).getByRole("button", { name: "Upload" }), /Choose a file first/);
    const picker = dialog.querySelector('input[type="file"]') as HTMLInputElement;
    const big = new File(["x"], "big.jsonl");
    Object.defineProperty(big, "size", { value: 33 * 1024 * 1024 });
    await user.upload(picker, big);
    expect(await within(dialog).findByRole("alert")).toHaveTextContent("An upload holds at most 32 MiB; split the file.");
    const lines = '{"input":{"messages":[{"role":"user","content":"Hi"}]}}\n{"input":"Hi"}\n';
    await user.upload(picker, new File([lines], "items.jsonl", { type: "application/x-ndjson" }));
    expect(await within(dialog).findByText("items.jsonl")).toBeInTheDocument();
    expect(within(dialog).queryByText(/32 MiB/)).not.toBeInTheDocument();
    await user.click(within(dialog).getByRole("button", { name: "Upload" }));
    expect(await within(dialog).findByRole("alert")).toHaveTextContent("Line 2: `input` is a Chat Completions request body: a JSON object with `messages`.");
    expect(body("POST", `${ITEMS}/upload`)).toBe(lines);
    expect(requests("POST", `${ITEMS}/upload`)[0]?.headers.get("content-type")).toBe("application/x-ndjson");

    on("POST", `${ITEMS}/upload`, () => apiError(409, "conflict", "A dataset holds at most 10,000 items; start another dataset."));
    await user.click(within(dialog).getByRole("button", { name: "Upload" }));
    expect(await within(dialog).findByText("A dataset holds at most 10,000 items; start another dataset.")).toBeInTheDocument();
    on("POST", `${ITEMS}/upload`, { added: 2 });
    await user.upload(picker, new File([lines], "again.jsonl"));
    await user.click(await within(dialog).findByRole("button", { name: "Upload" }));
    expect(await notifications().findByText("2 items added")).toBeInTheDocument();
  });

  it("renames, exports and archives a dataset", async () => {
    signedIn();
    projectData();
    datasetsApi();
    on("PATCH", DATASET, dataset({ name: "Support mail, December" }));
    on("DELETE", DATASET, dataset({ archived_at: "2026-10-16T00:00:00Z" }));
    const written: string[] = [];
    const decoder = new TextDecoder();
    Object.defineProperty(window, "showSaveFilePicker", {
      configurable: true,
      writable: true,
      value: async () => ({
        name: "support.jsonl",
        createWritable: async () => new WritableStream<Uint8Array>({ write: (chunk) => void written.push(decoder.decode(chunk)) }),
      }),
    });
    on("GET", `${DATASET}/export`, () => new Response('{"input":{}}\n', { status: 200, headers: { "content-type": "application/x-ndjson" } }));
    const { user } = await renderApp(projectPath("evals?tab=datasets&dataset=dset_support"));
    const sheet = await screen.findByRole("dialog", { name: "Support mail" });

    await user.click(await within(sheet).findByRole("button", { name: "Edit" }));
    const edit = await screen.findByRole("dialog", { name: "Edit dataset" });
    const name = within(edit).getByRole("textbox", { name: "Name" });
    await user.clear(name);
    await hoverReason(user, within(edit).getByRole("button", { name: "Save" }), /Give it a name/);
    await user.type(name, "Support mail, December");
    await user.clear(within(edit).getByRole("textbox", { name: /^Description/ }));
    await user.click(within(edit).getByRole("button", { name: "Save" }));
    expect(await notifications().findByText("Dataset saved")).toBeInTheDocument();
    expect(body("PATCH", DATASET)).toEqual({ name: "Support mail, December", description: "" });

    await user.click(within(sheet).getByRole("button", { name: "Export" }));
    expect(await notifications().findByText("Dataset saved as support.jsonl")).toBeInTheDocument();
    expect(written.join("")).toBe('{"input":{}}\n');

    on("GET", `${DATASET}/export`, () => apiError(403, "permission_denied", "Exports are paused for this project."));
    await user.click(within(sheet).getByRole("button", { name: "Export" }));
    expect((await notifications().findAllByText("Exports are paused for this project.")).length).toBeGreaterThan(0);
    Reflect.deleteProperty(window, "showSaveFilePicker");

    await user.click(within(sheet).getByRole("button", { name: "Archive dataset" }));
    const confirm = await screen.findByRole("alertdialog", { name: "Archive dataset?" });
    await user.click(within(confirm).getByRole("button", { name: "Archive dataset" }));
    expect(await notifications().findByText("Dataset Support mail archived")).toBeInTheDocument();
  });

  it("downloads in the browser where it can't pick a file", async () => {
    signedIn();
    projectData();
    datasetsApi();
    const { user } = await renderApp(projectPath("evals?tab=datasets&dataset=dset_support"));
    const sheet = await screen.findByRole("dialog", { name: "Support mail" });
    await user.click(await within(sheet).findByRole("button", { name: "Export" }));
    await waitFor(() => expect(requests("GET", DATASET).length).toBeGreaterThan(1));
    expect(within(sheet).getByRole("button", { name: "Export" })).not.toHaveAttribute("aria-busy", "true");
  });

  it("shows an archived dataset read-only, and one that is gone", async () => {
    signedIn();
    projectData();
    datasetsApi([dataset({ archived_at: "2026-10-01T00:00:00Z" })]);
    const { user, router } = await renderApp(projectPath("evals?tab=datasets&dataset=dset_support&scope=all"));
    const sheet = await screen.findByRole("dialog", { name: "Support mail" });
    expect(await within(sheet).findByText(/Archived .*Its items stay but can't change/)).toBeInTheDocument();
    await hoverReason(user, within(sheet).getByRole("button", { name: "Add item" }), /Archived datasets can't change/);
    expect(within(sheet).queryByRole("button", { name: "Archive dataset" })).not.toBeInTheDocument();

    await router.navigate({ href: projectPath("evals?tab=datasets&dataset=dset_gone") });
    expect(await screen.findByText("This dataset doesn't exist or was removed.")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Back to datasets" }));
    await waitFor(() => expect(router.state.location.search).not.toHaveProperty("dataset"));
  });

  it("says why a dataset or its items couldn't load", async () => {
    signedIn();
    projectData();
    datasetsApi();
    on("GET", ITEMS, apiError(500, "internal", "Something went wrong."));
    const { router } = await renderApp(projectPath("evals?tab=datasets&dataset=dset_support"));
    const sheet = await screen.findByRole("dialog", { name: "Support mail" });
    expect(await within(sheet).findByText("The items couldn't load")).toBeInTheDocument();

    on("GET", DATASET, apiError(500, "internal", "Something went wrong."));
    await router.navigate({ href: projectPath("evals?tab=datasets&dataset=dset_other") });
    expect(await screen.findByText("Couldn't load this dataset.")).toBeInTheDocument();
  });
});

describe("Adding logged requests to a dataset", () => {
  const FROM_LOGS = `${ITEMS}/from-logs`;
  const added = (a: Partial<FromLogsAdded> = {}): FromLogsAdded => ({
    added: 2,
    no_content: 0,
    not_text: 0,
    unwritable: 0,
    too_large: 0,
    not_found: 0,
    capped: false,
    ...a,
  });

  it("copies the requests the filters keep into a dataset the person picks", async () => {
    signedIn();
    projectData();
    logsData({ rows: [logRow()] });
    datasetsApi([dataset(), dataset({ id: "dset_b", name: "Billing" }), dataset({ id: "dset_old", name: "Archived", archived_at: "2026-10-01T00:00:00Z" })]);
    on("POST", FROM_LOGS, added({ no_content: 1 }));
    const { user } = await renderApp(projectPath("logs?model=gpt-4o"));
    await screen.findByRole("row", { name: /key_web/ });
    await user.click(screen.getByRole("button", { name: "Add to dataset" }));
    const dialog = await screen.findByRole("dialog", { name: "Add these requests to a dataset" });
    const picker = await within(dialog).findByRole("combobox", { name: "Dataset" });
    expect(picker).toHaveTextContent("Billing");
    await user.click(picker);
    expect(screen.queryByRole("option", { name: "Archived" })).not.toBeInTheDocument();
    await user.click(await screen.findByRole("option", { name: "Support mail" }));
    await user.click(within(dialog).getByRole("button", { name: "Add to dataset" }));
    expect(await notifications().findByText("2 items added")).toBeInTheDocument();
    expect(notifications().getByText("Left out: 1 without logged content")).toBeInTheDocument();
    const sent = requests("POST", FROM_LOGS)[0];
    expect(sent?.path).toMatch(/dset_support\/items\/from-logs$/);
    expect(sent?.query.get("model")).toBe("gpt-4o");
    expect(sent?.body).toEqual({});
  });

  it("starts a dataset for them, once even when copying fails first", async () => {
    signedIn();
    projectData();
    logsData({ rows: [logRow()] });
    datasetsApi([]);
    on("POST", DATASETS, dataset({ id: "dset_new", name: "From the log", item_count: 0 }));
    on("POST", FROM_LOGS, () => apiError(503, "unavailable", "The request log is unavailable; try again."));
    const { user } = await renderApp(projectPath("logs"));
    await screen.findByRole("row", { name: /key_web/ });
    await user.click(screen.getByRole("button", { name: "Add to dataset" }));
    const dialog = await screen.findByRole("dialog", { name: "Add these requests to a dataset" });
    expect(await within(dialog).findByRole("combobox", { name: "Dataset" })).toHaveTextContent("A new dataset");
    const add = within(dialog).getByRole("button", { name: "Add to dataset" });
    await hoverReason(user, add, /Give it a name/);
    await user.type(within(dialog).getByRole("textbox", { name: "Name" }), "From the log");
    await user.click(add);
    expect(await within(dialog).findByText("The request log is unavailable; try again.")).toBeInTheDocument();
    on("POST", FROM_LOGS, added({ added: 1 }));
    await user.click(add);
    expect(await notifications().findByText("1 item added")).toBeInTheDocument();
    expect(requests("POST", DATASETS)).toHaveLength(1);
    expect(requests("POST", FROM_LOGS).map((r) => r.path.split("/").at(-3))).toEqual(["dset_new", "dset_new"]);
  });

  it("names the field of a new dataset the gateway refused", async () => {
    signedIn();
    projectData();
    logsData({ rows: [logRow()] });
    datasetsApi([]);
    on("POST", DATASETS, () => apiError(400, "invalid_request", "A name holds at most 100 characters.", { param: "name" }));
    const { user } = await renderApp(projectPath("logs"));
    await screen.findByRole("row", { name: /key_web/ });
    await user.click(screen.getByRole("button", { name: "Add to dataset" }));
    const dialog = await screen.findByRole("dialog", { name: "Add these requests to a dataset" });
    await user.type(await within(dialog).findByRole("textbox", { name: "Name" }), "x");
    await user.click(within(dialog).getByRole("button", { name: "Add to dataset" }));
    expect(await within(dialog).findAllByText("A name holds at most 100 characters.")).toHaveLength(1);
  });

  it("shows the dataset's icon on the buttons that copy requests into one", async () => {
    signedIn();
    projectData();
    logsData({ rows: [logRow()], entries: [logEntry()] });
    datasetsApi();
    const drawing = (el: HTMLElement) => el.querySelector("svg")?.innerHTML;
    const datasetIcon = drawing(render(<Icon icon={icons.database} />).container);
    expect(datasetIcon).toBeTruthy();
    await renderApp(projectPath("logs?log=req_0001"));
    const sheet = await screen.findByRole("dialog", { name: /gpt/i });
    expect(drawing(within(sheet).getByRole("button", { name: "Add to a dataset" }))).toBe(datasetIcon);
    expect(drawing(screen.getByRole("button", { name: "Add to dataset", hidden: true }))).toBe(datasetIcon);
  });

  it("copies one request from the inspector", async () => {
    signedIn();
    projectData();
    const request = { model: "gpt-5.4-mini", messages: [{ role: "user", content: "Where is order 7?" }] };
    logsData({ rows: [logRow()], entries: [logEntry({ content: logContent(request, null) })] });
    datasetsApi();
    on("POST", FROM_LOGS, added({ added: 1 }));
    const { user } = await renderApp(projectPath("logs?log=req_0001"));
    const sheet = await screen.findByRole("dialog", { name: /gpt/i });
    await user.click(within(sheet).getByRole("button", { name: "Add to a dataset" }));
    let dialog = await screen.findByRole("dialog", { name: "Add to a dataset" });
    expect(dialog).toHaveTextContent("Copies the request as an item");
    await within(dialog).findByRole("combobox", { name: "Dataset" });
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Add to a dataset" })).not.toBeInTheDocument());
    await user.click(within(sheet).getByRole("button", { name: "Add to a dataset" }));
    dialog = await screen.findByRole("dialog", { name: "Add to a dataset" });
    await within(dialog).findByRole("combobox", { name: "Dataset" });
    await user.keyboard("{Control>}{Enter}{/Control}");
    expect(await notifications().findByText("1 item added")).toBeInTheDocument();
    expect(body("POST", FROM_LOGS)).toEqual({ request_ids: ["req_0001"] });
    expect(requests("POST", FROM_LOGS)[0]?.query.toString()).toBe("");
  });

  it("says when the datasets couldn't load", async () => {
    signedIn();
    projectData();
    logsData({ rows: [logRow()] });
    on("GET", DATASETS, apiError(500, "internal", "Something went wrong."));
    const { user } = await renderApp(projectPath("logs"));
    await screen.findByRole("row", { name: /key_web/ });
    await user.click(screen.getByRole("button", { name: "Add to dataset" }));
    const dialog = await screen.findByRole("dialog", { name: "Add these requests to a dataset" });
    expect(await within(dialog).findByText("The datasets couldn't load")).toBeInTheDocument();
  });

  it("offers nothing without the right", async () => {
    signedIn({ projectRights: without("datasets.logs.add") });
    projectData();
    logsData({ rows: [logRow()], entries: [logEntry()] });
    await renderApp(projectPath("logs?log=req_0001"));
    const sheet = await screen.findByRole("dialog", { name: /gpt/i });
    await screen.findByRole("row", { name: /key_web/ });
    expect(screen.queryByRole("button", { name: "Add to dataset" })).not.toBeInTheDocument();
    expect(within(sheet).queryByRole("button", { name: "Add to a dataset" })).not.toBeInTheDocument();
  });

  it("can't copy when no request matches", async () => {
    signedIn();
    projectData();
    logsData({ rows: [] });
    const { user } = await renderApp(projectPath("logs"));
    const add = await screen.findByRole("button", { name: "Add to dataset" });
    await waitFor(() => expect(add).toHaveAttribute("aria-disabled", "true"));
    await hoverReason(user, add, /No requests match these filters/);
  });
});

describe("the dataset dialogs", () => {
  const ctrlEnter = "{Control>}{Enter}{/Control}";

  it("open, close and send from the keyboard", async () => {
    signedIn();
    projectData();
    datasetsApi(
      [dataset(), dataset({ id: "dset_bare", name: "Bare", description: "" })],
      [item(), item({ id: "ditem_4", input: { messages: [{ role: "user", content: "Any news?" }] }, expected: null })],
    );
    on("POST", DATASETS, dataset({ id: "dset_bare", name: "Bare", description: "" }));
    on("PATCH", DATASET, dataset());
    on("POST", ITEMS, item({ id: "ditem_3" }));
    on("PATCH", ITEM, item());
    on("POST", `${ITEMS}/upload`, { added: 1 });
    const { user, router } = await renderApp(projectPath("evals?tab=datasets"));
    await screen.findByRole("grid", { name: "Datasets" });

    await user.keyboard("c");
    await screen.findByRole("dialog", { name: /Create dataset/ });
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog", { name: /Create dataset/ })).not.toBeInTheDocument());
    await user.keyboard("c");
    let dialog = await screen.findByRole("dialog", { name: /Create dataset/ });
    await user.keyboard(ctrlEnter);
    expect(requests("POST", DATASETS)).toHaveLength(0);
    await user.type(within(dialog).getByRole("textbox", { name: "Name" }), "Bare");
    await user.keyboard(ctrlEnter);
    await waitFor(() => expect(router.state.location.search).toMatchObject({ dataset: "dset_bare" }));
    let sheet = await screen.findByRole("dialog", { name: "Bare" });
    expect(await within(sheet).findByText("No description")).toBeInTheDocument();
    expect(within(sheet).getByText("Nothing expected")).toBeInTheDocument();
    await user.keyboard("{Escape}");
    await waitFor(() => expect(router.state.location.search).not.toHaveProperty("dataset"));

    await user.click(within(screen.getByRole("grid", { name: "Datasets" })).getByText("Support mail"));
    sheet = await screen.findByRole("dialog", { name: "Support mail" });
    await within(sheet).findByText("Where is my parcel?");

    await user.click(within(sheet).getByRole("button", { name: "Edit" }));
    await screen.findByRole("dialog", { name: "Edit dataset" });
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Edit dataset" })).not.toBeInTheDocument());
    await user.click(within(sheet).getByRole("button", { name: "Edit" }));
    await screen.findByRole("dialog", { name: "Edit dataset" });
    await user.keyboard(ctrlEnter);
    await waitFor(() => expect(requests("PATCH", DATASET)).toHaveLength(1));

    await user.click(within(sheet).getByRole("button", { name: "Add item" }));
    await screen.findByRole("dialog", { name: "Add item" });
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Add item" })).not.toBeInTheDocument());
    await user.click(within(sheet).getByRole("button", { name: "Add item" }));
    dialog = await screen.findByRole("dialog", { name: "Add item" });
    await user.keyboard(ctrlEnter);
    expect(requests("POST", ITEMS)).toHaveLength(0);
    await user.type(within(dialog).getByRole("textbox", { name: "Message" }), "When?");
    await user.keyboard(ctrlEnter);
    expect(await notifications().findByText("Item added")).toBeInTheDocument();

    await user.click(within(sheet).getByText("Where is my parcel?"));
    await screen.findByRole("dialog", { name: "Edit item" });
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Edit item" })).not.toBeInTheDocument());
    await user.click(within(sheet).getByText("Where is my parcel?"));
    dialog = await screen.findByRole("dialog", { name: "Edit item" });
    await user.clear(within(dialog).getByRole("textbox", { name: /^Prompt variables/ }));
    await user.type(within(dialog).getByRole("textbox", { name: /^Prompt variables/ }), "x");
    await user.keyboard(ctrlEnter);
    expect(requests("PATCH", ITEM)).toHaveLength(0);
    await user.clear(within(dialog).getByRole("textbox", { name: /^Prompt variables/ }));
    await user.keyboard(ctrlEnter);
    expect(await notifications().findByText("Item saved")).toBeInTheDocument();

    await user.click(within(sheet).getByRole("button", { name: "Upload" }));
    await screen.findByRole("dialog", { name: "Upload items" });
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Upload items" })).not.toBeInTheDocument());
    await user.click(within(sheet).getByRole("button", { name: "Upload" }));
    dialog = await screen.findByRole("dialog", { name: "Upload items" });
    const picker = dialog.querySelector('input[type="file"]') as HTMLInputElement;
    const opened = new Promise<void>((resolve) => picker.addEventListener("click", () => resolve(), { once: true }));
    await user.click(within(dialog).getByRole("button", { name: "Choose file" }));
    await opened;
    fireEvent.change(picker, { target: { files: [] } });
    await user.keyboard(ctrlEnter);
    expect(requests("POST", `${ITEMS}/upload`)).toHaveLength(0);
    await user.upload(picker, new File(['{"input":{"messages":[{"role":"user","content":"Hi"}]}}\n'], "items.jsonl"));
    await within(dialog).findByText("items.jsonl");
    await user.keyboard(ctrlEnter);
    await waitFor(() => expect(requests("POST", `${ITEMS}/upload`)).toHaveLength(1));
  });
});
