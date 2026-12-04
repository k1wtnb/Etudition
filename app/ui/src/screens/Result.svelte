<script lang="ts">
// 結果の画面（ボードの 09〜11・13・14）。項目ごとの合否、位置の帯、振り返りは T4 で足す。
import { session } from "../lib/session.svelte";
import Icon from "../parts/Icon.svelte";
import Paper from "../parts/Paper.svelte";

const o = $derived(session.outcome);
</script>

<div class="tb">
  <div class="l"><span class="song">{session.title}</span></div>
  {#if o}
    <div class="r">
      {#if o.recordError !== null}<span class="chip warn"><i></i>未記録</span>{:else}<span class="chip ok"><i></i>記録済み</span>{/if}
    </div>
  {/if}
</div>
<div class="content">
  {#if o && o.kind === "invalid"}
    <div class="inval">
      <span class="vi neu"><Icon name="ban" cls="i28" /></span>
      <span class="vw">無効</span>
      <div class="why">{o.reason}</div>
      <div class="todo">{o.advice}</div>
      <div class="acts">
        <button type="button" class="btn p lg" onclick={() => session.toPrep()}>もう一度</button>
        <button type="button" class="btn s lg" onclick={() => session.toOpen()}>別の曲を開く</button>
      </div>
    </div>
  {:else if o}
    <div class="res">
      {#if o.recordError !== null}
        <div class="banner"><Icon name="warn" cls="i18 ic" /><b>記録できなかった：{o.recordError}</b></div>
      {/if}
      <div class="verdict">
        {#if o.kind === "scored"}
          {#if o.passed}
            <span class="vi ok"><Icon name="check" cls="i28" /></span><span class="vw">合格</span>
          {:else}
            <span class="vi ng"><Icon name="x" cls="i28" /></span><span class="vw">不合格</span>
          {/if}
        {:else}
          <span class="vi neu"><Icon name="halt" cls="i28" /></span><span class="vw">止まった</span>
          <span class="vs">点数は出しません。</span>
        {/if}
      </div>
      {#if o.kind === "scored"}
        <div class="scores">
          {#each o.items as it}
            <div class="sc"><div class="h">{it.name}</div><div class="v">{it.score}</div><div class="e">誤り {it.errors} / {it.of}</div></div>
          {/each}
        </div>
      {/if}
      <div class="mist"><Paper /></div>
      <div class="actions">
        <button type="button" class="btn p" onclick={() => session.toPrep()}>もう一度</button>
        <span class="push"><button type="button" class="btn s" onclick={() => session.toOpen()}>別の曲を開く</button></span>
      </div>
    </div>
  {/if}
</div>
