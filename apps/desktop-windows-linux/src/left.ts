import { useEffect, useRef, useState } from "react";
import type { TextKey } from "./text";
import type { Amount } from "./types";

const WINDOW = 20_000;
const LEAST = 3_000;
const STEADY = 6_000;
const DRIFT = 0.4;

export type Left = { key: TextKey; values?: { minutes: number } };

export function words(seconds: number): Left {
  if (seconds < 60) return { key: "left.seconds" };
  if (seconds < 90) return { key: "left.minute" };
  if (seconds > 3600) return { key: "left.hour" };
  return { key: "left.minutes", values: { minutes: Math.round(seconds / 60) } };
}

// How long a download still takes, from its speed over the last 20 seconds. It says so only once the answer has held for six
// seconds, only ever counts down, and falls silent when the speed changes too much to know.
export class Estimate {
  private samples: { at: number; done: number }[] = [];
  private last: { at: number; seconds: number } | undefined;
  private since = 0;
  private shown: number | undefined;

  feed(at: number, done: number, total: number): Left | undefined {
    if (done < (this.samples.at(-1)?.done ?? 0)) this.reset();
    this.samples.push({ at, done });
    while (this.samples.length > 2 && at - (this.samples[1]?.at ?? at) >= WINDOW) this.samples.shift();
    const first = this.samples[0];
    if (!first || at - first.at < LEAST || done <= first.done || done >= total) {
      this.forget();
      return undefined;
    }
    const seconds = ((total - done) / (done - first.done)) * ((at - first.at) / 1000);
    const expected = this.last && this.last.seconds - (at - this.last.at) / 1000;
    if (expected === undefined || Math.abs(seconds - expected) > Math.max(DRIFT * expected, 5)) {
      this.since = at;
      this.shown = undefined;
    }
    this.last = { at, seconds };
    if (at - this.since < STEADY) return undefined;
    this.shown = Math.min(this.shown ?? seconds, seconds);
    return words(this.shown);
  }

  private forget() {
    this.last = undefined;
    this.shown = undefined;
  }

  private reset() {
    this.samples = [];
    this.forget();
  }
}

// `now` moves on while nothing is heard, so a download that hangs stops promising an end.
export function useLeft(amount: Amount | null): Left | undefined {
  const estimate = useRef<Estimate>(undefined);
  const latest = useRef(amount);
  const [left, setLeft] = useState<Left>();
  latest.current = amount;
  const measured = amount?.unit === "bytes" && amount.total !== null;

  useEffect(() => {
    if (!measured) return;
    estimate.current = new Estimate();
    const timer = setInterval(() => {
      const { done, total } = latest.current ?? {};
      if (done === undefined || total === undefined || total === null) return;
      setLeft(estimate.current?.feed(Date.now(), done, total));
    }, 1000);
    return () => {
      clearInterval(timer);
      setLeft(undefined);
    };
  }, [measured]);

  return left;
}
