<script lang="ts">
// 画面の切り替え（仕様書 8-1）。練習の流れと楽譜は session が持ち、画面の部品はそれを描く。
import { keyAction } from "./lib/keys";
import { session } from "./lib/session.svelte";
import Sprite from "./parts/Sprite.svelte";
import Open from "./screens/Open.svelte";
import Practice from "./screens/Practice.svelte";
import Prep from "./screens/Prep.svelte";
import Result from "./screens/Result.svelte";
import Review from "./screens/Review.svelte";

// キーボードの近道（C2）。押したキーの既定の働き（ボタンの Space、窓の送り）は止めて、2 回動かないようにする
function onKey(e: KeyboardEvent) {
  const t = e.target as HTMLElement | null;
  const inInput =
    !!t &&
    (t.tagName === "INPUT" ||
      t.tagName === "TEXTAREA" ||
      t.tagName === "SELECT" ||
      t.isContentEditable);
  const n = session.items.length;
  const a = keyAction(
    { key: e.key, ctrl: e.ctrlKey || e.metaKey, inInput },
    {
      screen: session.screen,
      dialog: session.loadError !== null,
      canStart: session.canStart,
      canReview: n > 0,
      canPrev: session.selected > 0,
      canNext: session.selected < n - 1,
    },
  );
  if (a === null) return;
  e.preventDefault();
  switch (a) {
    case "start":
      session.start();
      break;
    case "stop":
      session.stop();
      break;
    case "close":
      session.loadError = null;
      break;
    case "tempoUp":
      session.setTempo(session.bpm + 1);
      break;
    case "tempoDown":
      session.setTempo(session.bpm - 1);
      break;
    case "review":
      session.toReview(0);
      break;
    case "prev":
      session.select(session.selected - 1);
      break;
    case "next":
      session.select(session.selected + 1);
      break;
    case "open":
      session.openScore();
      break;
  }
}
</script>

<svelte:window onkeydown={onKey} />

<Sprite />
<div class="app">
  {#if session.screen === "open"}
    <Open />
  {:else if session.screen === "prep"}
    <Prep />
  {:else if session.screen === "practice"}
    <Practice />
  {:else if session.screen === "review"}
    <Review />
  {:else}
    <Result />
  {/if}
</div>
