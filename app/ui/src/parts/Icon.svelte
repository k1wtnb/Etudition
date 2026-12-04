<script lang="ts">
// 図記号（Sprite の symbol を参照する）。飾りなので読み上げない。
let { name, cls = "" }: { name: string; cls?: string } = $props();
</script>

<svg class="i {cls}" aria-hidden="true"><use href="#i-{name}" /></svg>
