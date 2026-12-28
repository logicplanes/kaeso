import { useState } from "react";
import { act, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import type { UpdateJobView } from "~/api/generated/types";
import { updateJob } from "~/test/fixtures/instance-account";
import { renderUi } from "~/test/render";
import { UpdateSteps } from "./update-steps";

beforeEach(() => vi.useFakeTimers({ now: new Date("2026-10-15T12:00:09Z"), shouldAdvanceTime: true }));
afterEach(() => vi.useRealTimers());

const running = () => screen.getAllByRole("listitem").find((step) => step.getAttribute("aria-current") === "step");

it("counts the first step from the update's start, a later one from when it came, and starts anew with another update", async () => {
  let next: (job: UpdateJobView) => void = () => {};
  function Followed() {
    const [job, setJob] = useState(updateJob({ started_at: "2026-10-15T12:00:00Z" }));
    next = setJob;
    return <UpdateSteps job={job} />;
  }
  await renderUi(<Followed />);
  expect(running()).toHaveTextContent(/^Check the signaturesIn progress9 s$/);
  act(() => void vi.advanceTimersByTime(3_000));
  act(() => next(updateJob({ started_at: "2026-10-15T12:00:00Z", step: "downloading" })));
  expect(running()).toHaveTextContent(/^Download the imagesIn progress1 s$/);
  act(() => next(updateJob({ id: "upd_next", started_at: "2026-10-15T12:00:02Z" })));
  expect(running()).toHaveTextContent(/^Check the signaturesIn progress10 s$/);
  act(() => next(updateJob({ id: "upd_third", step: "migrating" })));
  expect(running(), "it ran before this page saw it").toHaveTextContent(/^Migrate the databaseIn progress$/);
});

it("claims no step for one that a newer updater names and this console doesn't know", async () => {
  await renderUi(<UpdateSteps job={updateJob({ step: "warming" })} />);
  expect(running()).toBeUndefined();
  expect(within(screen.getByRole("list", { name: "Steps" })).getAllByText("Waiting")).toHaveLength(5);
  expect(screen.getByRole("status")).toBeEmptyDOMElement();
});
