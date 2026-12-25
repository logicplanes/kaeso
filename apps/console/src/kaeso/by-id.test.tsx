import { act, render, screen, waitFor } from "@testing-library/react";
import { QueryClientProvider } from "@tanstack/react-query";
import { Suspense, lazy } from "react";
import { expect, it, vi } from "vitest";
import { keyByIdQuery } from "~/api/queries/by-id";
import { queryClient } from "~/query";
import { ORG, PROJECT } from "~/test/fixtures";
import { apiKey } from "~/test/fixtures/project";
import { allKeysQuery } from "~/api/queries/keys";
import { apiError, on, page, requests } from "~/test/network";
import { useById } from "./by-id";

const KEYS = "orgs/:org/projects/:project/keys";

function Names({ ids, enabled = true, tell }: { ids: string[]; enabled?: boolean; tell?: (load: ReturnType<typeof useById>["load"]) => void }) {
  const { find, load } = useById((id) => keyByIdQuery(ORG, PROJECT, id), enabled);
  tell?.(load);
  return ids.map((id) => {
    const key = find(id);
    return <p key={id}>{`${id}: ${key === undefined ? "waits" : (key?.name ?? "nobody")}`}</p>;
  });
}

const show = (names: React.ReactNode) => render(<QueryClientProvider client={queryClient}>{names}</QueryClientProvider>);
const answers = ({ query }: { query: URLSearchParams }) =>
  page((query.get("ids") ?? "").split(",").flatMap((id) => (id === "key_gone" ? [] : [apiKey({ id, name: `name of ${id}` })])));

it("asks for all ids drawn at once in one request, and only for the new ones later", async () => {
  on("GET", KEYS, answers);
  const { rerender } = show([<Names key="a" ids={["key_1", "key_gone"]} />, <Names key="b" ids={["key_1", "key_2"]} />]);
  expect(screen.getAllByText("key_1: waits")).toHaveLength(2);
  expect(await screen.findByText("key_2: name of key_2")).toBeInTheDocument();
  expect(screen.getByText("key_gone: nobody")).toBeInTheDocument();
  const asked = () => requests("GET", KEYS).map((r) => r.query.get("ids"));
  expect(asked()).toEqual(["key_1,key_gone,key_2"]);
  rerender(
    <QueryClientProvider client={queryClient}>
      <Names key="a" ids={["key_1", "key_3"]} />
    </QueryClientProvider>,
  );
  expect(await screen.findByText("key_3: name of key_3")).toBeInTheDocument();
  expect(asked()).toEqual(["key_1,key_gone,key_2", "key_3"]);
});

it("asks once the page is there when React put its first render aside, and says nothing to a page that isn't", async () => {
  const said = vi.spyOn(console, "error").mockImplementation(() => undefined);
  on("GET", KEYS, answers);
  let arrive: ((module: { default: () => null }) => void) | undefined;
  const Neighbour = lazy(() => new Promise<{ default: () => null }>((resolve) => (arrive = resolve)));
  show(
    <Suspense fallback="loading">
      <Names ids={["key_1"]} />
      <Neighbour />
    </Suspense>,
  );
  await act(async () => {});
  expect(screen.getByText("loading")).toBeInTheDocument();
  expect(requests("GET", KEYS)).toHaveLength(0);
  await act(async () => arrive?.({ default: () => null }));
  expect(await screen.findByText("key_1: name of key_1")).toBeInTheDocument();
  expect(said).not.toHaveBeenCalled();
  said.mockRestore();
});

it("asks for at most 100 at a time", async () => {
  on("GET", KEYS, answers);
  const ids = Array.from({ length: 230 }, (_, i) => `key_${i}`);
  show(<Names ids={ids} />);
  expect(await screen.findByText("key_229: name of key_229")).toBeInTheDocument();
  expect(requests("GET", KEYS).map((r) => r.query.get("ids")?.split(",").length)).toEqual([100, 100, 30]);
});

it("gives up on a name that can't be asked for, and asks nothing without the right", async () => {
  on("GET", KEYS, apiError(403, "permission_denied", "You need the right `keys.all.view` in this project."));
  const { unmount } = show(<Names ids={["key_1"]} />);
  await waitFor(() => expect(screen.getByText("key_1: nobody")).toBeInTheDocument());
  unmount();
  show(<Names ids={["key_2"]} enabled={false} />);
  expect(screen.getByText("key_2: nobody")).toBeInTheDocument();
  await act(async () => {});
  expect(requests("GET", KEYS).filter((r) => r.query.get("ids") === "key_2")).toEqual([]);
});

it("loads names no row has drawn, as a download needs them", async () => {
  on("GET", KEYS, answers);
  let load: ReturnType<typeof useById<{ name: string }>>["load"] | undefined;
  show(<Names ids={[]} tell={(l) => (load = l as typeof load)} />);
  const find = await load?.(["key_1", "key_gone"]);
  expect([find?.("key_1")?.name, find?.("key_gone")]).toEqual(["name of key_1", null]);
});

const text = () => document.body.textContent;

it("asks again after an outage, all ids together", async () => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  let tries = 0;
  on("GET", KEYS, (r: { query: URLSearchParams }) => (++tries === 1 ? apiError(503, "unavailable", "Try again.") : answers(r)));
  show(<Names ids={["key_1", "key_2"]} />);
  await waitFor(() => expect(tries).toBe(1));
  await act(() => vi.advanceTimersByTimeAsync(5_000));
  await waitFor(() => expect(text()).toContain("key_2: name of key_2"));
  expect(requests("GET", KEYS).map((r) => r.query.get("ids"))).toEqual(["key_1,key_2", "key_1,key_2"]);
  vi.useRealTimers();
});

it("keeps the other names when one part can't be loaded, or one id is refused", async () => {
  const ids = Array.from({ length: 101 }, (_, i) => `key_${i}`);
  on("GET", KEYS, (r: { query: URLSearchParams }) =>
    r.query.get("ids") === "key_100"
      ? apiError(403, "permission_denied", "No.")
      : /key_7(,|$)/.test(r.query.get("ids") ?? "")
        ? apiError(400, "invalid_request", "Not an id.")
        : answers(r),
  );
  show(<Names ids={ids} />);
  await waitFor(() => expect(text()).toContain("key_99: name of key_99"));
  await waitFor(() => expect(text()).toContain("key_6: name of key_6"));
  expect(text()).toContain("key_7: nobody");
  expect(text()).toContain("key_100: nobody");
});

it("never asks for what isn't a key's id, such as a source in a filter", async () => {
  on("GET", KEYS, answers);
  show(<Names ids={["source:src_1", "key_1"]} />);
  expect(await screen.findByText("key_1: name of key_1")).toBeInTheDocument();
  expect(screen.getByText("source:src_1: nobody")).toBeInTheDocument();
  expect(requests("GET", KEYS).map((r) => r.query.get("ids"))).toEqual(["key_1"]);
});

it("takes names from a whole list the page has, and asks once that list is out of date", async () => {
  on("GET", KEYS, answers);
  const list = allKeysQuery(ORG, PROJECT);
  queryClient.setQueryData(list.queryKey, [apiKey({ id: "key_1", name: "from the list" })]);
  const first = show(<Names ids={["key_1", "key_2"]} />);
  expect(await screen.findByText("key_1: from the list")).toBeInTheDocument();
  expect(await screen.findByText("key_2: name of key_2")).toBeInTheDocument();
  expect(requests("GET", KEYS).map((r) => r.query.get("ids"))).toEqual(["key_2"]);
  first.unmount();
  await queryClient.invalidateQueries({ queryKey: ["orgs", ORG, "projects", PROJECT, "keys"] });
  show(<Names ids={["key_1"]} />);
  expect(await screen.findByText("key_1: name of key_1")).toBeInTheDocument();
});

it("knows the names an earlier page found from its first frame", async () => {
  on("GET", KEYS, answers);
  const first = show(<Names ids={["key_1"]} />);
  await screen.findByText("key_1: name of key_1");
  first.unmount();
  show(<Names ids={["key_1"]} />);
  expect(screen.getByText("key_1: name of key_1")).toBeInTheDocument();
});

it("waits a moment for a whole list the page is loading, and asks by itself when that list fails", async () => {
  const list = allKeysQuery(ORG, PROJECT);
  const ids = () => requests("GET", KEYS).flatMap((r) => r.query.get("ids") ?? []);
  let settle: (answer: unknown) => void = () => undefined;
  on("GET", KEYS, (r: { query: URLSearchParams }) => (r.query.has("ids") ? answers(r) : new Promise((resolve) => (settle = resolve))));
  const loading = queryClient.prefetchQuery(list);
  const first = show(<Names ids={["key_1"]} />);
  await act(async () => {});
  settle(page([apiKey({ id: "key_1", name: "from the list" })]));
  await loading;
  expect(await screen.findByText("key_1: from the list")).toBeInTheDocument();
  expect(ids()).toEqual([]);
  first.unmount();
  queryClient.clear();
  const failing = queryClient.prefetchQuery(list);
  show(<Names ids={["key_1"]} />);
  await act(async () => {});
  settle(apiError(403, "permission_denied", "No."));
  await failing;
  expect(await screen.findByText("key_1: name of key_1")).toBeInTheDocument();
  expect(ids()).toEqual(["key_1"]);
});

it("loads no names for a download without the right", async () => {
  let load: ReturnType<typeof useById>["load"] | undefined;
  show(<Names ids={[]} enabled={false} tell={(l) => (load = l)} />);
  expect((await load?.(["key_1"]))?.("key_1")).toBeNull();
  expect(requests("GET", KEYS)).toEqual([]);
});
