<script lang="ts">
import { session } from "./lib/session.svelte";
// 画面の切り替え（仕様書 8-1）。練習の流れと楽譜は session が持ち、画面の部品はそれを描く。
import Sprite from "./parts/Sprite.svelte";
import Open from "./screens/Open.svelte";
import Practice from "./screens/Practice.svelte";
import Prep from "./screens/Prep.svelte";
import Result from "./screens/Result.svelte";
</script>

<Sprite />
<div class="app">
  {#if session.screen === "open"}
    <Open />
  {:else if session.screen === "prep"}
    <Prep />
  {:else if session.screen === "practice"}
    <Practice />
  {:else}
    <Result />
  {/if}
</div>
