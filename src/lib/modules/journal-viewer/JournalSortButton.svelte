<script lang="ts">
  let {
    label,
    indicator,
    onclick,
  }: {
    label: string;
    indicator: string;
    onclick: () => void;
  } = $props();
</script>

<button type="button" class="journal-sort-btn" {onclick}>{label} <span aria-hidden="true">{indicator}</span></button>

<style>
  .journal-sort-btn {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    width: 100%;
    padding: 0;
    background: transparent;
    border: none;
    color: inherit;
    font: inherit;
    text-transform: inherit;
    letter-spacing: inherit;
    cursor: pointer;
    text-align: inherit;
  }
  .journal-sort-btn:hover { color: var(--color-text-primary); }
</style>
