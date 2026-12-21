<script lang="ts">
  import { X } from '@lucide/svelte';
  import Select from '../../components/ui/Select.svelte';
  import Button from '../../components/ui/Button.svelte';
  import SearchBar from '../../components/ui/SearchBar.svelte';
  import DatePicker from '../../components/ui/DatePicker.svelte';
  import type { JournalTab } from './types';

  let {
    activeTab,
    searchQuery = $bindable(''),
    hasActiveSearch,
    activeLogsCount,
    totalLogsCount,
    currentUnitFilter = $bindable(''),
    timeRange = $bindable('1'),
    customRangeLabel,
    customRangeValid,
    customStartDate = $bindable(''),
    customStartTime = $bindable('00:00'),
    customEndDate = $bindable(''),
    customEndTime = $bindable('23:59'),
    showCustomPopover = $bindable(false),
    popoverContainer = $bindable<HTMLDivElement | null>(null),
    filterPriority = $bindable('all'),
    journalUserScope = $bindable(false),
    journalCurrentBoot = $bindable(false),
    isLiveFollowing,
    onRangeChange,
    onApplyCustomRange,
    onCancelCustomRange,
    onClearUnit,
    onFetchLogs,
    onToggleLive,
  }: {
    activeTab: JournalTab;
    searchQuery?: string;
    hasActiveSearch: boolean;
    activeLogsCount: number;
    totalLogsCount: number;
    currentUnitFilter?: string;
    timeRange?: string;
    customRangeLabel: string;
    customRangeValid: boolean;
    customStartDate?: string;
    customStartTime?: string;
    customEndDate?: string;
    customEndTime?: string;
    showCustomPopover?: boolean;
    popoverContainer?: HTMLDivElement | null;
    filterPriority?: string;
    journalUserScope?: boolean;
    journalCurrentBoot?: boolean;
    isLiveFollowing: boolean;
    onRangeChange: () => void;
    onApplyCustomRange: () => void;
    onCancelCustomRange: () => void;
    onClearUnit: () => void;
    onFetchLogs: () => void;
    onToggleLive: () => void;
  } = $props();
</script>

<div class="controls-row log-controls">
  <div class="log-search-wrap">
    <SearchBar
      bind:value={searchQuery}
      count={hasActiveSearch ? activeLogsCount : undefined}
      total={hasActiveSearch ? totalLogsCount : undefined}
      placeholder={activeTab === 'auth' ? 'Search auth events…' : activeTab === 'audit' ? 'Search audit commands…' : activeTab === 'threats' ? 'Search threats…' : 'Search logs…'}
      ariaLabel="Search journal logs"
      style="width: 100%;"
    />
  </div>

  {#if currentUnitFilter}
    <div class="log-unit-chip">
      <span>Unit: <strong>{currentUnitFilter}</strong></span>
      <button
        type="button"
        onclick={onClearUnit}
        title="Clear unit filter"
        aria-label="Clear unit filter"
      >
        <X size={12} />
      </button>
    </div>
  {/if}

  <div class="tab-actions">
    <div class="custom-range-container">
      <Select class="log-range-select {timeRange === 'custom' ? 'is-custom' : ''}" size="sm" bind:value={timeRange} onchange={onRangeChange}>
        <option value="1">Last 24 Hours</option>
        <option value="3">Last 3 Days</option>
        <option value="7">Last 7 Days</option>
        <option value="30">Last 30 Days</option>
        <option value="custom">{customRangeLabel}</option>
      </Select>

      {#if timeRange === 'custom' && showCustomPopover}
        <div bind:this={popoverContainer} class="custom-range-popover">
          <div class="popover-row">
            <span class="popover-label">From</span>
            <DatePicker bind:value={customStartDate} placeholder="Start date" />
            <input
              type="time"
              bind:value={customStartTime}
              class="log-dt"
            />
          </div>
          <div class="popover-row" style="margin-top: 10px;">
            <span class="popover-label">To</span>
            <DatePicker bind:value={customEndDate} placeholder="End date" />
            <input
              type="time"
              bind:value={customEndTime}
              class="log-dt"
            />
          </div>
          <div class="popover-actions">
            <button
              type="button"
              class="popover-btn apply-btn"
              disabled={!customRangeValid}
              onclick={onApplyCustomRange}
            >
              Apply
            </button>
            <button
              type="button"
              class="popover-btn cancel-btn"
              onclick={onCancelCustomRange}
            >
              Cancel
            </button>
          </div>
        </div>
      {/if}
    </div>

    {#if activeTab === 'journal'}
      <Select
        class="log-level-select"
        bind:value={filterPriority}
        onchange={onFetchLogs}
        ariaLabel="Journal level"
        size="sm"
      >
        <option value="all">All Levels</option>
        <option value="3">Error+</option>
        <option value="4">Warning+</option>
        <option value="6">Info+</option>
      </Select>

      <Button
        variant={journalCurrentBoot ? 'primary' : 'ghost'}
        size="sm"
        aria-pressed={journalCurrentBoot}
        onclick={() => { journalCurrentBoot = !journalCurrentBoot; onFetchLogs(); }}
        title="Restrict the journal to the current boot"
      >
        This boot
      </Button>
      <Button
        variant={journalUserScope ? 'primary' : 'ghost'}
        size="sm"
        aria-pressed={journalUserScope}
        onclick={() => { journalUserScope = !journalUserScope; onFetchLogs(); }}
        title="Show the current user's journal (journalctl --user)"
      >
        User journal
      </Button>
      <Button
        variant={isLiveFollowing ? 'primary' : 'ghost'}
        size="sm"
        aria-pressed={isLiveFollowing}
        onclick={onToggleLive}
        title={isLiveFollowing ? 'Streaming new logs in real-time (Click to pause)' : 'Follow new logs in real-time'}
      >
        <span class="live-status-dot {isLiveFollowing ? 'pulsing' : ''}"></span>
        <span>Live</span>
      </Button>
    {/if}
  </div>
</div>

<style>
  /* ── Journal controls row ───────────────────────────── */
  .log-controls {
    /* .controls-row supplies layout + spacing; the viewer's gap already owns
       the distance to the table, so the shared row's margin is neutralised. */
    margin-bottom: 0;
  }
  .log-search-wrap {
    flex: 1 1 260px;
    min-width: 220px;
    max-width: 400px;
  }
  .log-unit-chip {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 2px 8px;
    background: var(--color-accent-muted);
    border: 1px solid var(--color-accent);
    border-radius: 6px;
    font-size: 11.5px;
    color: var(--color-accent);
    flex-shrink: 0;
  }
  .log-unit-chip button {
    background: transparent;
    border: none;
    color: inherit;
    cursor: pointer;
    padding: 0;
    display: flex;
    align-items: center;
  }
  @media (max-width: 1200px) {
    .log-search-wrap { flex: 1 1 100%; max-width: none; }
    .log-controls .tab-actions { flex: 0 0 auto; justify-content: flex-start; }
  }
  @media (max-width: 900px) {
    .log-controls .tab-actions { width: 100%; }
  }
  /* Date / time inputs */
  .log-dt {
    background: var(--color-bg-input);
    border: 1px solid var(--color-border);
    border-radius: 6px;
    outline: none;
    color: var(--color-text-secondary);
    font-size: 12px;
    font-family: var(--font-sans);
    padding: 4px 8px;
    height: 28px;
    box-sizing: border-box;
  }
  .log-dt::-webkit-calendar-picker-indicator {
    opacity: 0.45;
    cursor: pointer;
  }
  :global(html:not(.light-mode)) .log-dt::-webkit-calendar-picker-indicator {
    filter: invert(1);
  }
  .log-dt::-webkit-calendar-picker-indicator:hover { opacity: 0.9; }
  /* Custom Range Popover */
  .custom-range-container {
    position: relative;
    display: inline-block;
  }
  .custom-range-popover {
    position: absolute;
    top: calc(100% + 6px);
    right: 0;
    z-index: 100;
    width: 310px;
    background: var(--color-bg-popover, var(--color-bg-card));
    border: 1px solid var(--color-border);
    border-radius: 8px;
    padding: 14px;
    box-shadow: 0 10px 25px -5px rgba(0, 0, 0, 0.25);
  }
  .popover-row {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .popover-label {
    font-size: 10px;
    font-weight: 700;
    text-transform: uppercase;
    color: var(--color-text-muted);
    letter-spacing: 0.5px;
  }
  /* Time input sits below the DatePicker trigger inside a popover row */
  .popover-row .log-dt {
    width: 100%;
    box-sizing: border-box;
  }
  .popover-actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 14px;
    border-top: 1px solid var(--color-border-subtle);
    padding-top: 10px;
  }
  .popover-btn {
    font-family: inherit;
    font-size: 11px;
    font-weight: 600;
    padding: 5px 12px;
    border-radius: 6px;
    cursor: pointer;
    border: none;
    transition: all 0.15s ease;
  }
  .apply-btn {
    background: var(--color-accent);
    color: var(--color-text-on-accent);
  }
  .apply-btn:hover:not(:disabled) {
    background: var(--color-accent);
    filter: brightness(1.08);
  }
  .apply-btn:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }
  .cancel-btn {
    background: var(--color-bg-hover);
    color: var(--color-text-secondary);
  }
  .cancel-btn:hover {
    background: var(--color-active-bg);
    color: var(--color-text-primary);
  }
  .live-status-dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--color-text-muted);
    display: inline-block;
  }
  .live-status-dot.pulsing {
    background: var(--color-success);
    box-shadow: 0 0 8px var(--color-success);
    animation: pulse-live 1.2s infinite;
  }
  @keyframes pulse-live {
    0% { transform: scale(0.95); opacity: 0.8; }
    50% { transform: scale(1.3); opacity: 1; box-shadow: 0 0 10px var(--color-success); }
    100% { transform: scale(0.95); opacity: 0.8; }
  }
  .popover-btn:focus-visible {
    outline: 2px solid var(--color-accent);
    outline-offset: 1px;
  }
  @media (prefers-reduced-motion: reduce) {
    .live-status-dot.pulsing { animation: none; }
  }
  :global(.log-range-select) {
    width: 130px;
    flex: 0 0 130px;
    transition: width 0.18s ease, flex-basis 0.18s ease;
  }
  :global(.log-range-select.is-custom) {
    width: 250px;
    flex: 0 0 250px;
  }
  @media (prefers-reduced-motion: reduce) {
    :global(.log-range-select) { transition: none; }
  }
  :global(.log-level-select) {
    width: 120px;
    flex: 0 0 120px;
  }
</style>
