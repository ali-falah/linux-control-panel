<script lang="ts">
  import KpiCard from '../../components/ui/KpiCard.svelte';
  import Table from '../../components/ui/Table.svelte';
  import Button from '../../components/ui/Button.svelte';
  import ServiceLoadingMatrix from './ServiceLoadingMatrix.svelte';
  import { tableFeatures } from '../../actions/tableFeatures';
  import { ariaSort, sortIndicator } from './tableSort';
  import type { BlameEntry, BootTimeBreakdown, CriticalChainEntry } from './types';
  import {
    ArrowUpRight, Cpu, FileText, GitBranch, HardDrive, Layers, Lock, Rocket, Settings, Timer,
  } from '@lucide/svelte';

  let {
    bootTimes,
    loadingBlame,
    blameCount,
    blameViewMode,
    filteredBlame,
    paginatedBlame,
    blameTotalPages,
    blamePage = $bindable(1),
    blameSortKey,
    blameSortAsc,
    criticalChain,
    onsortblame,
    onjumpservice,
    onopenbootlogs,
  }: {
    bootTimes: BootTimeBreakdown | null;
    loadingBlame: boolean;
    blameCount: number;
    blameViewMode: 'blame' | 'critical-chain';
    filteredBlame: BlameEntry[];
    paginatedBlame: BlameEntry[];
    blameTotalPages: number;
    blamePage?: number;
    blameSortKey: 'time' | 'unit';
    blameSortAsc: boolean;
    criticalChain: CriticalChainEntry[];
    onsortblame: (key: 'time' | 'unit') => void;
    onjumpservice: (name: string) => void;
    onopenbootlogs: (name: string) => void;
  } = $props();
</script>

<div class="module-content-scroll" style="display:flex; flex-direction:column; gap:12px;">
  {#if bootTimes}
    <div class="boot-kpi-grid">
      <KpiCard
        class="boot-kpi"
        icon={Timer}
        value={bootTimes.total_str || '—'}
        label="Total Boot"
        subtext="Firmware → desktop"
        title={`Total Boot Time: ${bootTimes.total_str || '—'} — ${bootTimes.target_reached_str || 'Firmware to desktop target reached'}`}
        statusText="Complete"
        statusType="success"
      />
      <KpiCard
        class="boot-kpi"
        icon={Cpu}
        value={bootTimes.firmware_str || '—'}
        label="Firmware"
        subtext="POST & EFI init"
        title={`Firmware / UEFI Time: ${bootTimes.firmware_str || '—'} — Hardware POST, EFI setup, and motherboard ACPI initialization`}
        iconBg="rgba(0, 218, 243, 0.12)"
        iconColor="var(--color-accent)"
      />
      <KpiCard
        class="boot-kpi"
        icon={Layers}
        value={bootTimes.loader_str || '—'}
        label="Loader"
        subtext="Bootloader handoff"
        title={`Loader / GRUB Time: ${bootTimes.loader_str || '—'} — Bootloader menu selection, kernel decompression & handoff`}
        iconBg="rgba(245, 158, 11, 0.12)"
        iconColor="var(--color-warning)"
      />
      <KpiCard
        class="boot-kpi"
        icon={HardDrive}
        value={bootTimes.kernel_str || '—'}
        label="Kernel & Initrd"
        subtext={`Initrd: ${bootTimes.initrd_str || '0s'}`}
        title={`Kernel & Initrd Time: ${bootTimes.kernel_str || '—'} — Linux kernel initialization & drivers (Initrd: ${bootTimes.initrd_str || '0s'})`}
        iconBg="rgba(16, 185, 129, 0.12)"
        iconColor="var(--color-success)"
      />
      <KpiCard
        class="boot-kpi"
        icon={Rocket}
        value={bootTimes.userspace_str || '—'}
        label="Userspace"
        subtext="systemd & login"
        title={`Userspace Services Time: ${bootTimes.userspace_str || '—'} — Systemd units, background services, graphical desktop & login manager`}
        iconBg="rgba(239, 68, 68, 0.12)"
        iconColor="var(--color-danger)"
      />
    </div>
  {/if}

  {#if loadingBlame && blameCount === 0}
    <div class="card" style="padding:0; display:flex; flex-direction:column; flex:1; min-height:0; overflow:hidden;">
      <ServiceLoadingMatrix
        title="Profiling Boot Latency & Critical Chain"
        subtitle="Analyzing systemd startup timings, unit bottlenecks, and initialization stages…"
        icon={Rocket}
      />
    </div>
  {:else if blameViewMode === 'blame'}
    <div class="card" style="padding:0; display:flex; flex-direction:column; flex:1; min-height:0; overflow:hidden;">
      <div style="flex:1; display:flex; flex-direction:column; min-height:0; overflow:hidden;">
        {#if filteredBlame.length === 0}
          <div class="empty-state" style="padding: 48px 32px;">
            <Settings size={28} class="empty-state-icon" style="margin:0 auto 12px;" />
            <span style="font-size:14px; font-weight:600; color:var(--color-text-primary)">No boot units matched</span>
            <span style="color:var(--color-text-muted); font-size:12px; margin-top:4px;">Try clearing your search query or filter.</span>
          </div>
        {:else}
          <Table tableAction={tableFeatures} actionParams={{ sortable: false }} style="overflow-y:auto; border:none; border-radius:0;">
            <thead>
              <tr>
                <th style="width:130px;" aria-sort={ariaSort('time', blameSortKey, blameSortAsc)}>
                  <button type="button" class="th-sort-btn" onclick={() => onsortblame('time')}>Startup Time {sortIndicator('time', blameSortKey, blameSortAsc)}</button>
                </th>
                <th aria-sort={ariaSort('unit', blameSortKey, blameSortAsc)}>
                  <button type="button" class="th-sort-btn" onclick={() => onsortblame('unit')}>Unit / Service {sortIndicator('unit', blameSortKey, blameSortAsc)}</button>
                </th>
                <th style="width:100px; text-align:center;">Severity</th>
                <th style="width:180px; text-align:right;">Actions</th>
              </tr>
            </thead>
            <tbody>
              {#each paginatedBlame as entry (entry.name)}
                <tr>
                  <td>
                    <code style="font-family:var(--font-mono); font-weight:700; font-size:12px; color:var(--color-text-primary);">
                      {entry.time_str}
                    </code>
                  </td>
                  <td>
                    <div class="blame-unit-cell">
                      <span class="blame-unit-name" title={entry.name} style="font-family:var(--font-mono); font-weight:600; font-size:12.5px; color:var(--color-text-primary);">{entry.name}</span>
                      <span class="badge badge-muted" style="font-size:9.5px; text-transform:uppercase;">{entry.unit_type}</span>
                      {#if entry.is_service && entry.is_protected}
                        <span
                          class="badge badge-warning"
                          style="font-size:9.5px; display:inline-flex; align-items:center; gap:3px;"
                          title={entry.protection_reason || 'Protected core system component'}
                        >
                          <Lock size={10} /> PROTECTED
                        </span>
                      {/if}
                    </div>
                  </td>
                  <td style="text-align:center;">
                    {#if entry.time_ms >= 5000}
                      <span class="badge badge-error" title="Boot latency ≥5s (systemd-analyze blame) — not a health or importance rating">Slowest ≥5s</span>
                    {:else if entry.time_ms >= 2000}
                      <span class="badge badge-warning" title="Boot latency 2–5s (systemd-analyze blame)">Slow 2–5s</span>
                    {:else}
                      <span class="badge badge-success" title="Boot latency under 2s (systemd-analyze blame)">Under 2s</span>
                    {/if}
                  </td>
                  <td style="text-align:right;">
                    <div style="display:inline-flex; align-items:center; gap:6px;">
                      {#if entry.is_service}
                        <Button
                          variant="ghost"
                          style="padding:2px 8px; height:24px; font-size:11px;"
                          onclick={() => onjumpservice(entry.name)}
                          title="Inspect service details and dependencies in Services tab"
                        >
                          <ArrowUpRight size={12} /> Inspect
                        </Button>
                      {/if}
                      <Button
                        variant="outline"
                        style="padding:2px 8px; height:24px; font-size:11px;"
                        onclick={() => onopenbootlogs(entry.name)}
                        title="View boot startup journal logs"
                      >
                        <FileText size={12} /> Logs
                      </Button>
                    </div>
                  </td>
                </tr>
              {/each}
            </tbody>
          </Table>
        {/if}
      </div>

      {#if filteredBlame.length > 0 && blameTotalPages > 1}
        <div style="display:flex; justify-content:center; align-items:center; gap:16px; padding:10px; border-top:1px solid var(--color-border); flex-shrink:0; background:var(--color-bg-base);">
          <Button variant="outline" style="padding:2px 10px; height:26px; font-size:11.5px;" disabled={blamePage === 1} onclick={() => blamePage--}>Previous</Button>
          <span style="font-size:12px; color:var(--color-text-secondary);">Page {blamePage} of {blameTotalPages} ({filteredBlame.length} items)</span>
          <Button variant="outline" style="padding:2px 10px; height:26px; font-size:11.5px;" disabled={blamePage === blameTotalPages} onclick={() => blamePage++}>Next</Button>
        </div>
      {/if}
    </div>
  {:else}
    <div class="card" style="padding:16px; display:flex; flex-direction:column; gap:12px; overflow-y:auto; max-height:calc(100vh - 280px);">
      <div style="display:flex; justify-content:space-between; align-items:center; border-bottom:1px solid var(--color-border); padding-bottom:8px;">
        <div style="font-size:13px; font-weight:700; color:var(--color-text-primary); display:flex; align-items:center; gap:6px;">
          <GitBranch size={16} class="text-accent" /> Bootloader Critical Dependency Chain
        </div>
        <span style="font-size:11.5px; color:var(--color-text-muted);">
          @ = activated at time | + = startup duration
        </span>
      </div>

      {#if criticalChain.length === 0}
        <div class="empty-state" style="padding:32px;">No critical chain data returned.</div>
      {:else}
        <div style="display:flex; flex-direction:column; gap:4px; font-family:var(--font-mono); font-size:12px;">
          {#each criticalChain as node}
            <div style="display:flex; align-items:center; gap:8px; padding:6px 10px 6px {10 + (node.depth || 0) * 12}px; border-radius:6px; background:rgba(0,0,0,0.15); border:1px solid var(--color-border);">
              <span style="color:var(--color-text-muted);">{node.line.replace(node.unit, '').replace(`@${node.active_at}`, '').replace(`+${node.duration}`, '')}</span>
              <span style="font-weight:600; color:var(--color-text-primary); flex:1;">{node.unit}</span>
              {#if node.active_at}
                <span class="badge badge-muted" style="font-size:10px;">@{node.active_at}</span>
              {/if}
              {#if node.duration}
                <span class="badge badge-warning" style="font-size:10px;">
                  +{node.duration}
                </span>
              {/if}
              {#if node.unit.endsWith('.service')}
                <Button variant="ghost" style="padding:1px 6px; height:20px; font-size:10px;" onclick={() => onjumpservice(node.unit)}>
                  Inspect
                </Button>
              {/if}
            </div>
          {/each}
        </div>
      {/if}
    </div>
  {/if}
</div>

<style>
  .empty-state {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    text-align: center;
    color: var(--color-text-muted);
    font-size: 12px;
  }
  :global(.empty-state-icon) {
    color: var(--color-text-muted);
    margin-bottom: 8px;
  }
  .boot-kpi-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(180px, 1fr));
    gap: 10px;
    margin-bottom: 2px;
  }
  :global(.boot-kpi .kpi-label-row) {
    flex-wrap: wrap;
    white-space: normal;
    overflow: visible;
  }
  :global(.boot-kpi .kpi-label), :global(.boot-kpi .kpi-subtext) {
    white-space: normal;
    text-overflow: clip;
    line-height: 1.25;
  }
  .blame-unit-cell {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }
  .blame-unit-name {
    flex: 1;
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .blame-unit-cell > span:not(.blame-unit-name) {
    flex-shrink: 0;
  }
</style>
