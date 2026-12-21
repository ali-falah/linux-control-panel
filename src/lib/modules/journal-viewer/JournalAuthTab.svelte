<script lang="ts">
  import { ShieldCheck, Layers } from '@lucide/svelte';
  import Badge from '../../components/ui/Badge.svelte';
  import EmptyState from '../../components/ui/EmptyState.svelte';
  import HighlightedText from './HighlightedText.svelte';
  import JournalEventTable from './JournalEventTable.svelte';
  import JournalLoadingState from './JournalLoadingState.svelte';
  import JournalNote from './JournalNote.svelte';
  import JournalTableFooter from './JournalTableFooter.svelte';

  let {
    authEvents,
    filteredAuthEvents,
    loadingAuth,
    authError,
    hasActiveSearch,
    searchQuery,
    authTruncated,
    authTotal,
    authSortKey,
    authSortAsc,
    onSort,
    onClearSearch,
    onRefresh,
  }: {
    authEvents: any[];
    filteredAuthEvents: any[];
    loadingAuth: boolean;
    authError: string;
    hasActiveSearch: boolean;
    searchQuery: string;
    authTruncated: boolean;
    authTotal: number;
    authSortKey: string;
    authSortAsc: boolean;
    onSort: (key: string) => void;
    onClearSearch: () => void;
    onRefresh: () => void;
  } = $props();

  const columns = [
    { key: 'timestamp', label: 'Time', width: '150px' },
    { key: 'user', label: 'User', width: '110px' },
    { key: 'event_type', label: 'Event Type', width: '115px' },
    { key: 'source_ip', label: 'Source IP', width: '130px' },
    { key: 'result', label: 'Result', width: '90px' },
    { key: 'details', label: 'Details', sortable: false },
  ];

  let footerCountText = $derived.by(() => {
    if (hasActiveSearch) {
      return `${filteredAuthEvents.length.toLocaleString()} matches · ${authEvents.length.toLocaleString()} loaded`;
    }
    if (authTotal) {
      return `${authEvents.length.toLocaleString()} of ${authTotal.toLocaleString()} events`;
    }
    return `${authEvents.length.toLocaleString()} events`;
  });
</script>

{#snippet row(ev: any)}
  <td style="width: 150px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; color: var(--color-text-muted);" title={ev.timestamp}>{ev.timestamp}</td>
  <td style="font-weight: 600; color: var(--color-text-primary);">
    <HighlightedText text={ev.user} query={searchQuery} />
  </td>
  <td>
    <Badge variant={ev.event_type.includes('SSH') ? 'info' : (ev.event_type.includes('Sudo') ? 'warning' : 'muted')}>
      <HighlightedText text={ev.event_type} query={searchQuery} />
    </Badge>
  </td>
  <td style="color: var(--color-text-secondary);">
    <HighlightedText text={ev.source_ip} query={searchQuery} />
  </td>
  <td>
    <Badge variant={ev.result === 'Success' ? 'success' : 'error'}>
      {ev.result}
    </Badge>
  </td>
  <td style="color: var(--color-text-secondary); max-width: 400px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap;" title={ev.details}>
    <HighlightedText text={ev.details} query={searchQuery} />
  </td>
{/snippet}

{#if filteredAuthEvents.length === 0}
  {#if loadingAuth}
    <JournalLoadingState label="Fetching authentication logs…" />
  {:else if authError}
    <!-- the alert above already states the failure, with a Retry -->
  {:else if hasActiveSearch}
    <EmptyState
      icon={ShieldCheck}
      title="No Matching Auth Events"
      description={`No authentication events matched "${searchQuery}" in the selected time range. Widen the range or clear the search.`}
      actionLabel="Clear Search"
      onAction={onClearSearch}
    />
  {:else}
    <EmptyState
      icon={ShieldCheck}
      title="No Auth Events in Selected Range"
      description="No authentication events were recorded for the current time range. Try a wider range."
      actionLabel="Refresh"
      onAction={onRefresh}
    />
  {/if}
{:else}
  {#if authTruncated}
    <JournalNote text={`Showing the newest ${authEvents.length} of ${authTotal} auth events in this range.`} />
  {/if}
  <JournalEventTable
    {columns}
    rows={filteredAuthEvents}
    sortKey={authSortKey}
    sortAsc={authSortAsc}
    onsort={onSort}
    {row}
  />
  <!-- Table footer: counts, matching the journal tab -->
  {#if !loadingAuth && filteredAuthEvents.length > 0}
    <JournalTableFooter
      icon={Layers}
      countText={footerCountText}
      secondaryText={authTruncated ? 'newest entries only' : undefined}
    />
  {/if}
{/if}
