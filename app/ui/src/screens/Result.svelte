<script lang="ts">
// 結果の画面（ボードの 09〜11・13・14）：合否と項目ごとの合否（C7）、誤りの数と位置の帯（C11）、テンポ ±（C12）。
import { bandRows, counts, stopPlace, stopVisit } from "../lib/review";
import { session } from "../lib/session.svelte";
import {
  failSentence,
  measureWord,
  rangeSentence,
  stalledSentence,
  startedInRangeSentence,
  startedSentence,
  T,
  WORD,
} from "../lib/words";
import Band from "../parts/Band.svelte";
import Icon from "../parts/Icon.svelte";
import Paper from "../parts/Paper.svelte";
import TempoChip from "../parts/TempoChip.svelte";

const o = $derived(session.outcome);
const n = $derived(counts(session.items));
const rows = $derived(
  session.score ? bandRows(session.score.measures, session.items) : [],
);
const stop = $derived.by(() => {
  if (o?.kind !== "stopped" || !session.score) return null;
  const p = stopPlace(session.score, o.stoppedAt);
  if (!p) return null;
  return {
    visit: stopVisit(session.score, o.stoppedAt),
    measureIndex: p.measureIndex,
    pass: p.pass,
    frac: Math.min(1, p.offset / session.measureQ),
  };
});
const failed = $derived(
  o?.kind === "scored" ? o.items.filter((i) => i.passed === false).map((i) => i.name) : [],
);
// 途中から始めた回の文（全曲の回と区別する。REQ-116、REQ-051）
const partial = $derived.by(() => {
  const s = session.runStart;
  if (!s || !session.score) return null;
  if (s.toVisit === null) return startedSentence(s.measureIndex, s.pass);
  const to = session.score.measures[s.toVisit].measure_index;
  return s.fromStop
    ? startedInRangeSentence(s.measureIndex, s.pass, to)
    : rangeSentence(s.measureIndex, to);
});
</script>

<div class="tb">
  <div class="l"><span class="song">{session.title}</span><TempoChip /></div>
  {#if o}
    <div class="r">
      {#if o.recordError !== null}<span class="chip warn"><i></i>{T.notRecorded}</span>{:else}<span class="chip ok"><i></i>{T.recorded}</span>{/if}
    </div>
  {/if}
</div>
<div class="content">
  {#if o && o.kind === "invalid"}
    <div class="inval">
      <span class="vi neu"><Icon name="ban" cls="i28" /></span>
      <span class="vw">{T.invalid}</span>
      <div class="why">{o.reason}</div>
      {#if partial}<div class="todo">{partial}</div>{/if}
      <div class="todo">{o.advice}</div>
      {#if o.recordError !== null}<div class="todo">{T.noRecord}</div>{/if}
      <div class="acts">
        <button type="button" class="btn p lg" onclick={() => session.start()}>{T.again}<kbd>Space</kbd></button>
        <button type="button" class="btn s lg" onclick={() => session.toOpen()}>{T.otherSong}</button>
      </div>
    </div>
  {:else if o}
    <div class="res" class:stall={o.kind === "stopped"}>
      {#if o.recordError !== null}
        <div class="banner" title={o.recordError}><Icon name="warn" cls="i18 ic" /><b>{T.noRecord}</b></div>
      {/if}
      <div class="body">
        <div class="verdict">
          {#if o.kind === "scored" && o.passed}
            <span class="vi ok"><Icon name="check" cls="i28" /></span><span class="vw">{T.passed}</span>
          {:else if o.kind === "scored"}
            <span class="vi ng"><Icon name="x" cls="i28" /></span><span class="vw">{T.failed}</span>
            {#if failed.length > 0}<span class="vs">{failSentence(failed)}</span>{/if}
          {:else}
            <span class="vi neu"><Icon name="halt" cls="i28" /></span><span class="vw">{T.stalled}</span>
            {#if stop}<span class="vs">{stalledSentence(stop.measureIndex, stop.pass)}</span>{/if}
          {/if}
          {#if partial}<span class="vs">{partial}</span>{/if}
        </div>
        {#if o.kind === "scored"}
          <div class="scores">
            {#each o.items as it}
              {@const use = it.passed !== null}
              <div class="sc" class:off={!use} class:cause={it.passed === false}>
                <div class="h">{it.name}<span class="use" class:off={!use}>{use ? T.used : T.unused}</span></div>
                <div class="v">{it.score}</div>
                <div class="e">誤り {it.errors} / {it.of}</div>
                {#if it.passed === false}<div class="cz"><Icon name="x" cls="i12" />{T.cause}</div>{/if}
              </div>
            {/each}
          </div>
        {/if}
        <div class="mist">
          <div class="mhead">
            <span>{o.kind === "stopped" ? T.mistakesUntilStop : T.mistakes}</span><span class="n">{n.wrong}</span>
            <span>{WORD.extra}</span><span class="n">{n.extra}</span>
            <button type="button" class="btn s sm" disabled={session.items.length === 0} onclick={() => session.toReview(0)}>{T.review}<kbd>→</kbd></button>
          </div>
          {#if session.score}<Band {rows} measureCount={session.score.measure_count} {stop} from={session.runStart} />{/if}
          {#if session.lows.length > 0}
            <div class="lows">
              <span class="ll">{T.lowMeasures}</span>
              {#each session.lows as l}
                <button type="button" class="low" disabled={!session.canPractice(l.measureIndex)} onclick={() => session.practiceMeasure(l.measureIndex)}><b>{measureWord(l.measureIndex)}</b><span>{l.errors} / {l.notes} 音</span><Icon name="chev" cls="i12" /></button>
              {/each}
            </div>
          {/if}
          <Paper />
        </div>
      </div>
      <div class="actions">
        <button type="button" class="btn p" onclick={() => session.start()}>{T.again}<kbd>Space</kbd></button>
        <div class="tstep">
          <span class="tl">{T.tempo}</span>
          <button type="button" class="rb" aria-label="テンポを下げる" onclick={() => session.setTempo(session.bpm - 1)}><Icon name="minus" cls="i14" /></button>
          <span class="tv"><TempoChip /></span>
          <button type="button" class="rb" aria-label="テンポを上げる" onclick={() => session.setTempo(session.bpm + 1)}><Icon name="plus" cls="i14" /></button>
          <kbd>↓</kbd><kbd>↑</kbd>
        </div>
        {#if session.startHereVisit !== null}
          <button type="button" class="btn s" onclick={() => session.startHere()}>{T.startHere}</button>
        {/if}
        <button type="button" class="btn s" onclick={() => session.toPrep()}>{T.changeRange}</button>
        <span class="push"><button type="button" class="btn s" onclick={() => session.toOpen()}>{T.otherSong}</button></span>
      </div>
    </div>
  {/if}
</div>
