<script lang="ts">
// 練習中の画面（ボードの 07・08）。今の小節・拍・直近の仮判定は T4 で足す。
import { noteName } from "../lib/present";
import { session } from "../lib/session.svelte";
import Paper from "../parts/Paper.svelte";
</script>

<div class="tb">
  <div class="l"><span class="song">{session.title}</span></div>
  <div class="c"><span class="chip live"><i></i>練習中</span></div>
  <div class="r"><button type="button" class="btn s sm" onclick={() => session.stop()}>止める</button></div>
</div>
<div class="content">
  <div class="prac">
    <div class="pad"></div>
    <Paper />
    <div class="legend">
      <span class="chip">仮の判定</span>
      <span class="inp"><span class="lbl">最後の入力</span><span class="v">{session.received ? noteName(session.received.note) : "—"}</span></span>
    </div>
  </div>
</div>

<style>
  .pad {
    height: 40px;
    flex: none;
  }
</style>
