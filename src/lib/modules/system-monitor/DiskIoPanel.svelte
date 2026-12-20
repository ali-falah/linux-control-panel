<script lang="ts">
  import { HardDrive } from '@lucide/svelte';
  import Card from '../../components/ui/Card.svelte';
  import { formatMonitorSpeed, generateDynamicSparklineStroke } from '../../utils/monitorFormat';
  import type { DiskIoInfo, DiskSpeed } from './types';

  let {
    disks,
    speeds,
    history,
  }: {
    disks: DiskIoInfo[];
    speeds: Record<string, DiskSpeed>;
    history: Record<string, number[]>;
  } = $props();
</script>

<Card title="Disk I/O" icon={HardDrive} class="monitor-panel">
  <div class="panel-scroll" style="gap:10px;">
    {#if disks.length > 0}
      {#each disks as disk}
        <div class="disk-card">
          <div class="disk-head">
            <div class="disk-identity">
              <div class="disk-icon"><HardDrive size={16} /></div>
              <span class="disk-name">{disk.device}</span>
            </div>
            <div class="disk-speeds">
              <div class="disk-speed">
                <span>READ</span>
                <strong>{formatMonitorSpeed(speeds[disk.device]?.readSpeed || 0)}</strong>
              </div>
              <div class="disk-speed write">
                <span>WRITE</span>
                <strong>{formatMonitorSpeed(speeds[disk.device]?.writeSpeed || 0)}</strong>
              </div>
            </div>
          </div>
          <div class="disk-chart">
            <svg viewBox="0 0 300 36" preserveAspectRatio="none">
              <polyline
                points={generateDynamicSparklineStroke(history[disk.device] || [], 36, 300)}
                class="spark-stroke"
              />
            </svg>
          </div>
        </div>
      {/each}
    {:else}
      <span class="text-muted">Loading disk I/O metrics…</span>
    {/if}
  </div>
</Card>

<style>
  .disk-card {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 12px;
    background: var(--color-bg-input);
    border: 1px solid var(--color-border);
    border-radius: 8px;
  }
  .disk-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
  }
  .disk-identity {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
  }
  .disk-icon {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 32px;
    height: 32px;
    flex-shrink: 0;
    background: var(--color-module-icon-bg, var(--color-bg-raised));
    border: 1px solid var(--color-border);
    border-radius: 6px;
    color: var(--color-accent);
  }
  .disk-name {
    font-family: var(--font-mono);
    font-size: 13px;
    font-weight: 600;
  }
  .disk-speeds {
    display: flex;
    gap: 16px;
    flex-shrink: 0;
  }
  .disk-speed {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
  }
  .disk-speed > span {
    font-size: 9px;
    font-weight: 700;
    letter-spacing: 0.05em;
    color: var(--color-text-muted);
  }
  .disk-speed strong {
    font-family: var(--font-mono);
    font-size: 12px;
  }
  .disk-speed.write strong {
    color: var(--color-accent);
  }
  .disk-chart {
    height: 36px;
    overflow: hidden;
  }
  .disk-chart svg {
    width: 100%;
    height: 100%;
  }
  .disk-chart polyline {
    fill: none;
    stroke: var(--color-accent);
  }
  .spark-stroke {
    stroke-width: 2px;
    stroke-linejoin: round;
    stroke-linecap: round;
  }
</style>
