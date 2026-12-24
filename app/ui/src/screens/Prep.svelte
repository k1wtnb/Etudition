<script lang="ts">
// 準備の画面（ボードの 05・06・15）：テンポ、機器の状態と試し弾き、練習を始める、止めた・始められないの知らせ。
import { onMount } from "svelte";
import { deviceRows } from "../lib/devices";
import { beatSymbol } from "../lib/present";
import { READY_SECONDS } from "../lib/ready";
import { session } from "../lib/session.svelte";
import { RANGE_ERROR, T } from "../lib/words";
import Icon from "../parts/Icon.svelte";
import Paper from "../parts/Paper.svelte";

const devFeed = import.meta.env.DEV;
let midiPath = $state("");
const sym = $derived(beatSymbol(session.beat));
const rows = $derived(deviceRows(session.devices, session.trialNote));
onMount(() => session.watchDevices());
const hasRepeat = $derived(
  (session.score?.measures.length ?? 0) > (session.score?.measure_count ?? 0),
);
// 範囲（REQ-051）。番号は 0 始まりで持ち、1 を足して示す
const last = $derived(Math.max(0, (session.score?.measure_count ?? 1) - 1));
const from = $derived(session.range?.from ?? 0);
const to = $derived(session.range?.to ?? last);
</script>

<div class="tb">
  <div class="l">
    <button type="button" class="back" onclick={() => session.toOpen()}><Icon name="back" cls="i16" />{T.back}</button>
  </div>
</div>
<div class="content">
  <div class="prep">
    <h1>{session.title}</h1>
    <div class="meta">
      <span>{session.score?.measure_count ?? 0} 小節</span>
      {#if hasRepeat}<span>繰り返しあり</span>{/if}
    </div>
    <Paper />
    <div class="prep-grid">
      <div class="tempo">
        <div class="lbl">{T.tempo}</div>
        <div class="stepper">
          <button type="button" class="round" aria-label="テンポを下げる" onclick={() => session.setTempo(session.bpm - 1)}><Icon name="minus" cls="i18" /><kbd>↓</kbd></button>
          <div class="bpm"><span class="sym">{sym}</span><span class="eq">=</span><span class="v">{session.bpm}</span></div>
          <button type="button" class="round" aria-label="テンポを上げる" onclick={() => session.setTempo(session.bpm + 1)}><Icon name="plus" cls="i18" /><kbd>↑</kbd></button>
        </div>
        <div class="stempo">
          <span>{T.scoreTempo}</span>
          <span class="v">{session.markedBpm === null ? "テンポ指定なし" : `${sym} = ${session.markedBpm}`}</span>
          {#if session.markedBpm !== null}
            <button type="button" class="btn s sm" disabled={session.bpm === session.markedBpm} onclick={() => session.setTempo(session.markedBpm ?? session.bpm)}>{T.resetTempo}</button>
          {/if}
        </div>
        <div class="span">
          <div class="lbl">{T.range}</div>
          <div class="spanrow">
            <span class="bspan"><span class="bstep">
              <button type="button" class="rb" aria-label="範囲の始まりを前の小節にする" disabled={from <= 0} onclick={() => session.setRange(from - 1, to)}><Icon name="minus" cls="i14" /></button>
              <span class="num">{from + 1}</span>
              <button type="button" class="rb" aria-label="範囲の始まりを次の小節にする" disabled={from >= to} onclick={() => session.setRange(from + 1, to)}><Icon name="plus" cls="i14" /></button>
            </span>{T.rangeFrom}</span>
            <span class="bspan"><span class="bstep">
              <button type="button" class="rb" aria-label="範囲の終わりを前の小節にする" disabled={to <= from} onclick={() => session.setRange(from, to - 1)}><Icon name="minus" cls="i14" /></button>
              <span class="num">{to + 1}</span>
              <button type="button" class="rb" aria-label="範囲の終わりを次の小節にする" disabled={to >= last} onclick={() => session.setRange(from, to + 1)}><Icon name="plus" cls="i14" /></button>
            </span>{T.rangeTo}</span>
            <button type="button" class="btn s sm" disabled={session.range === null} onclick={() => session.setRange(0, last)}>{T.wholeSong}</button>
          </div>
        </div>
      </div>
      <div class="start">
        {#if session.rangeError !== null}
          <div class="notice w"><Icon name="warn" cls="i18 ic" /><div><div class="nt">{RANGE_ERROR[session.rangeError].title}</div><div class="nd">{RANGE_ERROR[session.rangeError].detail}</div></div></div>
        {/if}
        {#if session.notice?.kind === "stopped"}
          <div class="notice n"><Icon name="stop" cls="i18 ic" /><div><div class="nt">{T.stoppedTitle}</div><div class="nd">{T.stoppedDetail}</div></div></div>
        {:else if session.notice?.kind === "cannot"}
          <div class="notice w"><Icon name="warn" cls="i18 ic" /><div><div class="nt">{session.notice.message}</div></div></div>
        {/if}
        <div class="devs">
          <div class="dh"><span>{T.devices}</span></div>
          {#each rows as r}
            <div class="d {r.state}">
              <span class="k">{r.key}</span><span class="v">{r.value}</span>
              <span class="s">{#if r.state === "ok"}<Icon name="check" cls="i12" />{:else if r.state === "ng"}<Icon name="warn" cls="i14" />{/if}{r.status}</span>
            </div>
          {/each}
        </div>
        <button type="button" class="btn p xl" disabled={!session.canStart} onclick={() => session.start()}>{T.start}{#if session.canStart}<kbd>Space</kbd>{/if}</button>
        <div class="facts">
          <div class="f"><span>{T.countIn}</span><span class="v">1 小節（{session.countInBeats} 拍）</span></div>
          <div class="f"><span>{T.ready}</span><span class="v">{READY_SECONDS} 秒</span></div>
        </div>
        {#if devFeed}
          <form class="dev" onsubmit={(e) => { e.preventDefault(); session.start(midiPath); }}>
            <span class="lbl">開発用</span>
            <input bind:value={midiPath} placeholder="MIDI ファイルのパス" aria-label="MIDI ファイルのパス" />
            <button type="submit" class="btn s sm">流し込む</button>
          </form>
          {#if session.summary}
            <p class="lbl dev-sum">書かれた音符 {session.summary.writtenMatched}/{session.summary.written}、お手本の音 {session.summary.refsResolved}/{session.summary.refs} が楽譜の上の位置に対応した</p>
          {/if}
        {/if}
      </div>
    </div>
  </div>
</div>

<style>
  .bpm .sym {
    font-family: "Segoe UI Symbol", "Noto Music", serif;
    font-size: 32px;
    color: var(--t2);
  }
  .dev {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 16px;
    padding: 8px;
    border-radius: 10px;
    box-shadow: inset 0 0 0 1px var(--warnl);
  }
  .dev input {
    flex: 1;
    min-width: 0;
    height: 32px;
    padding: 0 8px;
    border-radius: 8px;
    border: 0;
    background: var(--s1);
    color: var(--t1);
    font: inherit;
    font-size: 13px;
    box-shadow: inset 0 0 0 1px var(--hl2);
  }
  .dev-sum {
    margin: 8px 0 0;
  }
</style>
