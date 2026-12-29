import { useState } from "react";
import { act, screen, waitFor } from "@testing-library/react";
import { useQuery } from "@tanstack/react-query";
import { describe, expect, it, onTestFinished, vi } from "vitest";
import { Button, Dialog } from "@logicplanes/kaeso-ui";
import { renderUi } from "~/test/render";
import { onPartMissing } from "./late";
import { onPress, Reach, useReach } from "./on-press";
import { onTab } from "./on-tab";

function Details({ open, onClose, name }: { open: boolean; onClose: () => void; name: string }) {
  return (
    <Dialog open={open} onOpenChange={(next) => !next && onClose()} title={name}>
      Everything about it
    </Dialog>
  );
}

/** Code that arrives, or fails to, when the test says so. */
function late() {
  const asked: { arrive: () => void; fail: () => void }[] = [];
  const load = vi.fn(
    () =>
      new Promise<typeof Details>((resolve, reject) => asked.push({ arrive: () => resolve(Details), fail: () => reject(new TypeError("Failed to fetch")) })),
  );
  const answer = (how: "arrive" | "fail") => act(async () => asked.shift()?.[how]());
  return { load, answer };
}

function page(load: () => Promise<typeof Details>) {
  const Part = onPress(
    load,
    (Loaded) => Loaded,
    () => <p>On its way</p>,
  );
  return function Page() {
    const [open, setOpen] = useState(false);
    return (
      <>
        <Reach opens={[Part]}>
          <Button loading={Part.useWaiting()} onClick={() => setOpen(true)}>
            Show key
          </Button>
        </Reach>
        <Part open={open} onClose={() => setOpen(false)} name="checkout-web" />
      </>
    );
  };
}
const button = () => screen.getByRole("button", { name: "Show key" });

describe("a part whose code comes with the first press", () => {
  it("isn't fetched with the page, but once a pointer is on what opens it, and is there with the press", async () => {
    const { load, answer } = late();
    const Page = page(load);
    const { user } = await renderUi(<Page />);
    expect(load).not.toHaveBeenCalled();
    await user.hover(button());
    expect(load).toHaveBeenCalledTimes(1);
    await answer("arrive");
    await user.click(button());
    expect(screen.getByRole("dialog", { name: "checkout-web" })).toBeInTheDocument();
    expect(load).toHaveBeenCalledTimes(1);
  });

  it("is fetched when the keyboard reaches what opens it, too", async () => {
    const { load } = late();
    const Page = page(load);
    const { user } = await renderUi(<Page />);
    await user.tab();
    expect(button()).toHaveFocus();
    expect(load).toHaveBeenCalledTimes(1);
  });

  it("is fetched quietly once the page has nothing left to load, not beside the page's own answers", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    onTestFinished(() => void vi.useRealTimers());
    const { load } = late();
    const Page = page(load);
    let arrive = () => {};
    const Rows = () => <p>{useQuery({ queryKey: ["rows"], queryFn: () => new Promise<string>((resolve) => (arrive = () => resolve("Rows"))) }).data ?? "…"}</p>;
    await renderUi(
      <>
        <Page />
        <Rows />
      </>,
    );
    await act(() => vi.advanceTimersByTimeAsync(3000));
    expect(load).not.toHaveBeenCalled();
    await act(async () => arrive());
    await act(() => vi.advanceTimersByTimeAsync(400));
    expect(load).not.toHaveBeenCalled();
    await act(() => vi.advanceTimersByTimeAsync(200));
    expect(load).toHaveBeenCalledTimes(1);
  });

  it("waits for the pointer, the finger or the focus on a device that saves data", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    Object.defineProperty(navigator, "connection", { configurable: true, value: { saveData: true } });
    onTestFinished(() => {
      vi.useRealTimers();
      Reflect.deleteProperty(navigator, "connection");
    });
    const { load } = late();
    const Page = page(load);
    const { user } = await renderUi(<Page />);
    await act(() => vi.advanceTimersByTimeAsync(3000));
    expect(load).not.toHaveBeenCalled();
    await user.hover(button());
    expect(load).toHaveBeenCalledTimes(1);
  });

  it("answers a press that is faster than its code: something stands there and the button waits", async () => {
    const { load, answer } = late();
    const Page = page(load);
    const { user } = await renderUi(<Page />);
    await user.click(button());
    expect(screen.getByText("On its way")).toBeInTheDocument();
    expect(button()).toHaveAttribute("aria-busy", "true");
    await answer("arrive");
    expect(screen.getByRole("dialog", { name: "checkout-web" })).toBeInTheDocument();
    expect(screen.queryByText("On its way")).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Show key", hidden: true })).not.toHaveAttribute("aria-busy");
  });

  it("says when its code can't be fetched, the next press tries again, and what was said goes once it is there", async () => {
    const said = vi.fn();
    const unsaid = vi.fn();
    onPartMissing(said, unsaid);
    onTestFinished(() =>
      onPartMissing(
        () => undefined,
        () => undefined,
      ),
    );
    const { load, answer } = late();
    const Page = page(load);
    const { user } = await renderUi(<Page />);
    await user.click(button());
    await answer("fail");
    expect(said).toHaveBeenCalledTimes(1);
    expect(screen.queryByText("On its way")).not.toBeInTheDocument();
    await user.click(button());
    expect(load).toHaveBeenCalledTimes(2);
    expect(unsaid).not.toHaveBeenCalled();
    await answer("arrive");
    expect(screen.getByRole("dialog", { name: "checkout-web" })).toBeInTheDocument();
    expect(unsaid).toHaveBeenCalledTimes(1);
  });

  it("gives the focus back to the button when it closes, also when its code came after the press", async () => {
    const { load, answer } = late();
    const Page = page(load);
    const { user } = await renderUi(<Page />);
    await user.click(button());
    await answer("arrive");
    expect(screen.getByRole("dialog", { name: "checkout-web" })).toBeInTheDocument();
    await user.keyboard("{Escape}");
    await waitFor(() => expect(button()).toHaveFocus());
  });

  it("stays quiet when only the early fetch failed", async () => {
    const said = vi.fn();
    onPartMissing(said, () => undefined);
    onTestFinished(() =>
      onPartMissing(
        () => undefined,
        () => undefined,
      ),
    );
    const { load, answer } = late();
    const Page = page(load);
    const { user } = await renderUi(<Page />);
    await user.hover(button());
    await answer("fail");
    expect(said).not.toHaveBeenCalled();
    await user.click(button());
    expect(load).toHaveBeenCalledTimes(2);
  });
});

describe("a button that gets the props itself", () => {
  const action = (load: () => Promise<typeof Details>) => onPress(load, (Loaded) => Loaded);

  it("fetches once, whether it is drawn whole, as its icon or in the phone's bar", async () => {
    const { load } = late();
    const Part = action(load);
    function Page() {
      const button = <Button {...useReach([Part])}>Show key</Button>;
      const [small, setSmall] = useState(false);
      return (
        <>
          {small ? <header>{button}</header> : <main>{button}</main>}
          <Button onClick={() => setSmall(true)}>Turn the phone</Button>
        </>
      );
    }
    const { user } = await renderUi(<Page />);
    await user.hover(button());
    await user.click(screen.getByRole("button", { name: "Turn the phone" }));
    await user.hover(button());
    act(() => button().focus());
    expect(load).toHaveBeenCalledTimes(1);
  });

  it("fetches quietly what the button opens on the tab a person changed to, too", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    onTestFinished(() => void vi.useRealTimers());
    const [members, groups] = [late(), late()];
    const parts = [action(members.load), action(groups.load)] as const;
    function Page() {
      const [tab, setTab] = useState<0 | 1>(0);
      return (
        <>
          <Button {...useReach([parts[tab]])}>Show key</Button>
          <Button onClick={() => setTab(1)}>Groups</Button>
        </>
      );
    }
    await renderUi(<Page />);
    await act(() => vi.advanceTimersByTimeAsync(1000));
    expect([members.load.mock.calls.length, groups.load.mock.calls.length]).toEqual([1, 0]);
    act(() => screen.getByRole("button", { name: "Groups" }).click());
    await act(() => vi.advanceTimersByTimeAsync(1000));
    expect([members.load.mock.calls.length, groups.load.mock.calls.length]).toEqual([1, 1]);
  });
});

describe("a tab whose code comes when it is chosen", () => {
  const Prices = ({ of }: { of: string }) => <p>Prices of {of}</p>;

  it("shows a list's bars meanwhile", async () => {
    let arrive = () => {};
    const Tab = onTab(
      () => new Promise<typeof Prices>((resolve) => (arrive = () => resolve(Prices))),
      (Loaded) => Loaded,
    );
    await renderUi(<Tab of="the project" />);
    expect(screen.getByRole("grid", { name: "Loading" })).toBeInTheDocument();
    await act(async () => arrive());
    expect(screen.getByText("Prices of the project")).toBeInTheDocument();
  });

  it("offers to reload when it can't be fetched, and asks again when it is chosen again", async () => {
    const answers = [() => Promise.reject(new TypeError("Failed to fetch")), () => Promise.resolve(Prices)];
    const Tab = onTab(
      () => answers.shift()?.() ?? Promise.reject(new Error("asked too often")),
      (Loaded) => Loaded,
    );
    const { unmount } = await renderUi(<Tab of="the project" />);
    expect(await screen.findByText("Part of the console couldn't load")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Reload" })).toBeInTheDocument();
    unmount();
    await renderUi(<Tab of="the project" />);
    expect(await screen.findByText("Prices of the project")).toBeInTheDocument();
  });

  it("comes with another try, without leaving the tab", async () => {
    const answers = [() => Promise.reject(new TypeError("Failed to fetch")), () => Promise.resolve(Prices)];
    const Tab = onTab(
      () => answers.shift()?.() ?? Promise.reject(new Error("asked too often")),
      (Loaded) => Loaded,
    );
    const { user } = await renderUi(<Tab of="the project" />);
    await user.click(await screen.findByRole("button", { name: "Try again" }));
    expect(await screen.findByText("Prices of the project")).toBeInTheDocument();
    expect(screen.queryByText("Part of the console couldn't load")).not.toBeInTheDocument();
  });

  it("is there at once when its code came before", async () => {
    const Tab = onTab(
      () => Promise.resolve(Prices),
      (Loaded) => Loaded,
    );
    await Tab.preload();
    await renderUi(<Tab of="the project" />);
    expect(screen.queryByRole("grid", { name: "Loading" })).not.toBeInTheDocument();
    expect(screen.getByText("Prices of the project")).toBeInTheDocument();
  });
});
