<script lang="ts">
  import { Terminal, Layers } from '@lucide/svelte';
  import Badge from '../../components/ui/Badge.svelte';
  import EmptyState from '../../components/ui/EmptyState.svelte';
  import HighlightedText from './HighlightedText.svelte';
  import JournalEventTable from './JournalEventTable.svelte';
  import JournalLoadingState from './JournalLoadingState.svelte';
  import JournalNote from './JournalNote.svelte';
  import JournalTableFooter from './JournalTableFooter.svelte';

  let {
    auditLogs,
    filteredAuditLogs,
    loadingAudit,
    auditError,
    hasActiveSearch,
    searchQuery,
    auditTruncated,
    auditTotal,
    auditSortKey,
    auditSortAsc,
    onSort,
    onClearSearch,
    onRefresh,
  }: {
    auditLogs: any[];
    filteredAuditLogs: any[];
    loadingAudit: boolean;
    auditError: string;
    hasActiveSearch: boolean;
    searchQuery: string;
    auditTruncated: boolean;
    auditTotal: number;
    auditSortKey: string;
    auditSortAsc: boolean;
    onSort: (key: string) => void;
    onClearSearch: () => void;
    onRefresh: () => void;
  } = $props();

  const columns = [
    { key: 'timestamp', label: 'Time', width: '150px' },
    { key: 'user', label: 'User', width: '110px' },
    { key: 'command', label: 'Command' },
    { key: 'cwd', label: 'CWD' },
    { key: 'result', label: 'Result', width: '90px' },
  ];

  let footerCountText = $derived.by(() => {
    if (hasActiveSearch) {
      return `${filteredAuditLogs.length.toLocaleString()} matches · ${auditLogs.length.toLocaleString()} loaded`;
    }
    if (auditTotal) {
      return `${auditLogs.length.toLocaleString()} of ${auditTotal.toLocaleString()} events`;
    }
    return `${auditLogs.length.toLocaleString()} events`;
  });
</script>

{#snippet row(ev: any)}
  <td style="width: 150px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; color: var(--color-text-muted);" title={ev.timestamp}>{ev.timestamp}</td>
  <td style="font-weight: 600; color: var(--color-text-primary);">
    <HighlightedText text={ev.user} query={searchQuery} />
  </td>
  <td style="color: var(--color-accent); max-width: 320px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap;" title={ev.command}>
    <HighlightedText text={ev.command} query={searchQuery} />
  </td>
  <td style="color: var(--color-text-secondary); max-width: 200px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap;" title={ev.cwd}>
    <HighlightedText text={ev.cwd} query={searchQuery} />
  </td>
  <td>
    <Badge variant={ev.result === 'Success' ? 'success' : 'error'}>
      {ev.result}
    </Badge>
  </td>
{/snippet}

{#if filteredAuditLogs.length === 0}
  {#if loadingAudit}
    <JournalLoadingState label="Fetching command logs…" />
  {:else if auditError}
    <!-- the alert above already states the failure, with a Retry -->
  {:else if hasActiveSearch}
    <EmptyState
      icon={Terminal}
      title="No Matching Commands"
      description={`No audit commands matched "${searchQuery}" in the selected time range. Widen the range or clear the search.`}
      actionLabel="Clear Search"
      onAction={onClearSearch}
    />
  {:else}
    <EmptyState
      icon={Terminal}
      title="No Commands in Selected Range"
      description="No audited commands were recorded for the current time range. Try a wider range."
      actionLabel="Refresh"
      onAction={onRefresh}
    />
  {/if}
{:else}
  {#if auditTruncated}
    <JournalNote text={`Showing the newest ${auditLogs.length} of ${auditTotal} audit events in this range.`} />
  {/if}
  <JournalEventTable
    {columns}
    rows={filteredAuditLogs}
    sortKey={auditSortKey}
    sortAsc={auditSortAsc}
    onsort={onSort}
    {row}
  />
  <!-- Table footer: counts, matching the journal tab -->
  {#if !loadingAudit && filteredAuditLogs.length > 0}
    <JournalTableFooter
      icon={Layers}
      countText={footerCountText}
      secondaryText={auditTruncated ? 'newest entries only' : undefined}
    />
  {/if}
{/if}
