<script lang="ts">
  import { FileText, Copy, Sparkles, Layers } from '@lucide/svelte';
  import Table from '../../components/ui/Table.svelte';
  import EmptyState from '../../components/ui/EmptyState.svelte';
  import Skeleton from '../../components/Skeleton.svelte';
  import { uiStore } from '../../stores/ui.svelte.ts';
  import { aiStore } from '../../stores/aiStore.svelte.ts';
  import HighlightedText from './HighlightedText.svelte';
  import JournalTableFooter from './JournalTableFooter.svelte';
  import { formatTimestamp, getPriorityClass } from './journalFormat';

  let {
    searchQuery,
    filteredLogs,
    collapsedLogs,
    visibleLogs,
    loadedCount,
    isLoading,
    hasActiveSearch,
    currentUnitFilter,
    logTopPadding,
    logBottomPadding,
    journalTruncated,
    isLoadingOlder,
    journalFetchMs,
    journalTotalInRange,
    onLogScroll,
    onOpenLog,
    onCopyLog,
    onLoadOlder,
    onClearSearch,
    onRefresh,
  }: {
    searchQuery: string;
    filteredLogs: any[];
    collapsedLogs: any[];
    visibleLogs: any[];
    loadedCount: number;
    isLoading: boolean;
    hasActiveSearch: boolean;
    currentUnitFilter: string;
    logTopPadding: number;
    logBottomPadding: number;
    journalTruncated: boolean;
    isLoadingOlder: boolean;
    journalFetchMs: number;
    journalTotalInRange: number;
    onLogScroll: (e: Event) => void;
    onOpenLog: (log: any) => void;
    onCopyLog: (log: any) => void;
    onLoadOlder: () => void;
    onClearSearch: () => void;
    onRefresh: () => void;
  } = $props();

  let footerCountText = $derived.by(() => {
    if (hasActiveSearch) {
      return `${filteredLogs.length.toLocaleString()} matches · ${loadedCount.toLocaleString()} loaded`;
    }
    if (journalTotalInRange) {
      return `${loadedCount.toLocaleString()} of ${journalTotalInRange.toLocaleString()} entries`;
    }
    return `${loadedCount.toLocaleString()} entries`;
  });

  let footerSecondaryText = $derived.by(() => {
    if (hasActiveSearch && journalTruncated) return 'search covers loaded entries';
    if (journalFetchMs > 0) return `fetched in ${journalFetchMs} ms`;
    return undefined;
  });
</script>

{#if filteredLogs.length === 0}
  {#if isLoading}
    <div class="log-skeleton" role="status" aria-label="Loading journal entries">
      {#each [1, 2, 3, 4, 5, 6, 7, 8] as row}
        <Skeleton height="18px" borderRadius="4px" />
      {/each}
    </div>
  {:else if hasActiveSearch && collapsedLogs.length > 0}
    <EmptyState
      icon={FileText}
      title="No Matching Logs"
      description={currentUnitFilter
        ? `No log messages matched "${searchQuery}" for unit ${currentUnitFilter}. Widen the range or clear the filters.`
        : `No log messages matched "${searchQuery}". Widen the range or clear the filters.`}
      actionLabel="Clear Search"
      onAction={onClearSearch}
    />
  {:else}
    <EmptyState
      icon={FileText}
      title="No Logs in Selected Range"
      description={currentUnitFilter
        ? `No systemd journal messages found for ${currentUnitFilter} with the current time and level filters. Try a wider range.`
        : 'No systemd journal messages found for the current time and level filters.'}
      actionLabel="Refresh Logs"
      onAction={onRefresh}
    />
  {/if}
{:else}
  <Table class="log-table" onscroll={onLogScroll}>
    <thead>
      <tr>
        <th style="width: 150px;">Time</th>
        <th style="width: 180px;">Unit / Identifier</th>
        <th>Message</th>
        <th style="width: 96px;">Actions</th>
      </tr>
    </thead>
    <tbody>
      {#if logTopPadding > 0}
        <tr style="height: {logTopPadding}px; padding: 0; margin: 0; border: none !important; line-height: 0; font-size: 0; pointer-events: none;"><td colspan="4" style="padding: 0; margin: 0; border: none !important; height: {logTopPadding}px; line-height: 0; font-size: 0;"></td></tr>
      {/if}
      {#each visibleLogs as log (log._unique_id || log.__REALTIME_TIMESTAMP + (log._SYSTEMD_UNIT || '') + (log.MESSAGE || ''))}
        {@const unit = log._SYSTEMD_UNIT || log.SYSLOG_IDENTIFIER || 'kernel'}
        {@const hasMsg = Boolean(log.MESSAGE && String(log.MESSAGE).trim())}
        <tr
          class="log-row {getPriorityClass(log.PRIORITY)}"
          role="button"
          tabindex="0"
          aria-label={`Open details for ${unit}`}
          onclick={() => onOpenLog(log)}
          onkeydown={(e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); onOpenLog(log); } }}
          style="cursor: pointer;"
        >
          <td class="col-time" style="white-space: nowrap; color: var(--color-text-muted); font-size: 12px; font-family: var(--font-mono);">{formatTimestamp(log.__REALTIME_TIMESTAMP)}</td>
          <td class="col-unit" title={unit} style="font-weight: 600; font-size: 12px; font-family: var(--font-mono); max-width: 200px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap;">
            <HighlightedText text={unit} query={searchQuery} />
          </td>
          <td class="col-msg" style="color: var(--color-text-secondary); font-size: 12px; font-family: var(--font-mono);">
            <HighlightedText text={log.MESSAGE} query={searchQuery} />
            {#if (log.count ?? 1) > 1}
              <span class="repeat-badge">×{log.count}</span>
            {/if}
          </td>
          <td style="text-align: right; white-space: nowrap;" onclick={(e) => e.stopPropagation()}>
            <div style="display: inline-flex; align-items: center; gap: 4px;">
              <button
                type="button"
                class="btn btn-ghost btn-sm"
                onclick={(e) => { e.stopPropagation(); onCopyLog(log); }}
                title="Copy log entry to clipboard"
              >
                <Copy size={11} />
              </button>
              {#if uiStore.advancedFeatures && aiStore.enabled}
                <button
                  type="button"
                  class="btn btn-outline btn-sm"
                  disabled={!hasMsg}
                  onclick={(e) => { e.stopPropagation(); hasMsg && aiStore.diagnoseLogError(String(log.MESSAGE), unit); }}
                  title={hasMsg ? "Diagnose log message with AI" : "Cannot diagnose empty log message"}
                  style="display: inline-flex; align-items: center; gap: 4px; opacity: {hasMsg ? 1 : 0.4}; cursor: {hasMsg ? 'pointer' : 'not-allowed'};"
                >
                  <Sparkles size={11} style="color:var(--color-accent);" /> Diagnose
                </button>
              {/if}
            </div>
          </td>
        </tr>
      {/each}
      {#if logBottomPadding > 0}
        <tr style="height: {logBottomPadding}px; padding: 0; margin: 0; border: none !important; line-height: 0; font-size: 0; pointer-events: none;"><td colspan="4" style="padding: 0; margin: 0; border: none !important; height: {logBottomPadding}px; line-height: 0; font-size: 0;"></td></tr>
      {/if}
    </tbody>
  </Table>
  <!-- Table footer: entry count, fetch time, and paging for older entries -->
  {#if !isLoading && loadedCount > 0}
    <JournalTableFooter
      icon={Layers}
      countText={footerCountText}
      countTitle={hasActiveSearch ? 'Search covers the loaded entries only' : ''}
      secondaryText={footerSecondaryText}
      actionLabel={journalTruncated ? 'Load older entries' : undefined}
      actionTitle="Load the next batch of older entries"
      actionDisabled={isLoadingOlder}
      actionLoading={isLoadingOlder}
      onAction={onLoadOlder}
    />
  {/if}
{/if}

<style>
  .log-skeleton {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 16px;
  }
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
  .log-row td {
    vertical-align: top;
  }
  .col-time {
    width: 155px;
    color: var(--color-text-muted);
    white-space: nowrap;
  }
  .col-unit {
    width: 145px;
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .col-msg {
    color: var(--color-text-secondary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .log-table .col-msg {
    white-space: nowrap;
  }
  /* Priority Colors (Dark Mode Default) */
  .log-error .col-msg { color: #ff7b72; font-weight: 500; }
  .log-error .col-unit { color: #f87171 !important; }
  .log-warn .col-msg { color: #fbbf24; }
  .log-warn .col-unit { color: #f59e0b !important; }
  .log-info .col-msg { color: #38bdf8; }
  .log-info .col-unit { color: #38bdf8 !important; }
  .log-debug .col-msg { color: #94a3b8; }
  .log-debug .col-unit { color: #94a3b8 !important; }
  /* Priority Colors for Light Mode */
  :global(html.light-mode) .log-error .col-unit { color: #dc2626 !important; }
  :global(html.light-mode) .log-warn .col-unit { color: #d97706 !important; }
  :global(html.light-mode) .log-info .col-unit { color: #0284c7 !important; }
  :global(html.light-mode) .log-debug .col-unit { color: #64748b !important; }
  :global(html.light-mode) .log-error .col-msg { color: #dc2626; }
  :global(html.light-mode) .log-warn .col-msg { color: #b45309; }
  :global(html.light-mode) .log-info .col-msg { color: #334155; }
  :global(html.light-mode) .log-debug .col-msg { color: #64748b; }
  .repeat-badge {
    background: var(--color-bg-hover);
    color: var(--color-text-secondary);
    border-radius: 4px;
    padding: 1px 5px;
    font-size: 10px;
    margin-left: 8px;
    font-weight: bold;
    display: inline-block;
  }
  .log-row.log-error {
    border-left: 5px solid var(--color-error);
  }
  .log-row.log-warn {
    border-left: 5px solid var(--color-warning);
  }
  .log-row.log-info {
    border-left: 5px solid var(--color-accent);
  }
  .log-row.log-debug {
    border-left: 5px solid var(--color-border);
  }
</style>
