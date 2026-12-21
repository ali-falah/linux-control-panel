<script lang="ts">
  let { text }: { text: string } = $props();
</script>

<div class="journal-note">{text}</div>

<style>
  .journal-note {
    padding: 8px 12px;
    margin-bottom: 8px;
    border: 1px solid var(--color-border-subtle);
    border-radius: 6px;
    background: var(--color-bg-hover);
    color: var(--color-text-muted);
    font-size: 11.5px;
  }
</style>
