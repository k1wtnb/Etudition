<script lang="ts">
// 準備の画面（ボードの 05・06・15）。機器の状態と試し弾きは T8、構える間は T6 で足す。
import { beatSymbol } from "../lib/present";
import { session } from "../lib/session.svelte";
import Icon from "../parts/Icon.svelte";
import Paper from "../parts/Paper.svelte";

const devFeed = import.meta.env.DEV;
let midiPath = $state("");
const marked = $derived(
  session.score?.marked_tempo
    ? Math.round(session.score.marked_tempo.num / session.score.marked_tempo.den)
    : null,
);
</script>

<div class="tb">
  <div class="l">
    <button type="button" class="back" onclick={() => session.toOpen()}><Icon name="back" cls="i16" />戻る</button>
  </div>
</div>
<div class="content">
  <div class="prep">
    <h1>{session.title}</h1>
    <div class="meta"><span>{session.score?.measure_count ?? 0} 小節</span></div>
    <Paper />
    <div class="prep-grid">
      <div class="tempo">
        <div class="lbl">テンポ</div>
        <div class="stepper">
          <button type="button" class="round" aria-label="テンポを下げる" onclick={() => (session.bpm = Math.max(1, session.bpm - 1))}><Icon name="minus" cls="i18" /></button>
          <div class="bpm"><span class="sym">{beatSymbol(session.beat)}</span><span class="eq">=</span><input class="v" type="number" min="1" bind:value={session.bpm} aria-label="テンポ" /></div>
          <button type="button" class="round" aria-label="テンポを上げる" onclick={() => (session.bpm += 1)}><Icon name="plus" cls="i18" /></button>
        </div>
        {#if marked !== null}
          <div class="stempo"><span>楽譜のテンポ</span><span class="v">♩ = {marked}</span></div>
        {/if}
      </div>
      <div class="start">
        {#if session.message}
          <div class="notice w"><Icon name="warn" cls="i18 ic" /><div><div class="nt">{session.message}</div></div></div>
        {/if}
        <button type="button" class="btn p xl" onclick={() => session.start()}>練習を始める</button>
        <div class="facts"><div class="f"><span>前カウント</span><span class="v">1 小節</span></div></div>
        {#if devFeed}
          <form class="dev" onsubmit={(e) => { e.preventDefault(); session.feed(midiPath); }}>
            <span class="lbl">開発用</span>
            <input bind:value={midiPath} placeholder="MIDI ファイルのパス" aria-label="MIDI ファイルのパス" />
            <button type="submit" class="btn s sm">流し込む</button>
          </form>
        {/if}
        {#if devFeed && session.summary}
          <p class="lbl">書かれた音符 {session.summary.writtenMatched}/{session.summary.written}、お手本の音 {session.summary.refsResolved}/{session.summary.refs} が楽譜の上の位置に対応した</p>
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
  .bpm input.v {
    width: 150px;
    border: 0;
    background: none;
    color: var(--t1);
    text-align: center;
    font: 600 76px/1 var(--num);
    letter-spacing: -0.03em;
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
</style>
