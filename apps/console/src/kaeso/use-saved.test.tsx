import { act, render, screen, waitFor } from "@testing-library/react";
import { QueryClient, QueryClientProvider, useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { expect, it, vi } from "vitest";
import { useSaved } from "./use-saved";

// React says so in the console when a component is told to draw again from within another one's drawing.
it("keeps what was saved until the page has read it, and isn't disturbed by what appears in that moment", async () => {
  const said = vi.spyOn(console, "error").mockImplementation(() => undefined);
  const client = new QueryClient();
  let answer = (_mode: string) => {};
  function Setting() {
    const { data } = useQuery({
      queryKey: ["mode"],
      queryFn: () => new Promise<string>((resolve) => (answer = resolve)),
      initialData: "automatic",
      staleTime: Infinity,
    });
    const { asked, choose } = useSaved(data, () => Promise.resolve(void client.invalidateQueries({ queryKey: ["mode"] })));
    return <button onClick={() => choose("manual")}>{asked ? asked.value : data}</button>;
  }
  const Beside = () => <p>{useQuery({ queryKey: ["beside"], queryFn: () => "Beside" }).data}</p>;
  let open = () => {};
  function Page() {
    const [beside, setBeside] = useState(false);
    open = () => setBeside(true);
    return (
      <QueryClientProvider client={client}>
        {beside && <Beside />}
        <Setting />
      </QueryClientProvider>
    );
  }
  render(<Page />);
  await act(async () => screen.getByRole("button").click());
  expect(screen.getByRole("button")).toHaveTextContent("manual");
  // In the moment the page's data is in: the setting waits to be drawn again, and what is new is drawn before it.
  client.getQueryCache().subscribe((event) => {
    if (event.type === "updated" && event.action.type === "success" && event.query.queryKey[0] === "mode") open();
  });
  await act(async () => answer("by the window"));
  expect(await screen.findByText("Beside")).toBeInTheDocument();
  await waitFor(() => expect(screen.getByRole("button")).toHaveTextContent("by the window"));
  expect(said).not.toHaveBeenCalled();
});
