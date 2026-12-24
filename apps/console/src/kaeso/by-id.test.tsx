import { act, render, screen, waitFor } from "@testing-library/react";
import { QueryClientProvider } from "@tanstack/react-query";
import { expect, it } from "vitest";
import { keyByIdQuery } from "~/api/queries/by-id";
import { queryClient } from "~/query";
import { ORG, PROJECT } from "~/test/fixtures";
import { apiKey } from "~/test/fixtures/project";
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

it("asks for at most 100 at a time", async () => {
  on("GET", KEYS, answers);
  const ids = Array.from({ length: 230 }, (_, i) => `key_${i}`);
  show(<Names ids={ids} />);
  expect(await screen.findByText("key_229: name of key_229")).toBeInTheDocument();
  expect(requests("GET", KEYS).map((r) => r.query.get("ids")?.split(",").length)).toEqual([100, 100, 30]);
});

it("gives up on a name that can't be asked for, and asks nothing without the right", async () => {
  on("GET", KEYS, apiError(500, "internal", "The gateway failed."));
  const { unmount } = show(<Names ids={["key_1"]} />);
  await waitFor(() => expect(screen.getByText("key_1: nobody")).toBeInTheDocument());
  unmount();
  show(<Names ids={["key_2"]} enabled={false} />);
  expect(screen.getByText("key_2: nobody")).toBeInTheDocument();
  await act(() => new Promise((resolve) => setTimeout(resolve, 20)));
  expect(requests("GET", KEYS)).toHaveLength(1);
});

it("loads names no row has drawn, as a download needs them", async () => {
  on("GET", KEYS, answers);
  let load: ReturnType<typeof useById<{ name: string }>>["load"] | undefined;
  show(<Names ids={[]} tell={(l) => (load = l as typeof load)} />);
  const find = await load?.(["key_1", "key_gone"]);
  expect([find?.("key_1")?.name, find?.("key_gone")]).toEqual(["name of key_1", null]);
});
