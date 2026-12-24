// 結果と振り返りの画面に出す、誤りの一覧と位置の帯（仕様書 9 章、計画 2-1）。純関数（DOM と OSMD に触らない）。
import type { MeasureVisitView } from "./bindings/MeasureVisitView";
import type { RunResultView } from "./bindings/RunResultView";
import type { ScoreView } from "./bindings/ScoreView";
import type { TempoView } from "./bindings/TempoView";
import type { UiTime } from "./bindings/UiTime";
import { finalMark } from "./outcome";
import { quartersAt } from "./present";
import { measureWord, passWord, type ReviewKind, WORD } from "./words";

const q = (v: { num: number; den: number }) => v.num / v.den;

/** 誤りの1つ（誤りのある音符、または余分な音）。 */
export type ReviewItem = {
  kind: ReviewKind;
  /** 展開した曲の中の位置（四分音符の数）。並べるのに使う。 */
  at: number;
  /** 元の小節の文書の中の順番。 */
  measureIndex: number;
  /** 何回目か。 */
  pass: number;
  /** 小節の頭からの位置（四分音符の数）。 */
  offset: number;
  /** 譜表（1 始まり）。余分な音は分からないので null。 */
  staff: number | null;
  /** お手本の何番目か（余分な音は null）。 */
  refIndex: number | null;
  /** お手本の音高。 */
  expected: number | null;
  /** 弾いた音高。 */
  played: number | null;
  /** 演奏 − お手本の時刻（ナノ秒。タイミングの誤りだけ）。 */
  deltaNs: number | null;
  /** 音の長さの誤りの向き。 */
  length: "short" | "long" | null;
};

/** 位置 at（展開した曲の四分音符の数）を含む小節（その小節の頭が at 以下の最後の小節）。 */
export function visitAt(
  measures: MeasureVisitView[],
  at: number,
): MeasureVisitView | null {
  let found: MeasureVisitView | null = null;
  for (const m of measures) {
    if (q(m.start_quarters) <= at + 1e-9) found = m;
    else break;
  }
  return found ?? measures[0] ?? null;
}

/**
 * 結果から誤りの一覧を作る（曲の中の位置の順）。お手本の音は演奏後の判定の最初の誤り（finalMark）で1つ、
 * 余分な音は受けた時刻から位置を決める（計画 2-1）。origin と tempo は回の始まりの通知（started）の値。
 */
export function reviewItems(
  score: ScoreView,
  result: RunResultView,
  origin: UiTime | null,
  tempo: TempoView | null,
): ReviewItem[] {
  const written = new Map(score.written.map((w) => [w.id, w]));
  const out: ReviewItem[] = [];
  for (const n of result.notes) {
    const m = finalMark(n);
    if (m.kind === "ok") continue;
    const ref = score.notes[n.ref_index];
    const w0 = ref?.written[0];
    const w = w0 ? written.get(w0.id) : undefined;
    if (!ref || !w0 || !w) continue;
    out.push({
      kind: m.kind,
      at: q(ref.start_quarters),
      measureIndex: w.measure_index,
      pass: w0.pass,
      offset: q(w.offset_quarters),
      staff: w.staff,
      refIndex: n.ref_index,
      expected: ref.pitch,
      played: n.played?.note ?? null,
      deltaNs:
        m.kind === "early" || m.kind === "late" ? (n.delta?.ns ?? null) : null,
      length:
        m.kind === "length" &&
        n.duration !== "within" &&
        n.duration !== "not_judged"
          ? n.duration
          : null,
    });
  }
  if (origin && tempo) {
    for (const x of result.extras) {
      const at = quartersAt(x.on, origin, tempo);
      const v = visitAt(score.measures, at);
      if (!v) continue;
      out.push({
        kind: "extra",
        at,
        measureIndex: v.measure_index,
        pass: v.pass,
        offset: Math.max(0, at - q(v.start_quarters)),
        staff: null,
        refIndex: null,
        expected: null,
        played: x.note,
        deltaNs: null,
        length: null,
      });
    }
  }
  return out.sort((a, b) => a.at - b.at || (a.staff ?? 9) - (b.staff ?? 9));
}

/** 誤りのある音符と余分な音の数。 */
export function counts(items: ReviewItem[]): { wrong: number; extra: number } {
  const extra = items.filter((i) => i.kind === "extra").length;
  return { wrong: items.length - extra, extra };
}

/** 小節の中の拍の語（ボードの beat_word）：拍の頭なら「N 拍目」、間なら「N 拍目の後」。 */
export function beatWord(offset: number, beat: number): string {
  const b = offset / beat;
  const whole = Math.floor(b + 1e-9);
  return Math.abs(b - whole) < 1e-6
    ? `${whole + 1} 拍目`
    : `${whole + 1} 拍目の後`;
}

/** 誤りの場所の語：「10 小節目・2 拍目・上段・2 回目」（譜表が1つなら段を書かない）。 */
export function placeWord(
  it: ReviewItem,
  beat: number,
  staves: number,
  withPass: boolean,
): string {
  const parts = [measureWord(it.measureIndex), beatWord(it.offset, beat)];
  if (staves > 1 && it.staff !== null)
    parts.push(it.staff === 1 ? "上段" : "下段");
  if (withPass) parts.push(passWord(it.pass));
  return parts.join("・");
}

/**
 * ずれの量（ボードの S1）：拍の数（小数 2 桁）と ms。tempo は四分音符／分、beat は拍の音符の四分音符の数。
 * 例：「0.28 拍遅い」「210」。
 */
export function shiftOf(
  deltaNs: number,
  tempo: TempoView,
  beat: number,
): { beats: number; text: string; ms: number } {
  const quarters = (deltaNs / 60e9) * (tempo.num / tempo.den);
  const beats = quarters / beat;
  const word = deltaNs < 0 ? WORD.early : WORD.late;
  return {
    beats,
    text: `${Math.abs(beats).toFixed(2)} 拍${word}`,
    ms: Math.round(Math.abs(deltaNs) / 1e6),
  };
}

/** 位置の帯の1つの升（何回目の何小節目と、そこにある誤り）。 */
export type BandCell = {
  /** 展開した小節の列の番号（弾いた順。始めた位置・止まった位置との前後はこれで比べる）。 */
  visit: number;
  measureIndex: number;
  pass: number;
  kinds: ReviewKind[];
};

/** 位置の帯：回ごとの行（その回に弾く小節の列）。 */
export function bandRows(
  measures: MeasureVisitView[],
  items: ReviewItem[],
): { pass: number; cells: BandCell[] }[] {
  const rows = new Map<number, BandCell[]>();
  for (const [visit, m] of measures.entries()) {
    const cells = rows.get(m.pass) ?? [];
    cells.push({
      visit,
      measureIndex: m.measure_index,
      pass: m.pass,
      kinds: [],
    });
    rows.set(m.pass, cells);
  }
  for (const it of items) {
    const cell = rows
      .get(it.pass)
      ?.find((c) => c.measureIndex === it.measureIndex);
    cell?.kinds.push(it.kind);
  }
  return [...rows.entries()]
    .sort((a, b) => a[0] - b[0])
    .map(([pass, cells]) => ({ pass, cells }));
}

/** 誤りの割合が大きい小節の 1 つ。 */
export type LowMeasure = {
  measureIndex: number;
  errors: number;
  notes: number;
};

/** 示す小節の数（仮。計画 range-practice-plan.md の 1-2）。 */
const LOW_MAX = 5;

/**
 * 誤りの割合（誤りの数 ÷ お手本の音の数）が大きい小節（REQ-050、Q-60）。楽譜の小節ごとに、弾いた回を合わせて数える。
 * 誤りは、音程か音の長さを誤ったお手本の音（1 音は 1 回）と、余分な音。タイミングは入れない（Q-31 と合わせて決める）。
 * `played` は弾いた小節の列の範囲（両端を含む）で、その外の余分な音は数えない。
 */
export function lowMeasures(
  score: ScoreView,
  result: RunResultView,
  items: ReviewItem[],
  played: { from: number; to: number },
): LowMeasure[] {
  const written = new Map(score.written.map((w) => [w.id, w.measure_index]));
  const rows = new Map<number, LowMeasure>();
  const row = (measureIndex: number) => {
    const r = rows.get(measureIndex) ?? { measureIndex, errors: 0, notes: 0 };
    rows.set(measureIndex, r);
    return r;
  };
  for (const n of result.notes) {
    const id = score.notes[n.ref_index]?.written[0]?.id;
    const m = id === undefined ? undefined : written.get(id);
    if (m === undefined) continue;
    const r = row(m);
    r.notes += 1;
    if (
      n.pitch !== "correct" ||
      n.duration === "short" ||
      n.duration === "long"
    )
      r.errors += 1;
  }
  const visits = score.measures.slice(played.from, played.to + 1);
  for (const it of items) {
    if (it.kind !== "extra") continue;
    if (
      visits.some(
        (v) => v.measure_index === it.measureIndex && v.pass === it.pass,
      )
    )
      row(it.measureIndex).errors += 1;
  }
  const rate = (r: LowMeasure) => r.errors / Math.max(1, r.notes);
  return [...rows.values()]
    .filter((r) => r.errors > 0)
    .sort(
      (a, b) =>
        rate(b) - rate(a) ||
        b.errors - a.errors ||
        a.measureIndex - b.measureIndex,
    )
    .slice(0, LOW_MAX);
}

/** 止まった位置（止まった音の組の先頭の音の小節と回、小節の中の位置）。 */
export function stopPlace(
  score: ScoreView,
  stoppedAt: number | null,
): { measureIndex: number; pass: number; offset: number } | null {
  if (stoppedAt === null) return null;
  const ref = score.notes[stoppedAt];
  const w0 = ref?.written[0];
  const w = w0 ? score.written.find((x) => x.id === w0.id) : undefined;
  if (!w0 || !w) return null;
  return {
    measureIndex: w.measure_index,
    pass: w0.pass,
    offset: q(w.offset_quarters),
  };
}

/**
 * 止まった位置の小節の、展開した小節の列の番号（「ここから始める」で渡す。REQ-116）。
 * 決められないときは null。最初の小節（0）も始めた位置として渡す（弱起では楽譜の位置 0 と小節の頭が違う）。
 */
export function stopVisit(
  score: ScoreView,
  stoppedAt: number | null,
): number | null {
  const p = stopPlace(score, stoppedAt);
  if (!p) return null;
  const v = score.measures.findIndex(
    (m) => m.measure_index === p.measureIndex && m.pass === p.pass,
  );
  return v >= 0 ? v : null;
}

/** 楽譜の譜表の数。 */
export function staffCount(score: ScoreView): number {
  return Math.max(1, ...score.written.map((w) => w.staff));
}

/** 位置 at の、今の小節（と回）と、小節の中の拍（1 始まり）と、小節の拍の数。 */
export function readoutAt(
  measures: MeasureVisitView[],
  at: number,
  beat: number,
  end: number,
): { measureIndex: number; pass: number; beat: number; beats: number } | null {
  let i = -1;
  for (let k = 0; k < measures.length; k++)
    if (q(measures[k].start_quarters) <= at + 1e-9) i = k;
  if (i < 0) return null;
  const m = measures[i];
  const start = q(m.start_quarters);
  const next = measures[i + 1];
  const len = (next ? q(next.start_quarters) : end) - start;
  const beats = Math.max(1, Math.round(len / beat));
  return {
    measureIndex: m.measure_index,
    pass: m.pass,
    beat: Math.min(beats, Math.floor((at - start) / beat + 1e-9) + 1),
    beats,
  };
}
