import { QueryClient, QueryClientProvider, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";
import { SavedSelect } from "./saved-select";

const options = [
  { value: "now", label: "Now" },
  { value: "daily", label: "Daily" },
];

function setUp() {
  const server = { value: "now", read: () => Promise.resolve(server.value) };
  const answers: { save: (ok: boolean) => void }[] = [];
  const save = vi.fn(
    (value: string) =>
      new Promise<void>((resolve, reject) =>
        answers.push({
          save: (ok) => {
            if (!ok) return reject(new Error("refused"));
            server.value = value;
            resolve();
          },
        }),
      ),
  );
  function Row() {
    const client = useQueryClient();
    const { data } = useQuery({ queryKey: ["alerts"], queryFn: () => server.read(), initialData: "now", staleTime: Infinity });
    const change = useMutation({ mutationFn: save, onSuccess: () => void client.invalidateQueries({ queryKey: ["alerts"] }) });
    return <SavedSelect aria-label="Alerts" options={options} value={data} save={(v) => change.mutateAsync(v)} />;
  }
  render(
    <QueryClientProvider client={new QueryClient()}>
      <Row />
    </QueryClientProvider>,
  );
  const field = () => screen.getByRole("combobox", { name: "Alerts" });
  const choose = async (name: string) => {
    await userEvent.click(field());
    await userEvent.click(await screen.findByRole("option", { name }));
  };
  return { server, save, answers, field, choose };
}

it("shows the choice at once and keeps the focus while it is saved and until the page has read it again", async () => {
  const { server, answers, field, choose } = setUp();
  let read!: (value: string) => void;
  await choose("Daily");
  expect(field()).toHaveTextContent("Daily");
  expect(field()).toHaveAttribute("aria-busy", "true");
  await waitFor(() => expect(field()).toHaveFocus());
  server.read = () => new Promise((resolve) => (read = resolve));
  await act(async () => answers[0]?.save(true));
  expect(field()).not.toHaveAttribute("aria-busy");
  expect(field()).toHaveTextContent("Daily");
  await act(async () => read("daily"));
  expect(field()).toHaveTextContent("Daily");
  expect(field()).toHaveFocus();
});

it("goes back when the change is refused, and saves nothing when the same is chosen again", async () => {
  const { save, answers, field, choose } = setUp();
  await choose("Now");
  expect(save).not.toHaveBeenCalled();
  await choose("Daily");
  await act(async () => answers[0]?.save(false));
  expect(field()).toHaveTextContent("Now");
  expect(field()).not.toHaveAttribute("aria-busy");
  await waitFor(() => expect(field()).toHaveFocus());
});
