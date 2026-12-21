<script lang="ts">
  import { ArrowUpRight, ChevronRight } from '@lucide/svelte';
  import { uiStore } from '../../stores/ui.svelte.ts';
  import type { MonitorStats } from '../system-monitor/types';
  import { generateSparklinePath } from './dashboardFormat';
  import type { AttentionSummary, DiskMount, NetworkInterfaceSummary } from './types';

  let {
    attentionSummary,
    showAttentionModal = $bindable(false),
    systemStats,
    systemStatsError,
    cpuTemp,
    cpuTempAvailable,
    cpuHistory,
    ramHistory,
    rootDisk,
    gatewayPing,
    networkInterfaces,
    trafficAvailable,
    trafficPolls,
    currentRxRate,
    currentTxRate,
    openStorageOverview,
  }: {
    attentionSummary: AttentionSummary;
    showAttentionModal?: boolean;
    systemStats: MonitorStats | null;
    systemStatsError: boolean;
    cpuTemp: string;
    cpuTempAvailable: boolean;
    cpuHistory: number[];
    ramHistory: number[];
    rootDisk: DiskMount | null;
    gatewayPing: string;
    networkInterfaces: NetworkInterfaceSummary[];
    trafficAvailable: boolean;
    trafficPolls: number;
    currentRxRate: string;
    currentTxRate: string;
    openStorageOverview: () => void;
  } = $props();
</script>

    <!-- 2. Health Banner (Slim bar, amber/red, hidden when 0) -->
    {#if attentionSummary.count > 0 && attentionSummary.top}
      {@const topItem = attentionSummary.top}
      <div class="health-banner {attentionSummary.severity}" role="alert">
        <div class="health-banner-left">
          <span class="health-dot {attentionSummary.severity}"></span>
          <span class="health-banner-text">
            <strong>{topItem.label}</strong>
            <span class="health-banner-value">{topItem.value}</span>
            <span class="health-banner-checked">{topItem.checkedAt}</span>
          </span>
          {#if attentionSummary.count > 1}
            <span class="health-banner-more">+{attentionSummary.count - 1} more</span>
          {/if}
        </div>
        <button
          type="button"
          class="health-banner-link"
          onclick={() => showAttentionModal = true}
          title="View all attention items"
        >
          <span>View all</span>
          <ChevronRight size={13} />
        </button>
      </div>
    {/if}

    <!-- 3. Metric Strip (ONE row of 4 compact tiles) -->
    <div class="metric-strip-grid">
      <!-- Tile 1: CPU -->
      <button
        type="button"
        class="metric-tile"
        onclick={() => {
          uiStore.processSearchQuery = '';
          uiStore.navigateTo('system-monitor', 'overview');
        }}
        title="Open System Monitor (CPU)"
      >
        <div class="metric-tile-header">
          <span class="metric-tile-label">CPU<ArrowUpRight size={12} class="metric-tile-arrow" /></span>
          <span class="metric-tile-sub">{cpuTempAvailable ? cpuTemp : systemStatsError ? 'Unavailable' : 'Loading…'}</span>
        </div>
        <div class="metric-tile-body">
          <span class="metric-tile-num mono">{systemStats ? `${Math.round(systemStats.cpu_percent)}%` : systemStatsError ? 'Unavailable' : 'Loading…'}</span>
          <svg viewBox="0 0 60 16" class="metric-tile-sparkline">
            {#if cpuHistory.length > 1}<path d={generateSparklinePath(cpuHistory, 60, 16)} fill="none" stroke="var(--color-accent, #00daf3)" stroke-width="1.75" stroke-linecap="round" />{/if}
          </svg>
        </div>
      </button>

      <!-- Tile 2: Memory -->
      <button
        type="button"
        class="metric-tile"
        onclick={() => {
          uiStore.processSearchQuery = '';
          uiStore.navigateTo('system-monitor', 'overview');
        }}
        title="Open System Monitor (Memory)"
      >
        <div class="metric-tile-header">
          <span class="metric-tile-label">Memory<ArrowUpRight size={12} class="metric-tile-arrow" /></span>
          <span class="metric-tile-sub">{systemStats ? `${(systemStats.ram_used_mb / 1024).toFixed(1)} / ${(systemStats.ram_total_mb / 1024).toFixed(0)} GB` : systemStatsError ? 'Unavailable' : 'Loading…'}</span>
        </div>
        <div class="metric-tile-body">
          <span class="metric-tile-num mono">{systemStats ? `${Math.round(systemStats.ram_percent)}%` : systemStatsError ? 'Unavailable' : 'Loading…'}</span>
          <svg viewBox="0 0 60 16" class="metric-tile-sparkline">
            {#if ramHistory.length > 1}<path d={generateSparklinePath(ramHistory, 60, 16)} fill="none" stroke="var(--color-accent, #00daf3)" stroke-width="1.75" stroke-linecap="round" />{/if}
          </svg>
        </div>
      </button>

      <!-- Tile 3: Disk -->
      <button
        type="button"
        class="metric-tile"
        onclick={openStorageOverview}
        title="Show the storage breakdown for all mounted filesystems"
      >
        <div class="metric-tile-header">
          <span class="metric-tile-label">Disk<ArrowUpRight size={12} class="metric-tile-arrow" /></span>
          <span class="metric-tile-sub">{rootDisk ? `${rootDisk.used_gb.toFixed(0)} / ${rootDisk.total_gb.toFixed(0)} GB` : systemStats || systemStatsError ? 'Unavailable' : 'Loading…'}</span>
        </div>
        <div class="metric-tile-body">
          <span class="metric-tile-num mono">{rootDisk ? `${Math.round(rootDisk.percent ?? 0)}%` : systemStats || systemStatsError ? 'Unavailable' : 'Loading…'}</span>
          <div class="metric-tile-bar">
            <span style="width: {rootDisk ? Math.min(100, Math.round(rootDisk.percent ?? 0)) : 0}%"></span>
          </div>
        </div>
      </button>

      <!-- Tile 4: Network -->
      <button
        type="button"
        class="metric-tile"
        onclick={() => uiStore.navigateTo('network-manager', 'interfaces')}
        title="Open Network Manager"
      >
        <div class="metric-tile-header">
          <span class="metric-tile-label">Network<ArrowUpRight size={12} class="metric-tile-arrow" /></span>
          <span class="metric-tile-sub">{gatewayPing || (systemStats ? (networkInterfaces.length ? 'Checking' : 'No interface') : systemStatsError ? 'Unavailable' : 'Loading…')}</span>
        </div>
        <div class="metric-tile-body">
          <span class="metric-tile-num mono">{trafficAvailable ? (trafficPolls > 1 ? `↓${currentRxRate} ↑${currentTxRate}` : 'Sampling…') : systemStats ? 'Unavailable' : systemStatsError ? 'Unavailable' : 'Loading…'}</span>
        </div>
      </button>
    </div>

<style>
  /* ── 2. Health Banner ── */
  .health-banner {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 8px 16px;
    border-radius: 8px;
    font-size: 13px;
    border: 1px solid transparent;
    width: 100%;
    box-sizing: border-box;
  }

  .health-banner.warning {
    background: var(--color-warning-muted);
    border-color: rgba(245, 158, 11, 0.25);
    color: var(--color-warning);
  }

  .health-banner.critical {
    background: var(--color-error-muted);
    border-color: rgba(239, 68, 68, 0.25);
    color: var(--color-error);
  }

  .health-banner-left {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .health-banner-text {
    font-size: 13px;
    color: var(--color-text-primary);
    display: inline-flex;
    align-items: baseline;
    gap: 8px;
    min-width: 0;
  }

  .health-banner-text strong {
    font-family: var(--font-mono);
    font-weight: 700;
    white-space: nowrap;
  }

  .health-banner-value {
    color: var(--color-text-secondary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .health-banner-more {
    font-size: 11.5px;
    font-weight: 600;
    color: var(--color-text-muted);
    white-space: nowrap;
    flex-shrink: 0;
  }

  .health-banner-checked {
    font-size: 11px;
    color: var(--color-text-muted);
    white-space: nowrap;
    flex-shrink: 0;
  }

  .health-banner-link {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    background: none;
    border: none;
    font-size: 12px;
    font-weight: 600;
    color: inherit;
    cursor: pointer;
    padding: 2px 6px;
    border-radius: 4px;
    transition: opacity 0.15s ease;
  }

  .health-banner-link:hover {
    text-decoration: underline;
    opacity: 0.85;
  }

  /* ── 3. Metric Strip (ONE row of 4 compact tiles) ── */
  .metric-strip-grid {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 17px;
    width: 100%;
    box-sizing: border-box;
  }

  .metric-tile {
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    background: var(--color-bg-card);
    border: 1px solid var(--color-border);
    border-radius: 10px;
    padding: 12px 16px;
    cursor: pointer;
    text-align: left;
    transition: border-color 0.15s ease, background 0.15s ease;
    min-height: 74px;
    min-width: 0;
    box-sizing: border-box;
    overflow: hidden;
    position: relative;
  }

  /* "clickable" affordance — the tiles navigate somewhere */
  .metric-tile-arrow {
    color: var(--color-text-muted);
    opacity: 0;
    vertical-align: middle;
    transition: opacity 0.15s ease, color 0.15s ease;
  }

  .metric-tile:hover .metric-tile-arrow {
    opacity: 1;
    color: var(--color-accent);
  }

  .metric-tile:hover {
    background: var(--color-bg-hover);
    border-color: var(--color-border-hover);
  }

  .metric-tile-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    margin-bottom: 4px;
    min-width: 0;
  }

  .metric-tile-label {
    font-size: 11px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.5px;
    color: var(--color-text-muted);
    white-space: nowrap;
    /* keep the hover arrow on the same line as the label */
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }

  .metric-tile-sub {
    font-family: var(--font-mono);
    font-size: 11.5px;
    color: var(--color-text-secondary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .metric-tile-body {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 8px;
    min-width: 0;
  }

  /* Capacity bar for metrics that have no history to plot */
  .metric-tile-bar {
    width: 60px;
    height: 4px;
    border-radius: 999px;
    background: var(--color-bg-raised);
    overflow: hidden;
    flex-shrink: 0;
    align-self: center;
  }

  .metric-tile-bar > span {
    display: block;
    height: 100%;
    border-radius: 999px;
    background: var(--color-accent);
    transition: width 0.3s ease;
  }

  .metric-tile-num {
    font-family: var(--font-mono);
    font-size: 19px;
    font-weight: 700;
    color: var(--color-text-primary);
    line-height: 1.2;
    white-space: nowrap;
  }

  .metric-tile-sparkline {
    width: 60px;
    height: 16px;
    flex-shrink: 0;
  }

  @media (max-width: 1050px) {
    .metric-strip-grid { grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 8px; }
  }
  @media (max-width: 620px) {
    .metric-strip-grid { gap: 8px; }
    .metric-tile { padding: 10px; }
    .metric-tile-num { font-size: 16px; }
    .health-banner { align-items: flex-start; gap: 8px; padding: 8px 10px; }
    .health-banner-link { flex-shrink: 0; }
  }

  .mono { font-family: var(--font-mono); }

  .health-dot { width: 8px; height: 8px; border-radius: 50%; flex-shrink: 0; }
  .health-dot:global(.critical) { background: var(--color-error); }
  .health-dot:global(.warning) { background: var(--color-warning); }
</style>
