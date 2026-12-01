import { act, renderHook } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { rememberInstanceZone, useInstanceZone } from "./instance-zone";

const answer = (headers: Record<string, string>) =>
  rememberInstanceZone.onResponse?.({ response: new Response(null, { headers }) } as Parameters<NonNullable<typeof rememberInstanceZone.onResponse>>[0]);

describe("the instance's time zone", () => {
  it("is learned from the gateway's answers and told to whoever shows it", () => {
    const { result } = renderHook(() => useInstanceZone());
    expect(result.current).toBeNull();
    act(() => void answer({}));
    expect(result.current).toBeNull();
    act(() => void answer({ "kaeso-time-zone": "Europe/Berlin" }));
    expect(result.current).toBe("Europe/Berlin");
    act(() => void answer({ "kaeso-time-zone": "Europe/Berlin" }));
    act(() => void answer({ "kaeso-time-zone": "Asia/Tokyo" }));
    expect(result.current).toBe("Asia/Tokyo");
  });
});
