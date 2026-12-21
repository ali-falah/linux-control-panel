<script lang="ts">
  let { label }: { label: string } = $props();
</script>

<div class="empty-state">{label}</div>

<style>
  .empty-state {
    display: flex;
    justify-content: center;
    align-items: center;
    height: 100%;
    color: var(--color-text-muted);
    font-size: 13px;
    font-family: var(--font-sans);
  }
</style>
