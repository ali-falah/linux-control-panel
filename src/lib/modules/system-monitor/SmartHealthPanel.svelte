<script lang="ts">
  import { HardDrive } from '@lucide/svelte';
  import Card from '../../components/ui/Card.svelte';
  import {
    smartHealthIssueLabel,
    smartHealthTone,
    type SmartHealthReport,
  } from '../../utils/smartHealth';

  let {
    adminModeOn,
    loading,
    report,
  }: {
    adminModeOn: boolean;
    loading: boolean;
    report: SmartHealthReport | null;
  } = $props();
</script>

<Card title="SMART Health" icon={HardDrive} class="monitor-panel">
  <div class="panel-scroll" style="gap:8px;">
    {#if !adminModeOn}
      <span class="text-muted" style="font-size:11px;">
        Admin mode is required to scan SMART health. Enable it in the status bar.
      </span>
    {:else if loading}
      <span class="text-muted">Scanning SMART health…</span>
    {:else if report && (report.disks.length > 0 || report.errors.length > 0)}
      {#each report.disks as disk}
        {@const tone = smartHealthTone(disk.health_status)}
        <div class="smart-card">
          <div class="smart-head">
            <span class="smart-device">{disk.disk_path}</span>
            <span
              class="badge"
              style="font-size:10px; color:{tone === 'success' ? 'var(--color-success)' : tone === 'error' ? 'var(--color-error)' : 'var(--color-warning)'};"
            >
              {disk.health_status}
            </span>
          </div>
          <span class="text-muted" style="font-size:11px;">{disk.model}</span>
        </div>
      {/each}
      {#each report.errors as issue}
        <div role="alert" class="smart-error">
          {smartHealthIssueLabel(issue)}
        </div>
      {/each}
    {:else}
      <span class="text-muted">No SMART devices reported.</span>
    {/if}
  </div>
</Card>

<style>
  .smart-card {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 10px 12px;
    background: var(--color-bg-input);
    border: 1px solid var(--color-border);
    border-radius: 8px;
  }
  .smart-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }
  .smart-device {
    font-family: var(--font-mono);
    font-size: 12px;
    font-weight: 600;
  }
  .smart-error {
    padding: 10px 12px;
    background: var(--color-bg-input);
    border: 1px solid var(--color-border);
    border-left: 3px solid var(--color-warning);
    border-radius: 8px;
    font-size: 11px;
    color: var(--color-warning);
  }
</style>
