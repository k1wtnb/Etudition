<script lang="ts">
// 起動・曲の選択の画面（ボードの 02・03・04）：楽譜を開く（C3）、最近の曲（C4）、開けない楽譜。
import { recentMeta } from "../lib/library";
import { session } from "../lib/session.svelte";
import { T } from "../lib/words";
import Icon from "../parts/Icon.svelte";

const devPath = import.meta.env.DEV;
let path = $state(session.scorePath);
const err = $derived(session.loadError);
</script>

<div class="tb"><div class="l"><span class="word">Etudition</span></div></div>
<div class="content">
  {#if session.library.length === 0}
    <div class="launch">
      <div class="empty">
        <div class="tile"><Icon name="score" cls="i28" /></div>
        <button type="button" class="btn p lg" onclick={() => session.openScore()}>{T.openScore}<kbd>Ctrl+O</kbd></button>
        <div class="cap">{T.formats}</div>
        <div class="hint">{T.dropHint}</div>
      </div>
    </div>
  {:else}
    <div class="lib">
      <div class="lib-in">
        <div class="ov">{T.recent}</div>
        {#each session.library as v, i}
          <button
            type="button"
            class="songrow"
            class:sel={i === 0 && v.exists}
            class:gone={!v.exists}
            disabled={!v.exists}
            title={v.entry.path}
            onclick={() => session.load(v.entry.path)}
          >
            <div class="tile"><Icon name="score" cls="i20" /></div>
            <div class="tx">
              <div class="nm">{v.entry.title}{#if i === 0 && v.exists}<span class="last-chip">{T.last}</span>{/if}</div>
              <div class="meta">
                {#if v.exists}
                  {#each recentMeta(v) as m}<span>{m}</span>{/each}
                {:else}
                  <span>{T.notFound}</span>
                {/if}
              </div>
            </div>
            {#if v.exists}<Icon name="chev" cls="i18 chev" />{/if}
          </button>
        {/each}
        <div class="lib-foot">
          <button type="button" class="btn s" onclick={() => session.openScore()}><Icon name="folder" cls="i16" />{T.openScore}<kbd>Ctrl+O</kbd></button>
          <span class="hint">{T.dropHint}</span>
        </div>
      </div>
    </div>
  {/if}
  {#if devPath}
    <!-- 開発用のビルドだけ：パスを入れて開く（画面の検査で使う） -->
    <form class="devpath" onsubmit={(e) => { e.preventDefault(); session.load(path); }}>
      <input class="path" bind:value={path} placeholder="楽譜のパス" aria-label="楽譜のパス" />
      <button type="submit" class="btn s sm">パスで開く</button>
    </form>
  {/if}
  {#if err}
    <div class="scrim"></div>
    <div class="dialog" role="alertdialog" aria-labelledby="dlg-t">
      <div class="dh">
        <div class="tile"><Icon name="score" cls="i24" /></div>
        <div><div class="dt" id="dlg-t">{T.cannotOpen}</div><div class="fname">{err.file}</div></div>
      </div>
      <p class="msg">{err.error.reason}</p>
      {#if err.error.symbols.length > 0}
        <div class="symbols">
          <table class="unsup">
            <thead><tr><th>記号</th><th>位置</th></tr></thead>
            <tbody>
              {#each err.error.symbols as s}
                <tr><td>{s.name}<code>{s.element}</code></td><td>{s.measure_index === null ? "—" : `${s.measure_index + 1} 小節目`}</td></tr>
              {/each}
            </tbody>
          </table>
        </div>
      {/if}
      {#if err.error.advice}<p class="nexta">{err.error.advice}</p>{/if}
      <div class="dlg-act">
        <button type="button" class="btn s" onclick={() => (session.loadError = null)}>{T.close}<kbd>Esc</kbd></button>
      </div>
    </div>
  {/if}
</div>

<style>
  .content {
    position: relative;
  }
  .songrow {
    width: 100%;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  .songrow:not(:disabled):hover {
    background: var(--s1);
  }
  .songrow.gone {
    cursor: default;
    opacity: 0.55;
  }
  .devpath {
    position: absolute;
    left: 16px;
    bottom: 12px;
    display: flex;
    gap: 8px;
  }
  .path {
    width: 360px;
    height: 32px;
    padding: 0 10px;
    border-radius: 8px;
    border: 0;
    background: var(--s1);
    color: var(--t1);
    box-shadow: inset 0 0 0 1px var(--hl2);
    font: inherit;
    font-size: 13px;
  }
  .symbols {
    max-height: 200px;
    overflow-y: auto;
  }
</style>
