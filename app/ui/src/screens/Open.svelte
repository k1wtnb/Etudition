<script lang="ts">
// 起動・曲の選択の画面（ボードの 02・03・04）。ファイルの選択とドロップ、最近の曲は T7 で足す。
import { session } from "../lib/session.svelte";
import { T } from "../lib/words";
import Icon from "../parts/Icon.svelte";

let path = $state(session.scorePath);
const err = $derived(session.loadError);
</script>

<div class="tb"><div class="l"><span class="word">Etudition</span></div></div>
<div class="content">
  <div class="launch">
    <div class="empty">
      <div class="tile"><Icon name="score" cls="i28" /></div>
      <form class="pathrow" onsubmit={(e) => { e.preventDefault(); session.load(path); }}>
        <input class="path" bind:value={path} placeholder="楽譜のパス" aria-label="楽譜のパス" />
        <button type="submit" class="btn p">{T.openScore}</button>
      </form>
      <div class="cap">{T.formats}</div>
    </div>
  </div>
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
  .pathrow {
    display: flex;
    gap: 8px;
  }
  .path {
    width: 420px;
    height: 40px;
    padding: 0 12px;
    border-radius: 10px;
    border: 0;
    background: var(--s1);
    color: var(--t1);
    box-shadow: inset 0 0 0 1px var(--hl2);
    font: inherit;
  }
  .symbols {
    max-height: 200px;
    overflow-y: auto;
  }
</style>
