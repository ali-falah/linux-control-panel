<script lang="ts">
  import { LayoutDashboard, Package, Pause, Play, RefreshCw } from '@lucide/svelte';
  import Button from '../../components/ui/Button.svelte';
  import { uiStore } from '../../stores/ui.svelte.ts';
  import { formatShortDate } from './dashboardFormat';

  let {
    headerSubtitle,
    headerSubtitleTooltip,
    lastDashboardCheck,
    lastSystemUpdate,
    systemStatsError,
    liveUpdates,
    refreshing,
    toggleLiveUpdates,
    fetchData,
  }: {
    headerSubtitle: string;
    headerSubtitleTooltip: string;
    lastDashboardCheck: Date | null;
    lastSystemUpdate: string;
    systemStatsError: boolean;
    liveUpdates: boolean;
    refreshing: boolean;
    toggleLiveUpdates: () => void;
    fetchData: () => void;
  } = $props();
</script>

  <!-- 1. Page Header (Fixed) -->
  <div class="dashboard-header-fixed">
    <div class="dashboard-header-row">
      <div class="dashboard-header-left">
        <h1 class="dashboard-title">System Overview</h1>
        <p class="dashboard-subtitle" title={headerSubtitleTooltip}>
          {headerSubtitle}{lastDashboardCheck ? ` · updated ${lastDashboardCheck.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })}` : ''}{systemStatsError ? ' · update failed' : ''}
        </p>
      </div>
      <div class="header-actions-group">
        <Button variant="ghost" size="sm" onclick={() => uiStore.navigateTo('app-manager')} title="Manage installed applications">
          <LayoutDashboard size={13} />
          <span>Applications</span>
        </Button>
        <Button
          variant="primary"
          size="sm"
          onclick={() => uiStore.navigateTo('dnf-history')}
          title={lastSystemUpdate ? `Open the update manager — last package sync ${formatShortDate(lastSystemUpdate)}` : 'Open the update manager'}
        >
          <Package size={13} />
          <span>{uiStore.availableUpdatesCount > 0 ? `${uiStore.availableUpdatesCount} updates` : 'Updates'}</span>
        </Button>
        <Button
          variant="ghost"
          size="sm"
          onclick={toggleLiveUpdates}
          disabled={refreshing}
          title={liveUpdates ? 'Pause live updates' : 'Resume live updates'}
          aria-label={liveUpdates ? 'Pause live updates' : 'Resume live updates'}
        >
          {#if refreshing}
            <RefreshCw size={13} class="animate-spin-slow" />
          {:else if liveUpdates}
            <Pause size={13} />
          {:else}
            <Play size={13} />
          {/if}
        </Button>
        <button class="header-refresh-btn"
          onclick={() => fetchData()}
          disabled={refreshing}
          title="Refresh telemetry"
          aria-label="Refresh telemetry"
        >
          <RefreshCw size={13} class={refreshing ? 'animate-spin-slow' : ''} />
        </button>
      </div>
    </div>
  </div>

<style>
    .dashboard-header-fixed {
    flex-shrink: 0;
    padding: 14px 24px 12px 24px;
    background: var(--color-bg-base);
    border-bottom: 1px solid var(--color-border);
    z-index: 20;
    width: 100%;
    max-width: 100%;
    box-sizing: border-box;
  }

  .dashboard-header-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    width: 100%;
  }

  .dashboard-header-left {
    display: flex;
    flex-direction: column;
    gap: 3px;
    /* let the subtitle truncate instead of pushing the action buttons off-screen */
    flex: 1 1 auto;
    min-width: 0;
  }

  .dashboard-title {
    font-size: 19px;
    font-weight: 700;
    color: var(--color-text-primary);
    margin: 0;
    line-height: 1.2;
    letter-spacing: -0.01em;
  }

  .dashboard-subtitle {
    font-size: 12.5px;
    color: var(--color-text-muted);
    margin: 0;
    line-height: 1.3;
    /* keep the header on one line — the full facts live in the tooltip */
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .header-actions-group {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-shrink: 0;
  }

  @media (max-width: 620px) {
    .dashboard-header-fixed { padding: 12px 14px; }
    .dashboard-header-row { align-items: flex-start; flex-direction: column; gap: 10px; }
    .header-actions-group { width: 100%; flex-wrap: wrap; gap: 6px; }
    .dashboard-subtitle { overflow-wrap: anywhere; }
  }
</style>
