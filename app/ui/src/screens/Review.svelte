<script lang="ts">
// 振り返りの画面（ボードの 12）：誤りを1つずつ、楽譜の上の位置と、お手本と弾いた音、ずれの量で見る（C8、C9）。
import { noteName } from "../lib/present";
import { counts, placeWord, shiftOf, staffCount } from "../lib/review";
import { session } from "../lib/session.svelte";
import { CAT, ICON, T, WORD } from "../lib/words";
import Icon from "../parts/Icon.svelte";
import Paper from "../parts/Paper.svelte";
import TempoChip from "../parts/TempoChip.svelte";

const items = $derived(session.items);
const it = $derived(items[session.selected]);
const n = $derived(counts(items));
const passes = $derived([...new Set(session.score?.measures.map((m) => m.pass) ?? [1])]);
const staves = $derived(session.score ? staffCount(session.score) : 1);
const shift = $derived(
  it?.deltaNs != null && session.runTempo
    ? shiftOf(it.deltaNs, session.runTempo, session.beatQ)
    : null,
);
const o = $derived(session.outcome);
const groups = $derived(
  passes.map((p) => ({ pass: p, rows: items.map((x, i) => ({ x, i })).filter((r) => r.x.pass === p) })),
);
// ずれの軸（ボードの shift_axis）：± 1/2 拍（対応の窓）を軸の端にする
const W = 360;
const MID = 180;
const HALF = 150;
const px = $derived(shift ? MID + HALF * Math.max(-1, Math.min(1, shift.beats * 2)) : MID);
const legendKinds = ["early", "late", "wrong", "missed", "length", "extra"] as const;
</script>

<div class="tb">
  <div class="l">
    <button type="button" class="back" onclick={() => session.backToResult()}><Icon name="back" cls="i16" />{T.back}</button>
    <span class="song">{session.title}</span>
    {#if o?.kind === "scored"}
      <span class="chip" class:res-ok={o.passed}>{#if o.passed}<Icon name="check" cls="i12" />{/if}{o.passed ? T.passed : T.failed}</span>
    {:else if o?.kind === "stopped"}
      <span class="chip">{T.stalled}</span>
    {/if}
    <TempoChip />
  </div>
  <div class="r"><button type="button" class="btn s sm" onclick={() => session.start()}>{T.again}<kbd>Space</kbd></button></div>
</div>
<div class="content">
  <div class="rv">
    <div class="rv-main">
      <div class="card sc-card">
        {#if passes.length > 1}
          <div class="sc-bar">
            <span class="lbl">{T.repeat}</span>
            <div class="seg">
              {#each passes as p}
                <button type="button" class:on={session.shownPass === p} onclick={() => session.showPass(p)}>{p} 回目</button>
              {/each}
            </div>
          </div>
        {/if}
        <Paper />
        <div class="sc-legend">
          {#each legendKinds as k}<span class="it"><Icon name={ICON[k]} cls="i14 k-{CAT[k]}" />{WORD[k]}</span>{/each}
        </div>
      </div>
      {#if it}
        <div class="card det">
          <div class="top">
            <span class="bdg b-{CAT[it.kind]}"><Icon name={ICON[it.kind]} cls="i14" /></span>
            <span class="kind k-{CAT[it.kind]}">{WORD[it.kind]}</span>
            <span class="loc">{placeWord(it, session.beatQ, staves, passes.length > 1)}</span>
          </div>
          {#if shift}
            <div class="shift">
              <div class="amt">{shift.text}<span class="ms">（{shift.ms} ms）</span></div>
              <svg class="axis" viewBox="0 0 {W} 64" role="img" aria-label="ずれの量">
                <line class="ax" x1={MID - HALF} y1="24" x2={MID + HALF} y2="24" />
                <line class="tk" x1={MID - HALF} y1="18" x2={MID - HALF} y2="30" />
                <line class="tk" x1={MID + HALF} y1="18" x2={MID + HALF} y2="30" />
                <line class="zero" x1={MID} y1="12" x2={MID} y2="36" />
                <line class="seg2" x1={MID} y1="24" x2={px} y2="24" />
                <circle class="pt" cx={px} cy="24" r="6" />
                <text x={MID - HALF} y="54">{WORD.early}</text><text x={MID} y="54">{T.model}</text><text x={MID + HALF} y="54">{WORD.late}</text>
              </svg>
            </div>
          {:else}
            <div class="cmp">
              {#if it.expected !== null}
                <div class="bx"><div class="k">{T.model}</div><div class="v">{noteName(it.expected)}</div></div>
              {/if}
              {#if it.kind === "wrong" || it.kind === "extra"}
                {#if it.expected !== null}<Icon name="arrow" cls="i20 arw" />{/if}
                <div class="bx"><div class="k">{T.played}</div><div class="v k-pitch">{it.played === null ? "—" : noteName(it.played)}</div></div>
              {:else if it.kind === "length" && it.length}
                <div class="bx"><div class="k">音の長さ</div><div class="v k-len">{it.length === "short" ? "短い" : "長い"}</div></div>
              {/if}
            </div>
          {/if}
          <div class="nav">
            <button type="button" class="btn s sm" disabled={session.selected === 0} onclick={() => session.select(session.selected - 1)}>{T.prev}<kbd>←</kbd></button>
            <span class="pos">{session.selected + 1} / {items.length}</span>
            <button type="button" class="btn p sm" disabled={session.selected >= items.length - 1} onclick={() => session.select(session.selected + 1)}>{T.next}<kbd>→</kbd></button>
          </div>
        </div>
      {/if}
    </div>
    <div class="card side">
      <div class="sh"><span class="pair">{T.mistakes}<span class="n">{n.wrong}</span></span><span class="pair">{WORD.extra}<span class="n">{n.extra}</span></span></div>
      <div class="list">
        {#each groups as g}
          {#if passes.length > 1}
            <div class="gh" class:on={it?.pass === g.pass}>{g.pass} 回目<span class="c">{g.rows.length}</span></div>
          {/if}
          {#each g.rows as r}
            <button type="button" class="row" class:on={r.i === session.selected} onclick={() => session.select(r.i)}>
              <span class="bdg b-{CAT[r.x.kind]}"><Icon name={ICON[r.x.kind]} cls="i12" /></span>
              <span class="loc">{r.x.measureIndex + 1} 小節目</span>
              <span class="sub">{r.x.kind === "extra" && r.x.played !== null ? noteName(r.x.played) : placeWord(r.x, session.beatQ, 1, false).split("・")[1]}</span>
            </button>
          {/each}
        {/each}
      </div>
    </div>
  </div>
</div>

<style>
  .seg button {
    height: 28px;
    padding: 0 12px;
    border-radius: 7px;
    font-size: 13px;
    color: var(--t2);
    font-variant-numeric: tabular-nums;
  }
  .seg button.on {
    background: var(--s3);
    color: var(--t1);
    font-weight: 600;
  }
  .side {
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  .list {
    overflow-y: auto;
    min-height: 0;
  }
  .row {
    width: 100%;
    text-align: left;
  }
</style>
