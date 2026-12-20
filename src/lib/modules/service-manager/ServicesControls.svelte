<script lang="ts">
  import SearchBar from '../../components/ui/SearchBar.svelte';
  import FilterChips from '../../components/ui/FilterChips.svelte';
  import Button from '../../components/ui/Button.svelte';
  import { Plus, RefreshCw, Server, User } from '@lucide/svelte';

  type StatusFilter = 'all' | 'active' | 'failed';

  let {
    userScope = $bindable(false),
    filter = $bindable(''),
    filteredCount,
    totalCount,
    statusFilter = $bindable('all'),
    statusCounts,
    refreshing,
    onrefresh,
    onnewservice,
  }: {
    userScope?: boolean;
    filter?: string;
    filteredCount: number;
    totalCount: number;
    statusFilter?: StatusFilter;
    statusCounts: Record<StatusFilter, number>;
    refreshing: boolean;
    onrefresh: () => void;
    onnewservice: () => void;
  } = $props();

  const statusFilters: ReadonlyArray<{ id: StatusFilter; label: string }> = [
    { id: 'all', label: 'All' },
    { id: 'active', label: 'Active' },
    { id: 'failed', label: 'Failed' },
  ];
</script>

<!-- Filter & search row: Search on Left, Tabs & Action on Right -->
<div class="controls-row">
  <button
    class="scope-toggle-btn"
    class:active={userScope}
    onclick={() => { userScope = !userScope; }}
    title={userScope ? "Viewing User Services (--user). Click to switch to System Services." : "Viewing System Services. Click to switch to User Services."}
  >
    {#if userScope}
      <User size={11} />
      <span>User Scope</span>
    {:else}
      <Server size={11} />
      <span>System Scope</span>
    {/if}
  </button>

  <SearchBar
    bind:value={filter}
    count={filteredCount}
    total={totalCount}
    placeholder="Filter services by name or description…"
    ariaLabel="Filter services"
    style="min-width:260px; max-width:380px; margin:0;"
  />

  <div class="header-spacer"></div>

  <div style="display:flex; align-items:center; gap:10px;">
    <FilterChips
      options={statusFilters.map(option => ({ ...option, count: statusCounts[option.id] }))}
      bind:value={statusFilter}
      label="Filter services by state"
    />

    <button
      type="button"
      class="header-refresh-btn"
      class:refreshing
      disabled={refreshing}
      onclick={onrefresh}
      title={refreshing ? "Refreshing data…" : "Refresh"}
    >
      <RefreshCw size={12} class={refreshing ? 'spin-refresh' : ''} />
      <span>{refreshing ? 'Refreshing…' : 'Refresh'}</span>
    </button>

    <Button
      variant="primary"
      size="sm"
      onclick={onnewservice}
      title="Create a new systemd service unit file"
    >
      <Plus size={14} />
      <span>New Service</span>
    </Button>
  </div>
</div>

<style>
  .header-spacer {
    flex: 1;
  }
  .scope-toggle-btn {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    height: 28px;
    padding: 0 10px;
    font-size: 11px;
    font-weight: 600;
    white-space: nowrap;
    border-radius: 6px;
    border: 1px solid var(--color-border);
    background: var(--color-bg-card);
    color: var(--color-text-secondary);
    cursor: pointer;
    transition: all 0.15s ease;
  }
  .scope-toggle-btn:hover {
    border-color: var(--color-border-hover);
    color: var(--color-text-primary);
  }
  .scope-toggle-btn.active {
    background: var(--color-accent-muted);
    border-color: var(--color-accent);
    color: var(--color-accent);
  }
  .scope-toggle-btn:focus-visible {
    outline: 2px solid var(--color-accent);
    outline-offset: 1px;
  }
</style>
