<script lang="ts">
// 練習中の画面（ボードの 07・08）：構える間、前カウント、演奏中。今の小節と回、拍、直近の仮判定（C11）。
import { noteName } from "../lib/present";
import { session } from "../lib/session.svelte";
import { CAT, ICON, T, WORD } from "../lib/words";
import Icon from "../parts/Icon.svelte";
import Paper from "../parts/Paper.svelte";
import TempoChip from "../parts/TempoChip.svelte";

const beats = $derived(
  session.phase === "play" && session.live
    ? { now: session.live.beat, n: session.live.beats }
    : session.phase === "countin"
      ? { now: session.countIn.beat, n: session.countIn.beats }
      : { now: 0, n: session.countIn.beats },
);
const label = $derived(
  session.phase === "ready"
    ? T.ready
    : session.phase === "countin"
      ? T.countIn
      : T.measure,
);
const legendKinds = ["ok", "early", "late", "wrong", "missed"] as const;
</script>

<div class="tb">
  <div class="l"><span class="song">{session.title}</span><TempoChip /></div>
  <div class="c"><span class="chip live"><i></i>{T.practicing}</span></div>
  <div class="r">
    <button type="button" class="btn s sm" onclick={() => session.stop()}>{T.stop}<kbd>Esc</kbd></button>
  </div>
</div>
<div class="content">
  <div class="prac">
    <div class="readout">
      <div class="lbl">{label}</div>
      <div class="lbl">{T.beat}</div>
      <div class="lbl">{T.recentMarks}</div>
      <div class="big">
        {#if session.phase === "ready"}
          <div class="row"><span class="of">残り</span><span class="v neu">{session.readyLeft}</span><span class="of">秒</span></div>
        {:else if session.phase === "countin"}
          <div class="row"><span class="v ac">{session.countIn.beat || "—"}</span><span class="of">/ {session.countIn.beats}</span></div>
        {:else if session.live}
          <div class="row"><span class="v">{session.live.measureIndex + 1}</span><span class="of">/ {session.score?.measure_count}</span></div>
          <span class="pass">{session.live.pass} 回目</span>
        {/if}
      </div>
      <div class="beats">
        {#each Array.from({ length: beats.n }, (_, i) => i + 1) as b}
          <span class="beat {b < beats.now ? 'past' : b === beats.now ? 'now' : 'next'}">{b}</span>
        {/each}
      </div>
      <div class="recent">
        {#if session.recent.length === 0}
          {#each Array(8) as _}<span class="rm empty"></span>{/each}
        {:else}
          {#each session.recent as k, i}
            <span class="rm k-{CAT[k]}" class:new={i === session.recent.length - 1} role="img" aria-label={WORD[k]}><Icon name={ICON[k]} /></span>
          {/each}
        {/if}
      </div>
    </div>
    <Paper />
    <div class="legend">
      {#each legendKinds as k}<span class="it"><Icon name={ICON[k]} cls="i14 k-{CAT[k]}" />{WORD[k]}</span>{/each}
      <span class="chip">{T.provisional}</span>
      <span class="inp"><span class="lbl">{T.lastInput}</span><span class="v">{session.received ? noteName(session.received.note) : "—"}</span></span>
    </div>
  </div>
</div>
