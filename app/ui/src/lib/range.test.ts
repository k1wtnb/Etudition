import { describe, expect, it } from "vitest";
import type { ScoreView } from "./bindings/ScoreView";
import { normalizeRange, rangeVisits } from "./range";

/** 弾く順番（小節の番号。1 始まり）から、4/4 の楽譜を作る。`rests` の小節には音がない。 */
function scoreOf(order: number[], rests: number[] = []): ScoreView {
  const seen = new Map<number, number>();
  const measures = order.map((n, i) => {
    const pass = (seen.get(n) ?? 0) + 1;
    seen.set(n, pass);
    return {
      measure_index: n - 1,
      pass,
      start_quarters: { num: 4 * i, den: 1 },
    };
  });
  return {
    xml: "",
    written: [],
    notes: measures
      .filter((m) => !rests.includes(m.measure_index + 1))
      .map((m, i) => ({
        ref_index: i,
        start_quarters: m.start_quarters,
        pitch: 60,
        is_grace: false,
        written: [],
      })),
    beat: { num: 1, den: 1 },
    marked_tempo: null,
    measures,
    end_quarters: { num: 4 * order.length, den: 1 },
    measure_count: Math.max(...order),
  };
}

const span = (from: number, to: number) => ({ from: from - 1, to: to - 1 });
const seq = (a: number, b: number) =>
  Array.from({ length: b - a + 1 }, (_, i) => a + i);

describe("範囲から弾く小節の列を決める（REQ-051、RP-01）", () => {
  it("繰り返しの中の範囲は、早い回を 1 回だけ弾く（No.38 の 9〜12）", () => {
    const s = scoreOf([...seq(1, 16), ...seq(9, 16)]);
    expect(rangeVisits(s, span(9, 12))).toEqual({ from: 8, to: 11 });
  });

  it("繰り返しを丸ごと含む範囲は、楽譜どおり 2 回弾く", () => {
    const s = scoreOf([1, 2, 3, 4, 5, 6, 3, 4, 5, 6, 7, 8]);
    expect(rangeVisits(s, span(2, 7))).toEqual({ from: 1, to: 10 });
  });

  it("1番かっこを飛ばす進行は、範囲の外を通らないので選べる", () => {
    const s = scoreOf([1, 2, 3, 1, 2, 4]);
    expect(rangeVisits(s, span(2, 4))).toEqual({ from: 4, to: 5 });
  });

  it("1番かっこから2番かっこまでは、範囲の外へ戻るので選べない", () => {
    const s = scoreOf([1, 2, 3, 1, 2, 4]);
    expect(rangeVisits(s, span(3, 4))).toBe("outside");
  });

  it("1 小節だけでも選べる。音のない範囲は選べない", () => {
    const s = scoreOf([1, 2, 3], [2]);
    expect(rangeVisits(s, span(3, 3))).toEqual({ from: 2, to: 2 });
    expect(rangeVisits(s, span(2, 2))).toBe("empty");
    expect(rangeVisits(s, span(1, 2))).toEqual({ from: 0, to: 1 });
  });
});

describe("選んだ番号を収める", () => {
  it("全部の小節は全曲（null）。外の番号と逆順は収める（RP-04）", () => {
    expect(normalizeRange(span(1, 16), 16)).toBeNull();
    expect(normalizeRange(span(0, 99), 16)).toBeNull();
    expect(normalizeRange(span(9, 12), 16)).toEqual(span(9, 12));
    expect(normalizeRange(span(9, 5), 16)).toEqual(span(9, 9));
  });
});
