import { describe, expect, it } from "vitest";
import type { NoteView } from "./bindings/NoteView";
import type { RunResultView } from "./bindings/RunResultView";
import type { ScoreView } from "./bindings/ScoreView";
import {
  bandRows,
  beatWord,
  counts,
  lowMeasures,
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
  end_quarters: qv(12),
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

describe("誤りの割合が大きい小節（REQ-050、RP-05）", () => {
  const items = reviewItems(score, result, { ns: 4e9 }, { num: 60, den: 1 });
  const all = { from: 0, to: 12 };

  it("2 回弾く小節は回を合わせ、余分な音を足す。タイミングだけの誤りは数えない", () => {
    expect(lowMeasures(score, result, items, all)).toEqual([
      { measureIndex: 1, errors: 3, notes: 2 },
    ]);
  });

  it("遅くて短い音は、音の長さの誤りとして 1 回だけ数える", () => {
    const r = {
      ...result,
      notes: [note(0, { timing: "late", duration: "short" })],
      extras: [],
    };
    const its = reviewItems(score, r, { ns: 4e9 }, { num: 60, den: 1 });
    expect(its[0].kind).toBe("late");
    expect(lowMeasures(score, r, its, all)).toEqual([
      { measureIndex: 0, errors: 1, notes: 1 },
    ]);
  });

  it("弾いた小節の外の余分な音は数えない。誤りがなければ空", () => {
    const r = { ...result, notes: [note(1, {})] };
    const its = reviewItems(score, r, { ns: 4e9 }, { num: 60, den: 1 });
    expect(its.map((i) => i.kind)).toEqual(["extra"]);
    // 余分な音は位置 9.5。範囲が 2 小節目の 1 回目（4〜8）のとき、曲がその前に終わるとき、後から始まるとき
    expect(lowMeasures(score, r, its, { from: 4, to: 8 })).toEqual([]);
    expect(lowMeasures(score, r, its, { from: 0, to: 9.5 })).toEqual([]);
    expect(lowMeasures(score, r, its, { from: 10, to: 12 })).toEqual([]);
  });

  it("割合、誤りの数、楽譜の順に並べ、5 つまで。音のない小節は 0 音のまま、1 音とみなして並べる", () => {
    // 小節ごとの（誤り、音の数）：1〜7 小節目。3 小節目は余分な音だけ
    const plan = [
      [1, 4],
      [2, 4],
      [1, 0],
      [1, 2],
      [0, 3],
      [2, 4],
      [1, 5],
    ];
    const s: ScoreView = {
      ...score,
      written: plan.map((_, m) => ({
        ...score.written[0],
        id: `m${m}`,
        measure_index: m,
      })),
      notes: plan.flatMap(([, n], m) =>
        Array.from({ length: n }, () => ({
          ...score.notes[0],
          written: [{ id: `m${m}`, pass: 1 }],
        })),
      ),
      measures: plan.map((_, m) => ({
        measure_index: m,
        pass: 1,
        start_quarters: qv(4 * m),
      })),
    };
    let ref = 0;
    const notes = plan.flatMap(([e, n]) =>
      Array.from({ length: n }, (_, i) =>
        note(ref++, i < e ? { pitch: "missed" as const } : {}),
      ),
    );
    // 位置 9（3 小節目）に余分な音
    const r = {
      ...result,
      notes,
      extras: [{ note: 64, on: { ns: 13e9 }, off: { ns: 14e9 } }],
    };
    const its = reviewItems(s, r, { ns: 4e9 }, { num: 60, den: 1 });
    expect(
      lowMeasures(s, r, its, { from: 0, to: 28 }).map((l) => [
        l.measureIndex + 1,
        l.errors,
        l.notes,
      ]),
    ).toEqual([
      [3, 1, 0],
      [2, 2, 4],
      [6, 2, 4],
      [4, 1, 2],
      [1, 1, 4],
    ]);
  });
});
