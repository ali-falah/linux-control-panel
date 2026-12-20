<script lang="ts">
  import { ChartColumn, ChevronRight, Cpu, Loader, MemoryStick } from '@lucide/svelte';
  import Button from '../../components/ui/Button.svelte';
  import Card from '../../components/ui/Card.svelte';
  import type { SmartHealthReport } from '../../utils/smartHealth';
  import {
    formatMonitorBytes,
    generateSparkline,
    generateSparklineStroke,
  } from '../../utils/monitorFormat';
  import DiskIoPanel from './DiskIoPanel.svelte';
  import SmartHealthPanel from './SmartHealthPanel.svelte';
  import type { ConsumerMetric, DiskIoInfo, DiskSpeed, MonitorStats, ProcessInfo } from './types';

  let {
    stats,
    statsError,
    cpuTemp,
    cpuHistory,
    ramHistory,
    swapHistory,
    consumerMetric = $bindable('cpu'),
    topConsumers,
    diskIoStats,
    diskIoSpeeds,
    diskIoHistory,
    adminModeOn,
    smartHealthLoading,
    smartReport,
    onretry,
    onopenallprocesses,
    onopenprocessbypid,
  }: {
    stats: MonitorStats | null;
    statsError: string | null;
    cpuTemp: number | null;
    cpuHistory: number[];
    ramHistory: number[];
    swapHistory: number[];
    consumerMetric?: ConsumerMetric;
    topConsumers: ProcessInfo[];
    diskIoStats: DiskIoInfo[];
    diskIoSpeeds: Record<string, DiskSpeed>;
    diskIoHistory: Record<string, number[]>;
    adminModeOn: boolean;
    smartHealthLoading: boolean;
    smartReport: SmartHealthReport | null;
    onretry: () => void;
    onopenallprocesses: () => void;
    onopenprocessbypid: (pid: number) => void;
  } = $props();
</script>

{#if stats}
  {#if statsError}
    <div class="monitor-load-error" style="flex:0 0 auto;" role="alert">
      <span>Showing the last reading. Refresh failed: {statsError}</span>
      <Button variant="outline" size="sm" onclick={onretry}>Retry</Button>
    </div>
  {/if}
  <div class="resources-columns">
    <div class="resources-main">
      <Card title="CPU" icon={Cpu} class="monitor-panel">
        <div class="panel-scroll" style="gap:10px;">
          <div class="cpu-summary">
            <span class="metric-label">Usage</span>
            <span class="cpu-summary-values">
              {#if cpuTemp !== null}
                <span class="temp-badge" class:hot={cpuTemp >= 85} class:warm={cpuTemp >= 70}>
                  {cpuTemp.toFixed(0)}&deg;C
                </span>
              {/if}
              <strong>{stats.cpu_percent.toFixed(1)}%</strong>
            </span>
          </div>
          <div class="cpu-chart">
            <svg viewBox="0 0 200 70" preserveAspectRatio="none">
              <path d={generateSparkline(cpuHistory, 70, 200)} class="spark-fill cpu-fill" />
              <polyline
                points={generateSparklineStroke(cpuHistory, 70, 200)}
                class="spark-stroke cpu-stroke"
                fill="none"
              />
            </svg>
          </div>
          <div class="load-row">
            <span>{stats.cpu_cores} Cores</span>
            <span>Load {stats.load_1.toFixed(2)} / {stats.load_5.toFixed(2)} / {stats.load_15.toFixed(2)}</span>
          </div>
          {#if stats.cpu_per_core && stats.cpu_per_core.length > 0}
            <div class="core-grid" aria-label="Per-core CPU usage">
              {#each stats.cpu_per_core as corePct, idx}
                <div class="core-tile" class:hot={corePct >= 70} class:warm={corePct >= 40}>
                  <div class="core-head">
                    <span>C{idx}</span>
                    <strong>{corePct.toFixed(0)}%</strong>
                  </div>
                  <div class="core-bar"><span style="width: {corePct}%"></span></div>
                </div>
              {/each}
            </div>
          {/if}
        </div>
      </Card>

      <Card title="Top Consumers" icon={ChartColumn} class="monitor-panel">
        {#snippet headerActions()}
          <button type="button" class="link-btn" onclick={onopenallprocesses}>
            View all &rarr;
          </button>
        {/snippet}
        <div class="consumer-switch" role="group" aria-label="Rank processes by">
          <button
            type="button"
            class:active={consumerMetric === 'cpu'}
            onclick={() => consumerMetric = 'cpu'}
          >
            CPU
          </button>
          <button
            type="button"
            class:active={consumerMetric === 'mem'}
            onclick={() => consumerMetric = 'mem'}
          >
            Memory
          </button>
        </div>
        {#if topConsumers.length > 0}
          <div class="consumer-list">
            {#each topConsumers as proc, index (proc.pid)}
              <button
                type="button"
                class="consumer-row"
                onclick={() => onopenprocessbypid(proc.pid)}
                title={`${proc.cmdline || proc.name} — open PID ${proc.pid} in Processes`}
              >
                <span class="consumer-rank">{index + 1}</span>
                <span class="consumer-name">{proc.name}</span>
                <span class="consumer-pid">PID {proc.pid}</span>
                <span class="consumer-value" class:mem={consumerMetric === 'mem'}>
                  {consumerMetric === 'cpu'
                    ? `${proc.cpu_percent.toFixed(1)}%`
                    : formatMonitorBytes(proc.mem_rss_mb)}
                </span>
                <span class="consumer-arrow"><ChevronRight size={13} /></span>
              </button>
            {/each}
          </div>
        {:else}
          <span class="text-muted" style="font-size:11px;">Collecting process samples…</span>
        {/if}
      </Card>
    </div>

    <div class="resources-side">
      <Card title="Memory & Swap" icon={MemoryStick} class="monitor-panel">
        <div class="panel-scroll" style="gap:14px;">
          <div class="metric-block">
            <div class="metric-row">
              <span>Memory</span>
              <strong>{stats.ram_percent.toFixed(1)}%</strong>
            </div>
            <div class="progress-bg">
              <div class="progress-fill ram-fill" style="width: {stats.ram_percent}%"></div>
            </div>
            <div class="mini-chart">
              <svg viewBox="0 0 200 30" preserveAspectRatio="none">
                <polyline points={generateSparklineStroke(ramHistory, 30, 200)} class="spark-stroke ram-stroke" />
              </svg>
            </div>
            <div class="metric-foot">
              <span>Used: {formatMonitorBytes(stats.ram_used_mb)}</span>
              <span>Total: {formatMonitorBytes(stats.ram_total_mb)}</span>
            </div>
          </div>

          {#if stats.swap_total_mb > 0}
            <div class="metric-block">
              <div class="metric-row">
                <span>Swap</span>
                <strong>{stats.swap_percent.toFixed(1)}%</strong>
              </div>
              <div class="progress-bg">
                <div class="progress-fill swap-fill" style="width: {stats.swap_percent}%"></div>
              </div>
              <div class="mini-chart">
                <svg viewBox="0 0 200 30" preserveAspectRatio="none">
                  <polyline points={generateSparklineStroke(swapHistory, 30, 200)} class="spark-stroke swap-stroke" />
                </svg>
              </div>
              <div class="metric-foot">
                <span>Used: {formatMonitorBytes(stats.swap_used_mb)}</span>
                <span>Total: {formatMonitorBytes(stats.swap_total_mb)}</span>
              </div>
            </div>
          {:else}
            <div class="metric-row">
              <span>Swap</span>
              <span class="text-muted" style="font-size:11px;">Not configured</span>
            </div>
          {/if}
        </div>
      </Card>

      <DiskIoPanel disks={diskIoStats} speeds={diskIoSpeeds} history={diskIoHistory} />
      <SmartHealthPanel adminModeOn={adminModeOn} loading={smartHealthLoading} report={smartReport} />
    </div>
  </div>
{:else if statsError}
  <div class="monitor-load-error" role="alert">
    <span>Could not load system metrics: {statsError}</span>
    <Button variant="outline" size="sm" onclick={onretry}>Retry</Button>
  </div>
{:else}
  <div class="loading-state">
    <Loader size={24} class="animate-spin-slow" /> Loading system metrics...
  </div>
{/if}

<style>
  .loading-state {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 12px;
    height: 200px;
    color: var(--color-text-muted);
    font-size: 14px;
  }
  .resources-columns {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: minmax(0, 7fr) minmax(0, 5fr);
    gap: 10px;
    align-items: start;
    overflow-y: auto;
    padding-right: 2px;
  }
  .resources-main,
  .resources-side {
    display: flex;
    flex-direction: column;
    gap: 10px;
    min-width: 0;
  }
  .resources-columns :global(.monitor-panel) {
    height: auto;
    min-height: 0;
  }
  @media (max-width: 1100px) {
    .resources-columns {
      grid-template-columns: minmax(0, 1fr);
    }
  }
  .cpu-summary {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }
  .metric-label {
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: var(--color-text-muted);
  }
  .cpu-summary-values {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    font-family: var(--font-mono);
  }
  .cpu-summary-values strong {
    font-size: 16px;
    color: var(--color-text-primary);
  }
  .temp-badge {
    padding: 2px 6px;
    border-radius: 4px;
    background: var(--color-bg-hover);
    color: var(--color-text-primary);
    font-size: 11px;
    font-weight: 500;
  }
  .temp-badge.warm {
    background: rgba(245, 158, 11, 0.15);
    color: var(--color-warning);
  }
  .temp-badge.hot {
    background: rgba(239, 68, 68, 0.15);
    color: var(--color-error);
  }
  .cpu-chart {
    height: 70px;
    padding: 4px;
    background: var(--color-bg-surface);
    border-radius: 8px;
    overflow: hidden;
  }
  .cpu-chart svg {
    width: 100%;
    height: 100%;
  }
  .load-row {
    display: flex;
    justify-content: space-between;
    gap: 12px;
    font-size: 11px;
    color: var(--color-text-muted);
  }
  .core-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(58px, 1fr));
    gap: 6px;
  }
  .core-tile {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 5px 7px;
    background: var(--color-bg-surface);
    border: 1px solid var(--color-border-subtle);
    border-radius: 6px;
  }
  .core-head {
    display: flex;
    justify-content: space-between;
    font-family: var(--font-mono);
    font-size: 9.5px;
    color: var(--color-text-muted);
  }
  .core-head strong {
    color: var(--color-text-secondary);
    font-weight: 600;
  }
  .core-bar {
    height: 4px;
    background: var(--color-bg-hover);
    border-radius: 999px;
    overflow: hidden;
  }
  .core-bar span {
    display: block;
    height: 100%;
    border-radius: 999px;
    background: var(--color-accent);
    transition: width 0.3s ease;
  }
  .core-tile.warm .core-bar span {
    background: var(--color-warning);
  }
  .core-tile.hot .core-bar span {
    background: var(--color-error);
  }
  .core-tile.warm .core-head strong {
    color: var(--color-warning);
  }
  .core-tile.hot .core-head strong {
    color: var(--color-error);
  }
  .metric-block {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .metric-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 8px;
    font-size: 12px;
    font-weight: 600;
  }
  .metric-row strong {
    font-family: var(--font-mono);
  }
  .metric-foot {
    display: flex;
    justify-content: space-between;
    gap: 8px;
    font-size: 11px;
    color: var(--color-text-muted);
  }
  .mini-chart {
    height: 30px;
    padding: 2px;
    background: var(--color-bg-surface);
    border-radius: 6px;
    overflow: hidden;
  }
  .mini-chart svg {
    width: 100%;
    height: 100%;
  }
  .spark-stroke {
    stroke-width: 2px;
    stroke-linejoin: round;
    stroke-linecap: round;
  }
  .cpu-stroke {
    stroke: var(--color-info);
  }
  .cpu-fill {
    fill: var(--color-info);
    opacity: 0.15;
  }
  .ram-stroke {
    stroke: var(--color-accent);
    fill: none;
  }
  .swap-stroke {
    stroke: var(--color-warning, #f59e0b);
    fill: none;
  }
  .progress-bg {
    height: 6px;
    background: var(--color-bg-surface);
    border-radius: 4px;
    overflow: hidden;
  }
  .progress-fill {
    height: 100%;
    border-radius: 4px;
    transition: width 0.3s ease;
  }
  .ram-fill {
    background: linear-gradient(90deg, var(--color-accent), var(--color-accent-soft));
  }
  .swap-fill {
    background: linear-gradient(90deg, var(--color-text-secondary), var(--color-border));
  }
  .consumer-switch {
    display: inline-flex;
    align-self: flex-start;
    gap: 2px;
    padding: 2px;
    margin-bottom: 8px;
    background: var(--color-bg-surface);
    border: 1px solid var(--color-border);
    border-radius: 6px;
  }
  .consumer-switch button {
    padding: 3px 8px;
    border: none;
    border-radius: 4px;
    background: transparent;
    color: var(--color-text-muted);
    font-size: 10px;
    font-weight: 600;
    cursor: pointer;
  }
  .consumer-switch button.active {
    background: var(--color-bg-hover);
    color: var(--color-text-primary);
  }
  .consumer-list {
    display: flex;
    flex-direction: column;
  }
  .consumer-row {
    display: grid;
    grid-template-columns: 16px minmax(0, 1fr) auto auto 14px;
    align-items: center;
    gap: 8px;
    width: 100%;
    padding: 6px 4px;
    border: none;
    border-bottom: 1px solid var(--color-border-subtle);
    border-radius: 4px;
    background: transparent;
    color: inherit;
    text-align: left;
    cursor: pointer;
  }
  .consumer-row:last-child {
    border-bottom: none;
  }
  .consumer-row:hover {
    background: var(--color-bg-hover);
  }
  .consumer-rank {
    font-family: var(--font-mono);
    font-size: 9.5px;
    color: var(--color-text-muted);
    text-align: right;
  }
  .consumer-name {
    font-size: 12px;
    color: var(--color-text-primary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .consumer-pid {
    font-family: var(--font-mono);
    font-size: 9.5px;
    color: var(--color-text-muted);
    white-space: nowrap;
  }
  .consumer-value {
    font-family: var(--font-mono);
    font-size: 11px;
    font-weight: 600;
    color: var(--color-info);
    white-space: nowrap;
  }
  .consumer-value.mem {
    color: var(--color-accent);
  }
  .consumer-arrow {
    color: var(--color-text-muted);
    opacity: 0;
    transition: opacity 0.15s ease;
  }
  .consumer-row:hover .consumer-arrow {
    opacity: 1;
  }
  .link-btn {
    padding: 0;
    border: none;
    background: transparent;
    color: var(--color-accent);
    font-size: 10.5px;
    cursor: pointer;
  }
  .link-btn:hover {
    text-decoration: underline;
  }
</style>
