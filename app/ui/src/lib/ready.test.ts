import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { READY_SECONDS, ReadyTimer } from "./ready";

describe("構える間（UI-07）", () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());

  it("5 秒を数えてから、1 回だけ始める", () => {
    const ticks: number[] = [];
    const done = vi.fn();
    const t = new ReadyTimer(READY_SECONDS, (l) => ticks.push(l), done);
    t.start();
    vi.advanceTimersByTime(4999);
    expect(done).not.toHaveBeenCalled();
    vi.advanceTimersByTime(1);
    expect(done).toHaveBeenCalledTimes(1);
    expect(ticks).toEqual([5, 4, 3, 2, 1]);
    vi.advanceTimersByTime(10_000);
    expect(done).toHaveBeenCalledTimes(1);
    expect(t.running).toBe(false);
  });

  it("途中で取りやめると、期限まで進めても始めない", () => {
    const done = vi.fn();
    const t = new ReadyTimer(5, () => {}, done);
    t.start();
    vi.advanceTimersByTime(2000);
    t.cancel();
    vi.advanceTimersByTime(10_000);
    expect(done).not.toHaveBeenCalled();
  });

  it("数えている間の重ね押しは、数え直さず 1 回だけ始める", () => {
    const done = vi.fn();
    const t = new ReadyTimer(5, () => {}, done);
    t.start();
    vi.advanceTimersByTime(3000);
    t.start();
    vi.advanceTimersByTime(2000);
    expect(done).toHaveBeenCalledTimes(1);
  });
});
