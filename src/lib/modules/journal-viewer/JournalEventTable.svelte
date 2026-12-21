<script lang="ts">
  import type { Snippet } from 'svelte';
  import Table from '../../components/ui/Table.svelte';
  import JournalSortButton from './JournalSortButton.svelte';
  import { ariaSort, sortIndicator } from './journalFormat';

  interface Column {
    key: string;
    label: string;
    width?: string;
    sortable?: boolean;
  }

  let {
    columns,
    rows,
    sortKey,
    sortAsc,
    onsort,
    row,
  }: {
    columns: Column[];
    rows: any[];
    sortKey: string;
    sortAsc: boolean;
    onsort: (key: string) => void;
    row: Snippet<[any]>;
  } = $props();
</script>

<Table class="log-table">
  <thead>
    <tr>
      {#each columns as col}
        {#if col.sortable === false}
          <th style={col.width ? `width: ${col.width};` : undefined}>{col.label}</th>
        {:else}
          <th style={col.width ? `width: ${col.width};` : undefined} aria-sort={ariaSort(col.key, sortKey, sortAsc)}>
            <JournalSortButton label={col.label} indicator={sortIndicator(col.key, sortKey, sortAsc)} onclick={() => onsort(col.key)} />
          </th>
        {/if}
      {/each}
    </tr>
  </thead>
  <tbody>
    {#each rows as item}
      <tr class="log-row" style="font-size: 12px; font-family: var(--font-mono);">
        {@render row(item)}
      </tr>
    {/each}
  </tbody>
</Table>

<style>
  :global(.log-table) {
    width: 100%;
    border-collapse: collapse;
  }
  :global(.log-table table) {
    table-layout: fixed;
    width: 100%;
  }
  :global(.log-table thead th) {
    position: sticky !important;
    top: 0 !important;
    z-index: 20 !important;
  }
  .log-row {
    border-bottom: 1px solid var(--color-border-subtle);
  }
  .log-row:hover { background: var(--color-bg-hover); }
  .log-row:focus-visible {
    outline: 2px solid var(--color-accent);
    outline-offset: -2px;
  }
  .log-row :global(td) {
    vertical-align: top;
  }
</style>
