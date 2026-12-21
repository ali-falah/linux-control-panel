<script lang="ts">
  import { highlightSegments } from '../../utils/highlight.ts';

  let { text, query }: { text: string; query: string } = $props();
</script>

{#each highlightSegments(text, query) as seg, i (i)}{#if seg.hit}<mark class="hl">{seg.text}</mark>{:else}{seg.text}{/if}{/each}

<style>
  .hl {
    background: var(--color-accent-muted);
    color: var(--color-text-primary);
    border-radius: 3px;
    padding: 0 2px;
  }
</style>
