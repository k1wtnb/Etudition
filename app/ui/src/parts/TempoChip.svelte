<script lang="ts">
// テンポの表示（「♩ = 80」。拍の音符で示す。Q-29）。
import { beatSymbol } from "../lib/present";
import { session } from "../lib/session.svelte";
</script>

<span class="tchip"><span class="sym">{beatSymbol(session.beat)}</span> = {session.bpm}</span>

<style>
  .sym {
    font-family: "Segoe UI Symbol", "Noto Music", serif;
  }
</style>
