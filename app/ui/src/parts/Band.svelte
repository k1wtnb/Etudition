<script lang="ts">
// 位置の帯（ボードの band）：回ごとの行に、小節の升と、そこにある誤りの印を並べる（仕様書 9 章、C11）。
import type { BandCell } from "../lib/review";
import { CAT } from "../lib/words";

let {
  rows,
  measureCount,
  stop = null,
  from = null,
}: {
  rows: { pass: number; cells: BandCell[] }[];
  measureCount: number;
  /** 止まった位置（`visit` は展開した小節の列の番号。決められなければ null）。 */
  stop?: { visit: number | null; measureIndex: number; pass: number; frac: number } | null;
  /** 途中から始めた回の弾いた小節の列（その外の升は弾いていない升として示す。REQ-116、REQ-051）。 */
  from?: { visit: number; toVisit: number | null } | null;
} = $props();

const W = 936;
const LW = 60;
const RH = 24;
const GAP = 6;
const cw = $derived((W - LW) / Math.max(1, measureCount));
const H = $derived(rows.length * (RH + GAP) - GAP + 2);
// 升に並べる印の数（狭い升でも 1 つは描く。どの小節を振り返るかが読めるように）
// 番号と、その右の印が両方収まる升（印の右端 25＋3.5 が升の右端 cw−1.5 の内）。狭い升は番号を省き、印を中央に 1 つ置く
const wide = $derived(cw >= 30);
const fit = $derived(wide ? Math.floor((cw - 25 - 5) / 8.5) + 1 : 1);
const n = (v: number) => Math.round(v * 100) / 100;

// 弾いていない升（止まった位置より後と、始めた位置より前と、範囲の終わりより後）。弾いた順（展開した小節の列）で比べる
function after(visit: number): boolean {
  return (
    (stop !== null && stop.visit !== null && visit > stop.visit) ||
    (from !== null &&
      (visit < from.visit || (from.toVisit !== null && visit > from.toVisit)))
  );
}
</script>

<svg class="band" viewBox="0 0 {W} {H}" role="img" aria-label="小節ごとの誤りの位置">
  {#each rows as row, r}
    {@const y = 1 + r * (RH + GAP)}
    <text class="rl" x="0" y={n(y + 16.5)}>{row.pass} 回目</text>
    {#each row.cells as c}
      {@const x = LW + c.measureIndex * cw}
      {@const af = after(c.visit)}
      <g>
        <rect class={af ? "cell after" : "cell"} x={n(x + 1.5)} y={y} width={n(cw - 3)} height={RH} rx="6" />
        {#if wide}
          <text class={af ? "bn after" : "bn"} x={n(x + 6)} y={y + 16}>{c.measureIndex + 1}</text>
        {/if}
        {#each c.kinds.slice(0, fit) as k, j}
          {@const cx = x + (wide ? 25 : cw / 2) + j * 8.5}
          {@const cy = y + RH / 2}
          {#if k === "early"}
            <path class="m f {CAT[k]}" d="M{n(cx - 3.5)} {n(cy)} L{n(cx + 3)} {n(cy - 3.6)} V{n(cy + 3.6)} Z" />
          {:else if k === "late"}
            <path class="m f {CAT[k]}" d="M{n(cx + 3.5)} {n(cy)} L{n(cx - 3)} {n(cy - 3.6)} V{n(cy + 3.6)} Z" />
          {:else if k === "wrong"}
            <path class="m {CAT[k]}" d="M{n(cx - 2.8)} {n(cy - 2.8)} L{n(cx + 2.8)} {n(cy + 2.8)} M{n(cx + 2.8)} {n(cy - 2.8)} L{n(cx - 2.8)} {n(cy + 2.8)}" />
          {:else if k === "missed"}
            <circle class="m {CAT[k]}" cx={n(cx)} cy={n(cy)} r="3" stroke-dasharray="1.8 1.4" />
          {:else if k === "extra"}
            <path class="m {CAT[k]}" d="M{n(cx)} {n(cy - 3.5)} V{n(cy + 3.5)} M{n(cx - 3.5)} {n(cy)} H{n(cx + 3.5)}" />
          {:else}
            <path class="m {CAT[k]}" d="M{n(cx - 3.5)} {n(cy)} H{n(cx + 3.5)} M{n(cx - 3.5)} {n(cy - 2.6)} V{n(cy + 2.6)} M{n(cx + 3.5)} {n(cy - 2.6)} V{n(cy + 2.6)}" />
          {/if}
        {/each}
      </g>
    {/each}
    {#if stop !== null && row.pass === stop.pass}
      {@const sx = LW + stop.measureIndex * cw + 3 + (cw - 6) * stop.frac}
      <line class="stp" x1={n(sx)} y1={y + 2} x2={n(sx)} y2={y + RH - 2} />
    {/if}
  {/each}
</svg>
