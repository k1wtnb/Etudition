<script lang="ts">
// 楽譜の紙。session の楽譜の要素をこの中へ移す（画面を移っても読み直さない）。
import { attachSheet } from "../lib/session.svelte";
</script>

<div class="paper"><div class="sheet-slot" use:attachSheet></div></div>
