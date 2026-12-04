<script lang="ts">
// 起動・曲の選択の画面（ボードの 02・03）。ファイルの選択とドロップ、最近の曲は T7 で足す。
import { session } from "../lib/session.svelte";
import Icon from "../parts/Icon.svelte";

let path = $state(session.scorePath);
</script>

<div class="tb"><div class="l"><span class="word">Etudition</span></div></div>
<div class="content">
  <div class="launch">
    <div class="empty">
      <div class="tile"><Icon name="score" cls="i28" /></div>
      <form class="pathrow" onsubmit={(e) => { e.preventDefault(); session.load(path); }}>
        <input class="path" bind:value={path} placeholder="楽譜のパス" aria-label="楽譜のパス" />
        <button type="submit" class="btn p">楽譜を開く</button>
      </form>
      <div class="cap">MusicXML（.musicxml、.mxl）</div>
      {#if session.message}<p class="err" role="alert">{session.message}</p>{/if}
    </div>
  </div>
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
  .err {
    margin: 16px 0 0;
    max-width: 560px;
    color: var(--pitch);
    font-size: 13px;
  }
</style>
