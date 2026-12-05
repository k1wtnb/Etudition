import { describe, expect, it } from "vitest";
import type { NoteView } from "./bindings/NoteView";
import type { RunResultView } from "./bindings/RunResultView";
import type { ScoreView } from "./bindings/ScoreView";
import {
  bandRows,
  beatWord,
  counts,
  placeWord,
  readoutAt,
  reviewItems,
  shiftOf,
  stopPlace,
  stopVisit,
  visitAt,
} from "./review";

const qv = (num: number, den = 1) => ({ num, den });

// 4/4 の2小節。2小節目は2回弾く（展開：1, 2, 2）。音は小節ごとに頭の1つ。
const score: ScoreView = {
  xml: "",
  written: [
    {
      id: "a",
      measure_index: 0,
      voice: "1",
      staff: 1,
      pitch: 60,
      offset_quarters: qv(0),
      is_grace: false,
    },
    {
      id: "b",
      measure_index: 1,
      voice: "1",
      staff: 2,
      pitch: 48,
      offset_quarters: qv(1),
      is_grace: false,
    },
  ],
  notes: [
    {
      ref_index: 0,
      start_quarters: qv(0),
      pitch: 60,
      is_grace: false,
      written: [{ id: "a", pass: 1 }],
    },
    {
      ref_index: 1,
      start_quarters: qv(5),
      pitch: 48,
      is_grace: false,
      written: [{ id: "b", pass: 1 }],
    },
    {
      ref_index: 2,
      start_quarters: qv(9),
      pitch: 48,
      is_grace: false,
      written: [{ id: "b", pass: 2 }],
    },
  ],
  beat: qv(1),
  marked_tempo: null,
  measures: [
    { measure_index: 0, pass: 1, start_quarters: qv(0) },
    { measure_index: 1, pass: 1, start_quarters: qv(4) },
    { measure_index: 1, pass: 2, start_quarters: qv(8) },
  ],
  measure_count: 2,
};

const note = (ref_index: number, over: Partial<NoteView>): NoteView => ({
  ref_index,
  is_grace: false,
  pitch: "correct",
  played: { note: 60, on: { ns: 0 }, off: { ns: 1 } },
  timing: "within",
  delta: { ns: 0 },
  duration: "within",
  ...over,
});

const result: RunResultView = {
  rules_version: "v1",
  end: "normal",
  end_at: { ns: 0 },
  notes: [
    note(0, { timing: "late", delta: { ns: 210_000_000 } }),
    note(1, {
      pitch: "wrong_pitch",
      played: { note: 50, on: { ns: 0 }, off: { ns: 1 } },
    }),
    note(2, { duration: "short" }),
  ],
  // ♩＝60 で原点 4 秒：受けた時刻 13.5 秒は位置 9.5（2小節目の2回目、頭から 1.5）
  extras: [{ note: 64, on: { ns: 13_500_000_000 }, off: { ns: 14e9 } }],
  items: null,
  passed: null,
  stopped_at: null,
};

describe("振り返りの一覧（仕様書 9 章、計画 2-1）", () => {
  const items = reviewItems(score, result, { ns: 4e9 }, { num: 60, den: 1 });

  it("誤りのある音符と余分な音を、曲の中の位置の順に並べる", () => {
    expect(items.map((i) => [i.kind, i.measureIndex, i.pass])).toEqual([
      ["late", 0, 1],
      ["wrong", 1, 1],
      ["length", 1, 2],
      ["extra", 1, 2],
    ]);
    expect(counts(items)).toEqual({ wrong: 3, extra: 1 });
  });

  it("余分な音は、受けた時刻から小節と回と位置を決める（譜表は分からない）", () => {
    const x = items[3];
    expect(x.offset).toBeCloseTo(1.5);
    expect(x.staff).toBeNull();
    expect(x.played).toBe(64);
  });

  it("音違いは、お手本と弾いた音を持つ。長さは向きを持つ", () => {
    expect(items[1].expected).toBe(48);
    expect(items[1].played).toBe(50);
    expect(items[2].length).toBe("short");
  });

  it("回の始まりが分からなければ、余分な音は並べない", () => {
    expect(reviewItems(score, result, null, null)).toHaveLength(3);
  });

  it("場所の語は、小節・拍・段・回の順", () => {
    expect(placeWord(items[1], 1, 2, true)).toBe(
      "2 小節目・2 拍目・下段・1 回目",
    );
    expect(placeWord(items[0], 1, 1, false)).toBe("1 小節目・1 拍目");
    expect(beatWord(1.5, 1)).toBe("2 拍目の後");
    expect(beatWord(3, 1.5)).toBe("3 拍目");
  });

  it("ずれの量を拍と ms に直す（♩＝80 で 210 ms は 0.28 拍）", () => {
    expect(shiftOf(210e6, { num: 80, den: 1 }, 1)).toEqual({
      beats: 0.28,
      text: "0.28 拍遅い",
      ms: 210,
    });
    expect(shiftOf(-180e6, { num: 80, den: 1 }, 1).text).toBe("0.24 拍早い");
  });
});

describe("位置の帯と今の位置", () => {
  it("回ごとの行に、その回に弾く小節と誤りを並べる", () => {
    const items = reviewItems(score, result, { ns: 4e9 }, { num: 60, den: 1 });
    const rows = bandRows(score.measures, items);
    expect(
      rows.map((r) => [r.pass, r.cells.map((c) => c.measureIndex)]),
    ).toEqual([
      [1, [0, 1]],
      [2, [1]],
    ]);
    expect(rows[1].cells[0].kinds).toEqual(["length", "extra"]);
    expect(rows.flatMap((r) => r.cells.map((c) => c.visit))).toEqual([0, 1, 2]);
  });

  it("位置から、今の小節・回・拍を求める（最後の小節は曲の終わりまで）", () => {
    expect(readoutAt(score.measures, 9.2, 1, 12)).toEqual({
      measureIndex: 1,
      pass: 2,
      beat: 2,
      beats: 4,
    });
    expect(readoutAt(score.measures, -1, 1, 12)).toBeNull();
    expect(visitAt(score.measures, 4)?.pass).toBe(1);
  });

  it("止まった位置の小節と回", () => {
    expect(stopPlace(score, 2)).toEqual({
      measureIndex: 1,
      pass: 2,
      offset: 1,
    });
    expect(stopPlace(score, null)).toBeNull();
  });

  it("ここから始める：止まった小節の、その回の番号（最初の小節は 0、不明は null）", () => {
    expect(stopVisit(score, 2)).toBe(2);
    expect(stopVisit(score, 1)).toBe(1);
    expect(stopVisit(score, 0)).toBe(0);
    expect(stopVisit(score, null)).toBeNull();
  });
});
