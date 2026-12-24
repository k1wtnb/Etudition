// 範囲を指定した練習（REQ-051）：選んだ小節の番号から、弾く小節の列を決める。純関数（DOM に触らない）。
import type { MeasureVisitView } from "./bindings/MeasureVisitView";
import type { ScoreView } from "./bindings/ScoreView";

/** 選んだ範囲（元の小節の文書の中の順番。両端を含む）。 */
export type MeasureRange = { from: number; to: number };

/** 弾く小節の列の範囲（展開した小節の列の番号。両端を含む）。 */
export type VisitRange = { from: number; to: number };

/** 選べない理由：`outside` は続けて弾くと範囲の外の小節を通る、`empty` はお手本の音がない。 */
export type RangeProblem = "outside" | "empty";

/** 範囲の外の小節を通らずに、始まりから終わりまで続けて弾ける列。いちばん短いもの、同じなら早いもの（Q-61 の (1)）。 */
function shortest(
  measures: MeasureVisitView[],
  r: MeasureRange,
): VisitRange | null {
  let best: VisitRange | null = null;
  for (let i = 0; i < measures.length; i++) {
    if (measures[i].measure_index !== r.from) continue;
    for (let j = i; j < measures.length; j++) {
      const m = measures[j].measure_index;
      if (m < r.from || m > r.to) break;
      if (m !== r.to) continue;
      if (best === null || j - i < best.to - best.from)
        best = { from: i, to: j };
      break;
    }
  }
  return best;
}

/** 範囲から弾く小節の列を決める。選べないときはその理由。 */
export function rangeVisits(
  score: ScoreView,
  r: MeasureRange,
): VisitRange | RangeProblem {
  const v = shortest(score.measures, r);
  if (v === null) return "outside";
  const q = (x: { num: number; den: number }) => x.num / x.den;
  const start = q(score.measures[v.from].start_quarters);
  const next = score.measures[v.to + 1];
  const end = next ? q(next.start_quarters) : Number.POSITIVE_INFINITY;
  const any = score.notes.some((n) => {
    const at = q(n.start_quarters);
    return at >= start && at < end;
  });
  return any ? v : "empty";
}

/** 選んだ番号を楽譜の中に収める。全部の小節を選んだときは全曲（null）。 */
export function normalizeRange(
  r: MeasureRange,
  measureCount: number,
): MeasureRange | null {
  const from = Math.min(measureCount - 1, Math.max(0, r.from));
  const to = Math.min(measureCount - 1, Math.max(from, r.to));
  return from === 0 && to === measureCount - 1 ? null : { from, to };
}
