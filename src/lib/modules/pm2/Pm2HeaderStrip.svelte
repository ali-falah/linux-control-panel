<script lang="ts">
  import { AlertTriangle, Clock, Cpu, Database, HardDrive, Layers, Pause, Play, Plus, RefreshCcw, RotateCw, Save, Square, Trash2, Zap } from '@lucide/svelte';
  import PageHeader from '../../components/PageHeader.svelte';
  import Button from '../../components/ui/Button.svelte';
  import TabGroup from '../../components/ui/TabGroup.svelte';
  import KebabMenu from '../../components/KebabMenu.svelte';
  import { formatBytes, formatRelativeTime } from './pm2Format';
  import type { Pm2DumpInfo, Pm2EcosystemFile, Pm2Process, Pm2SavedDumpApp, Pm2SystemStatus } from './types';

  let {
    activeTab = $bindable('fleet'),
    statusFilter = $bindable('all'),
    processPollPaused = $bindable(false),
    showLaunchModal = $bindable(false),
    showActivityDrawer = $bindable(false),
    systemStatus,
    processes,
    ecosystemFiles,
    savedDumpApps,
    totalApps,
    onlineApps,
    stoppedApps,
    erroredApps,
    totalCpuPercent,
    totalMemoryBytes,
    dumpInfo,
    dumpDrift,
    lastProcessUpdate,
    activityLog,
    fleetError,
    restartStorms,
    refreshing,
    ontabchange,
    loadData,
    promptReloadAll,
    promptStopAll,
    handleProcessAction,
    handleSaveDump,
    promptResurrect,
    promptFlushLogs,
    viewStormProcess,
    dismissStorm,
  }: {
    activeTab?: 'fleet' | 'ecosystem' | 'daemon';
    statusFilter?: 'all' | 'online' | 'stopped' | 'errored';
    processPollPaused?: boolean;
    showLaunchModal?: boolean;
    showActivityDrawer?: boolean;
    systemStatus: Pm2SystemStatus | null;
    processes: Pm2Process[];
    ecosystemFiles: Pm2EcosystemFile[];
    savedDumpApps: Pm2SavedDumpApp[];
    totalApps: number;
    onlineApps: number;
    stoppedApps: number;
    erroredApps: number;
    totalCpuPercent: number;
    totalMemoryBytes: number;
    dumpInfo: Pm2DumpInfo | null;
    dumpDrift: { hasDrift: boolean; noDump: boolean; notSaved: Pm2Process[]; notRunning: Pm2SavedDumpApp[] };
    lastProcessUpdate: Date | null;
    activityLog: unknown[];
    fleetError: string | null;
    restartStorms: Array<{ process: Pm2Process; count: number }>;
    refreshing: boolean;
    ontabchange: (tab: string) => void | Promise<void>;
    loadData: () => void | Promise<void>;
    promptReloadAll: () => void;
    promptStopAll: () => void;
    handleProcessAction: (action: string, target: string | number, confirmed?: boolean) => unknown;
    handleSaveDump: () => unknown;
    promptResurrect: () => void;
    promptFlushLogs: (proc?: Pm2Process | null) => void;
    viewStormProcess: (proc: Pm2Process) => void;
    dismissStorm: (pmId: number) => void;
  } = $props();
</script>

  <!-- ═════════════════════════════════════════════════════════════════════════ -->
  <!-- 1. PAGE HEADER (TITLE + GLOBAL ACTIONS) -->
  <!-- ═════════════════════════════════════════════════════════════════════════ -->
  <PageHeader 
    title="PM2 Manager" 
    subtitle="Node.js process monitoring, cluster balancing, and real-time logs" 
   
  >
    <div class="header-action-btns">
      <Button 
        variant="outline" 
        size="sm" 
        onclick={() => loadData()} 
        disabled={refreshing}
        title="Refresh telemetry"
      >
        <RotateCw size={13} class={refreshing ? 'spin' : ''} />
        <span>Refresh</span>
      </Button>

      {#if systemStatus?.installed}
        <Button 
          variant="primary" 
          size="sm" 
          onclick={() => showLaunchModal = true}
          title="Launch a new Node.js process"
        >
          <Plus size={14} />
          <span>Launch App</span>
        </Button>
      {/if}
    </div>
  </PageHeader>

  <!-- ═════════════════════════════════════════════════════════════════════════ -->
  <!-- 2. SCOPE NAVIGATION BAR (FLEET CONSOLE | ECOSYSTEM | DAEMON) -->
  <!-- ═════════════════════════════════════════════════════════════════════════ -->
  <div class="controls-row">
    <TabGroup
      tabs={[
        { id: 'fleet', label: 'Fleet Console', count: processes.length },
        { id: 'ecosystem', label: 'Ecosystem Configs', count: ecosystemFiles.length },
        { id: 'daemon', label: 'Daemon & Saved Apps', count: savedDumpApps.length }
      ]}
      bind:activeTab
      onchange={ontabchange}
    />

    <div class="tab-actions">
      {#if systemStatus?.installed}
        <div class="version-badges-group">
          <span class="v-pill success">
            <span class="pulse-dot"></span> PM2 v{systemStatus.version || 'Active'}
          </span>
          {#if systemStatus.node_version}
            <span class="v-pill neutral">Node {systemStatus.node_version}</span>
          {/if}
        </div>
      {/if}
    </div>
  </div>

  <!-- ═════════════════════════════════════════════════════════════════════════ -->
  <!-- 3. COMPACT FLEET HEALTH STRIP -->
  <!-- ═════════════════════════════════════════════════════════════════════════ -->
  {#if systemStatus?.installed}
    <div class="fleet-strip">
      <div class="fleet-status-group" role="group" aria-label="Filter processes by status">
        <button
          type="button"
          class="fleet-stat"
          class:active={statusFilter === 'all'}
          aria-pressed={statusFilter === 'all'}
          onclick={() => statusFilter = 'all'}
          title="Show every process"
        >
          <Layers size={13} />
          <strong>{totalApps}</strong>
          <span>Apps</span>
        </button>
        <button
          type="button"
          class="fleet-stat"
          class:active={statusFilter === 'online'}
          aria-pressed={statusFilter === 'online'}
          onclick={() => statusFilter = 'online'}
          title="Show online processes"
        >
          <span class="status-dot online"></span>
          <strong>{onlineApps}</strong>
          <span>Online</span>
        </button>
        <button
          type="button"
          class="fleet-stat"
          class:active={statusFilter === 'stopped'}
          aria-pressed={statusFilter === 'stopped'}
          onclick={() => statusFilter = 'stopped'}
          title="Show stopped processes"
        >
          <span class="status-dot stopped"></span>
          <strong>{stoppedApps}</strong>
          <span>Stopped</span>
        </button>
        <button
          type="button"
          class="fleet-stat"
          class:active={statusFilter === 'errored'}
          aria-pressed={statusFilter === 'errored'}
          onclick={() => statusFilter = 'errored'}
          title="Show errored processes"
        >
          <span class="status-dot errored"></span>
          <strong>{erroredApps}</strong>
          <span>Errored</span>
        </button>
      </div>

      <span class="strip-sep"></span>

      <span class="fleet-metric" title="Aggregate CPU across managed processes">
        <Cpu size={13} /><strong>{totalCpuPercent.toFixed(1)}%</strong><span>CPU</span>
      </span>
      <span class="fleet-metric" title="Combined resident memory">
        <HardDrive size={13} /><strong>{formatBytes(totalMemoryBytes)}</strong><span>RAM</span>
      </span>

      {#if dumpInfo}
        <span
          class="fleet-metric"
          class:stale={dumpInfo.modified
            ? Date.now() / 1000 - dumpInfo.modified > 24 * 3600
            : false}
          title={dumpInfo.exists
            ? `dump.pm2 · ${dumpInfo.size} bytes${dumpInfo.modified && Date.now() / 1000 - dumpInfo.modified > 24 * 3600 ? ' · older than 24 hours' : ''}`
            : 'No dump file has been saved yet'}
        >
          <Database size={13} />
          {#if dumpInfo.exists}
            <strong>{savedDumpApps.length}</strong><span>saved · {formatRelativeTime(dumpInfo.modified)}</span>
          {:else}
            <span>No dump</span>
          {/if}
        </span>
      {/if}

      {#if lastProcessUpdate}
        <span
          class="fleet-metric"
          title={`Last process update at ${lastProcessUpdate.toLocaleTimeString()}`}
        >
          <Clock size={13} />
          <span>{processPollPaused ? 'paused' : formatRelativeTime(lastProcessUpdate.getTime() / 1000)}</span>
        </span>
      {/if}

      <div class="strip-actions">
        <Button
          variant={processPollPaused ? 'primary' : 'ghost'}
          size="xs"
          onclick={() => processPollPaused = !processPollPaused}
          title={processPollPaused ? 'Resume process telemetry' : 'Pause process telemetry'}
        >
          {#if processPollPaused}<Play size={12} /> Resume{:else}<Pause size={12} /> Pause{/if}
        </Button>
        <Button
          variant="ghost"
          size="xs"
          onclick={() => showActivityDrawer = true}
          title="Recent PM2 actions and incidents"
        >
          <Clock size={12} /> Activity
          {#if activityLog.length > 0}<span class="activity-count">{activityLog.length}</span>{/if}
        </Button>
        <Button
          variant="ghost"
          size="xs"
          onclick={promptReloadAll}
          disabled={onlineApps === 0}
          title="Zero-downtime reload for all online apps"
        >
          <Zap size={12} /> Reload all
        </Button>
        <Button
          variant="ghost"
          size="xs"
          onclick={promptStopAll}
          disabled={onlineApps === 0}
          title="Stop every online app"
        >
          <Square size={12} /> Stop all
        </Button>
        <KebabMenu align="right" title="Fleet actions">
          <button class="menu-item" onclick={() => handleProcessAction('start', 'all')}>
            <Play size={14} class="text-emerald" />
            <span>Start all</span>
          </button>
          <button class="menu-item" onclick={handleSaveDump}>
            <Save size={14} class="text-accent" />
            <span>Save process list</span>
          </button>
          <button class="menu-item" onclick={promptResurrect}>
            <RefreshCcw size={14} class="text-purple" />
            <span>Resurrect saved dump</span>
          </button>
          <div style="height: 1px; background: var(--color-border-subtle); margin: 4px 0;"></div>
          <button class="menu-item" onclick={() => promptFlushLogs(null)}>
            <Trash2 size={14} class="text-amber" />
            <span>Flush all logs</span>
          </button>
        </KebabMenu>
      </div>
    </div>

    {#if fleetError}
      <div class="fleet-error" role="alert">
        <AlertTriangle size={14} />
        <span>PM2 is not responding: {fleetError}</span>
        <Button variant="outline" size="xs" onclick={() => loadData()}>Retry</Button>
      </div>
    {/if}

    {#if dumpInfo && dumpDrift.hasDrift}
      <div class="drift-banner" role="status">
        <Database size={14} />
        <div class="drift-copy">
          <strong>{dumpDrift.noDump ? 'No saved dump yet' : 'Saved dump is out of date'}</strong>
          <span>
            {#if dumpDrift.notSaved.length > 0}
              {dumpDrift.notSaved.length} live app{dumpDrift.notSaved.length === 1 ? '' : 's'} not in the dump.
            {/if}
            {#if dumpDrift.notRunning.length > 0}
              {dumpDrift.notRunning.length} saved app{dumpDrift.notRunning.length === 1 ? '' : 's'} not running.
            {/if}
          </span>
        </div>
        <div class="drift-actions">
          {#if dumpDrift.notSaved.length > 0 || dumpDrift.noDump}
            <Button variant="primary" size="xs" onclick={handleSaveDump}>
              <Save size={12} /> Save dump
            </Button>
          {/if}
          {#if dumpDrift.notRunning.length > 0}
            <Button variant="outline" size="xs" onclick={promptResurrect}>
              <RefreshCcw size={12} /> Resurrect
            </Button>
          {/if}
          <Button variant="ghost" size="xs" onclick={() => activeTab = 'daemon'}>Review</Button>
        </div>
      </div>
    {/if}

    {#each restartStorms as storm (storm.process.pm_id)}
      <div class="storm-banner" role="alert">
        <AlertTriangle size={14} />
        <div class="storm-copy">
          <strong>{storm.process.name}</strong> restarted {storm.count} times in the last 5 minutes.
        </div>
        <div class="storm-actions">
          <Button variant="outline" size="xs" onclick={() => viewStormProcess(storm.process)}>
            View logs
          </Button>
          <Button variant="ghost" size="xs" onclick={() => dismissStorm(storm.process.pm_id)}>
            Dismiss
          </Button>
        </div>
      </div>
    {/each}
  {/if}

<style>
  .status-dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    flex-shrink: 0;
    position: relative;
  }
  .status-dot.online { background: var(--color-success, #10b981); }
  .status-dot.stopped { background: var(--color-text-muted, #71717a); }
  .status-dot.errored { background: var(--color-error, #f43f5e); }
.header-action-btns {
    display: flex;
    align-items: center;
    gap: 8px;
  }/* Version Badges Group */ .version-badges-group {
    display: flex;
    align-items: center;
    gap: 6px;
  }.v-pill {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 3px 8px;
    border-radius: 6px;
    font-size: 11px;
    font-weight: 600;
  }.v-pill.success {
    background: var(--color-success-muted, rgba(16, 185, 129, 0.12));
    color: var(--color-success, #10b981);
    border: 1px solid var(--color-success, #10b981);
  }.v-pill.neutral {
    background: var(--color-bg-raised);
    color: var(--color-text-secondary);
    border: 1px solid var(--color-border);
  }/* Controls Row */ .controls-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    flex-shrink: 0;
  }/* Compact fleet health strip */ .fleet-strip {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
    padding: 6px 10px;
    background: var(--color-bg-card);
    border: 1px solid var(--color-border);
    border-radius: 10px;
    flex-shrink: 0;
  }.fleet-status-group {
    display: flex;
    align-items: center;
    gap: 2px;
    flex-wrap: wrap;
  }.fleet-stat {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 4px 8px;
    border: 1px solid transparent;
    border-radius: 6px;
    background: transparent;
    color: var(--color-text-muted);
    font-size: 11px;
    cursor: pointer;
    transition: background 0.15s ease, border-color 0.15s ease, color 0.15s ease;
  }.fleet-stat strong {
    font-family: var(--font-mono);
    font-size: 12px;
    color: var(--color-text-primary);
  }.fleet-stat:hover {
    background: var(--color-bg-hover);
  }.fleet-stat.active {
    background: var(--color-bg-hover);
    border-color: var(--color-border);
    color: var(--color-text-secondary);
  }.fleet-stat .status-dot {
    width: 6px;
    height: 6px;
  }.strip-sep {
    width: 1px;
    height: 18px;
    background: var(--color-border);
  }.fleet-metric {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 11px;
    color: var(--color-text-muted);
  }.fleet-metric strong {
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--color-text-primary);
  }.fleet-metric.stale {
    color: var(--color-warning);
  }.fleet-metric.stale strong {
    color: var(--color-warning);
  }.strip-actions {
    margin-left: auto;
    display: flex;
    align-items: center;
    gap: 4px;
  }.fleet-error {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 10px;
    border: 1px solid rgba(244, 63, 94, 0.3);
    border-radius: 8px;
    background: rgba(244, 63, 94, 0.08);
    color: var(--color-warning);
    font-size: 11px;
    flex-shrink: 0;
  }.fleet-error span {
    flex: 1;
    min-width: 0;
  }.activity-count {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: 16px;
    height: 16px;
    padding: 0 4px;
    border-radius: 999px;
    background: var(--color-bg-surface);
    border: 1px solid var(--color-border-subtle);
    font-family: var(--font-mono);
    font-size: 9px;
    color: var(--color-text-secondary);
  }.drift-banner,
  .storm-banner {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 7px 10px;
    border-radius: 8px;
    font-size: 11.5px;
    flex-shrink: 0;
    flex-wrap: wrap;
  }.drift-banner {
    border: 1px solid rgba(245, 158, 11, 0.35);
    background: rgba(245, 158, 11, 0.08);
    color: var(--color-warning);
  }.drift-copy,
  .storm-copy {
    display: flex;
    flex-direction: column;
    gap: 1px;
    min-width: 0;
    flex: 1;
  }.drift-copy strong,
  .storm-copy strong {
    color: var(--color-text-primary);
    font-size: 11.5px;
  }.drift-copy span {
    color: var(--color-text-muted);
    font-size: 10.5px;
  }.drift-actions,
  .storm-actions {
    display: flex;
    align-items: center;
    gap: 4px;
    flex-shrink: 0;
  }.storm-banner {
    border: 1px solid rgba(244, 63, 94, 0.35);
    background: rgba(244, 63, 94, 0.08);
    color: var(--color-error);
  }.storm-copy {
    color: var(--color-text-secondary);
  }.pulse-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: currentColor;
    animation: pulse 1.5s ease-in-out infinite;
  }
@keyframes pulse {0%, 100% { opacity: 1; transform: scale(1); }50% { opacity: 0.4; transform: scale(0.85); }
}</style>
