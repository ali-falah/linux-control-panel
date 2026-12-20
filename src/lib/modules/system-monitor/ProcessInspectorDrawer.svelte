<script lang="ts">
  import {
    Check,
    ChevronLeft,
    ChevronRight,
    Copy,
    CornerDownRight,
    Cpu,
    HardDrive,
    MemoryStick,
    Network,
    Pause,
    Play,
    RefreshCw,
    Skull,
  } from '@lucide/svelte';
  import SideDrawer from '../../components/SideDrawer.svelte';
  import Button from '../../components/ui/Button.svelte';
  import KpiCard from '../../components/ui/KpiCard.svelte';
  import {
    PROCESS_PRIORITY_MAX,
    PROCESS_PRIORITY_MIN,
    processPriorityLabel,
  } from '../../utils/processPriority';
  import { PROCESS_PERMISSION_HINT } from './constants';
  import type { ProcessInfo } from './types';

  let {
    isOpen = $bindable(false),
    process,
    trail,
    parentProcess,
    childProcesses,
    copiedCmd,
    priority = $bindable(0),
    renicing,
    onback,
    onnavigate,
    onkilltree,
    canmanageprocess,
    onsignal,
    onapplyrenice,
    oncopycmd,
  }: {
    isOpen?: boolean;
    process: ProcessInfo | null;
    trail: ProcessInfo[];
    parentProcess: ProcessInfo | null;
    childProcesses: ProcessInfo[];
    copiedCmd: boolean;
    priority?: number;
    renicing: boolean;
    onback: () => void;
    onnavigate: (proc: ProcessInfo) => void;
    onkilltree: (parentPid: number, parentName: string) => void;
    canmanageprocess: (proc: ProcessInfo) => boolean;
    onsignal: (pid: number, signal: number, name: string) => void;
    onapplyrenice: () => void;
    oncopycmd: (text: string) => void;
  } = $props();

  function processStateLabel(state?: string): string {
    if (!state) return 'Unknown';
    const labels: Record<string, string> = {
      R: 'Running',
      S: 'Sleeping',
      D: 'Uninterruptible sleep',
      T: 'Stopped (traced)',
      t: 'Stopped (debugger)',
      Z: 'Zombie',
      I: 'Idle',
    };
    return labels[state] || state;
  }
</script>

<SideDrawer bind:isOpen title="Process Inspector — {process?.name || 'Process'}" width="580px">
  {#if process}
    <div style="display:flex; flex-direction:column; gap:16px; padding:4px;">

      {#if trail.length > 0}
        <nav class="inspector-trail" aria-label="Process inspector history">
          <Button
            variant="ghost"
            size="xs"
            onclick={onback}
            title="Back to {trail[trail.length - 1].name} (PID {trail[trail.length - 1].pid})"
          >
            <ChevronLeft size={13} style="margin-right:2px;" /> Back
          </Button>
          {#each trail as previous, trailIndex (trailIndex)}
            <ChevronRight size={12} class="trail-chevron" />
            <span class="trail-crumb" title="{previous.name} (PID {previous.pid})">{previous.name}</span>
          {/each}
          <ChevronRight size={12} class="trail-chevron" />
          <span class="trail-current" title="{process.name} (PID {process.pid})">{process.name}</span>
        </nav>
      {/if}

      <!-- Header Overview Card -->
      <div style="background:var(--color-bg-card); border:1px solid var(--color-border); border-radius:10px; padding:14px; display:flex; align-items:center; justify-content:space-between;">
        <div>
          <div style="font-size:15px; font-weight:700; color:var(--color-text-primary); display:flex; align-items:center; gap:8px;">
            <Cpu size={18} style="color:var(--color-accent);" />
            {process.name}
          </div>
          <div style="font-size:12px; color:var(--color-text-muted); font-family:var(--font-mono); margin-top:2px;">
            PID: <strong style="color:var(--color-text-primary);">{process.pid}</strong> &nbsp;|&nbsp; PPID: <strong style="color:var(--color-text-primary);">{process.ppid || '1'}</strong> &nbsp;|&nbsp; User: <strong style="color:var(--color-success);">{process.user}</strong>
          </div>
        </div>
        <span
          style="font-size:11px; font-weight:700; padding:2px 8px; border-radius:6px; font-family:var(--font-mono); background:rgba(34,197,94,0.15); color:var(--color-success);"
          title="Process state: {processStateLabel(process.state)}"
        >
          {process.state || 'Running'}
        </span>
      </div>

      <!-- Live metrics first: they used to sit below the fold. -->
      <div class="inspector-kpis">
        <KpiCard
          icon={Cpu}
          value={`${process.cpu_percent.toFixed(1)}%`}
          label="Live CPU"
          subtext="of one core"
          iconColor="var(--color-info)"
        />
        <KpiCard
          icon={MemoryStick}
          value={`${process.mem_percent.toFixed(1)}%`}
          label="Live Memory"
          subtext="of total RAM"
          iconColor="var(--color-warning)"
        />
        <KpiCard
          icon={HardDrive}
          value={`${process.mem_rss_mb.toFixed(1)} MB`}
          label="Resident Set (RSS)"
          subtext="physical memory"
          iconColor="var(--color-accent)"
        />
      </div>

      <!-- Process Hierarchy & Parent/Child Tree -->
      <div style="background:var(--color-bg-card); border:1px solid var(--color-border); border-radius:10px; padding:14px; display:flex; flex-direction:column; gap:12px;">
        <div style="display:flex; justify-content:space-between; align-items:center;">
          <div style="font-size:11px; font-weight:700; text-transform:uppercase; letter-spacing:0.05em; color:var(--color-text-muted);">
            Process Hierarchy
          </div>
          {#if childProcesses.length > 0}
            <button
              type="button"
              class="action-btn danger"
              style="font-size:11px; display:flex; align-items:center; gap:4px; padding:4px 9px; border-radius:6px; background:rgba(239,68,68,0.1); border:1px solid rgba(239,68,68,0.3); color:var(--color-error); cursor:{canmanageprocess(process) ? 'pointer' : 'not-allowed'}; font-weight:600; opacity:{canmanageprocess(process) ? 1 : 0.45};"
              onclick={() => onkilltree(process.pid, process.name)}
              disabled={!canmanageprocess(process)}
              title={!canmanageprocess(process)
                ? PROCESS_PERMISSION_HINT
                : `Terminate ${process.name} (PID ${process.pid}) and all ${childProcesses.length} sub-processes`}
            >
              <Skull size={12} /> Kill Tree ({childProcesses.length + 1})
            </button>
          {/if}
        </div>

        <!-- Parent Process Row -->
        <div style="display:flex; align-items:center; justify-content:space-between; background:var(--color-bg-surface); border:1px solid var(--color-border); border-radius:6px; padding:8px 12px;">
          <div style="display:flex; align-items:center; gap:8px;">
            <CornerDownRight size={14} style="color:var(--color-text-muted);" />
            <div>
              <div style="font-size:10px; color:var(--color-text-muted); text-transform:uppercase;">Parent Process (PPID)</div>
              <div style="font-size:12px; font-weight:600; color:var(--color-text-primary); font-family:var(--font-mono);">
                {#if parentProcess}
                  {parentProcess.name} (PID: {parentProcess.pid})
                {:else if process.ppid === 0 || process.pid === 1}
                  None (System Root)
                {:else}
                  PID: {process.ppid}
                {/if}
              </div>
            </div>
          </div>
          {#if parentProcess}
            <button
              type="button"
              style="font-size:11px; padding:4px 8px; border-radius:4px; background:rgba(59,130,246,0.1); border:1px solid rgba(59,130,246,0.3); color:var(--color-accent); cursor:pointer;"
              onclick={() => onnavigate(parentProcess)}
              title="Inspect parent process"
            >
              Inspect Parent
            </button>
          {/if}
        </div>

        <!-- Child Processes List -->
        <div>
          <div style="font-size:11px; font-weight:600; color:var(--color-text-secondary); margin-bottom:6px; display:flex; align-items:center; gap:6px;">
            <Network size={13} style="color:var(--color-accent);" />
            Direct Child Processes ({childProcesses.length})
          </div>

          {#if childProcesses.length === 0}
            <div style="font-size:12px; color:var(--color-text-muted); font-style:italic; padding:6px 0;">
              No active sub-processes under this process.
            </div>
          {:else}
            <div class="drawer-children-list" style="max-height:160px; overflow-y:auto; display:flex; flex-direction:column; gap:4px; background:var(--color-bg-surface); border:1px solid var(--color-border); border-radius:6px; padding:6px;">
              {#each childProcesses as child (child.pid)}
                <div style="display:flex; align-items:center; justify-content:space-between; padding:6px 8px; border-radius:4px; background:var(--color-bg-hover);">
                  <div style="display:flex; align-items:center; gap:6px; min-width:0;">
                    <span style="font-family:var(--font-mono); font-size:11px; color:var(--color-text-muted); min-width:36px;">{child.pid}</span>
                    <span style="font-size:12px; font-weight:500; color:var(--color-text-primary); overflow:hidden; text-overflow:ellipsis; white-space:nowrap;">{child.name}</span>
                    <span style="font-size:10px; color:var(--color-text-muted);">({child.cpu_percent.toFixed(1)}% CPU, {child.mem_rss_mb.toFixed(0)}MB)</span>
                  </div>
                  <div style="display:flex; align-items:center; gap:4px; flex-shrink:0;">
                    <button
                      type="button"
                      style="font-size:10px; padding:2px 6px; border-radius:4px; background:transparent; border:1px solid var(--color-border); color:var(--color-text-secondary); cursor:pointer;"
                      onclick={() => onnavigate(child)}
                      title="Inspect child details"
                    >
                      Inspect
                    </button>
                    <button
                      type="button"
                      style="font-size:10px; padding:2px 6px; border-radius:4px; background:rgba(239,68,68,0.1); border:1px solid rgba(239,68,68,0.2); color:var(--color-error); cursor:{canmanageprocess(child) ? 'pointer' : 'not-allowed'}; opacity:{canmanageprocess(child) ? 1 : 0.45};"
                      onclick={() => onsignal(child.pid, 15, child.name)}
                      disabled={!canmanageprocess(child)}
                      title={canmanageprocess(child) ? 'Soft Kill child (SIGTERM)' : PROCESS_PERMISSION_HINT}
                    >
                      Kill
                    </button>
                  </div>
                </div>
              {/each}
            </div>
          {/if}
        </div>
      </div>

      <!-- Process Signal Controls -->
      <div style="background:var(--color-bg-surface); border:1px solid var(--color-border); border-radius:10px; padding:14px;">
        <div style="font-size:11px; font-weight:700; text-transform:uppercase; letter-spacing:0.05em; color:var(--color-text-muted); margin-bottom:10px;">
          Process Signals
        </div>
        {#if !canmanageprocess(process)}
          <p style="margin:0 0 10px; font-size:11px; color:var(--color-warning);">
            {PROCESS_PERMISSION_HINT}
          </p>
        {/if}
        <fieldset
          class="signal-fieldset"
          disabled={!canmanageprocess(process)}
          style="display:grid; grid-template-columns:1fr 1fr; gap:8px; border:none; margin:0; padding:0; min-width:0;"
        >
          <button
            type="button"
            class="sig-btn"
            style="background:rgba(59,130,246,0.12); border:1px solid rgba(59,130,246,0.3); color:var(--color-accent); padding:8px 10px; border-radius:6px; cursor:pointer; display:flex; align-items:center; justify-content:center; gap:6px; font-size:11px; font-weight:600;"
            onclick={() => onsignal(process.pid, 1, process.name)}
            title="Reload process configuration (SIGHUP)"
          >
            <RefreshCw size={14} /> Reload (SIGHUP)
          </button>
          <button
            type="button"
            class="sig-btn"
            style="background:rgba(245,158,11,0.12); border:1px solid rgba(245,158,11,0.3); color:var(--color-warning); padding:8px 10px; border-radius:6px; cursor:pointer; display:flex; align-items:center; justify-content:center; gap:6px; font-size:11px; font-weight:600;"
            onclick={() => onsignal(process.pid, 19, process.name)}
            title="Pause process execution (SIGSTOP)"
          >
            <Pause size={14} /> Pause (SIGSTOP)
          </button>
          <button
            type="button"
            class="sig-btn"
            style="background:rgba(34,197,94,0.12); border:1px solid rgba(34,197,94,0.3); color:var(--color-success); padding:8px 10px; border-radius:6px; cursor:pointer; display:flex; align-items:center; justify-content:center; gap:6px; font-size:11px; font-weight:600;"
            onclick={() => onsignal(process.pid, 18, process.name)}
            title="Resume paused process (SIGCONT)"
          >
            <Play size={14} /> Resume (SIGCONT)
          </button>
          <button
            type="button"
            class="sig-btn"
            style="background:rgba(239,68,68,0.12); border:1px solid rgba(239,68,68,0.3); color:var(--color-error); padding:8px 10px; border-radius:6px; cursor:pointer; display:flex; align-items:center; justify-content:center; gap:6px; font-size:11px; font-weight:600;"
            onclick={() => onsignal(process.pid, 15, process.name)}
            title="Soft terminate process (SIGTERM)"
          >
            <Skull size={14} /> Soft Kill (SIGTERM)
          </button>
          <button
            type="button"
            class="sig-btn"
            style="background:rgba(220,38,38,0.25); border:1px solid var(--color-error); color:#FFFFFF; padding:8px 10px; border-radius:6px; cursor:pointer; display:flex; align-items:center; justify-content:center; gap:6px; font-size:11px; font-weight:700; grid-column: span 2;"
            onclick={() => onsignal(process.pid, 9, process.name)}
            title="Force terminate process immediately (SIGKILL)"
          >
            <Skull size={14} /> Force Kill (SIGKILL)
          </button>
        </fieldset>
      </div>

      <!-- Priority / Niceness Adjustment -->
      <div style="background:var(--color-bg-surface); border:1px solid var(--color-border); border-radius:10px; padding:14px;">
        <div style="font-size:11px; font-weight:700; text-transform:uppercase; letter-spacing:0.05em; color:var(--color-text-muted); margin-bottom:8px; display:flex; justify-content:space-between; align-items:center;">
          <span>Process Scheduling Priority (Niceness)</span>
          <span class="badge" style="font-family:var(--font-mono); font-size:11px; color:var(--color-text-primary);">{priority} ({processPriorityLabel(Number(priority))})</span>
        </div>
        {#if !canmanageprocess(process)}
          <p style="margin:0 0 8px; font-size:11px; color:var(--color-warning);">
            {PROCESS_PERMISSION_HINT}
          </p>
        {/if}
        <div style="display:flex; align-items:center; gap:12px;">
          <span style="font-size:11px; color:var(--color-text-muted);">-20 (Max)</span>
          <input 
            type="range" 
            min={PROCESS_PRIORITY_MIN}
            max={PROCESS_PRIORITY_MAX}
            bind:value={priority}
            disabled={!canmanageprocess(process)}
            title={canmanageprocess(process) ? 'Adjust scheduling priority (niceness)' : PROCESS_PERMISSION_HINT}
            style="flex:1; accent-color:var(--color-accent); cursor:{canmanageprocess(process) ? 'pointer' : 'not-allowed'};"
          />
          <span style="font-size:11px; color:var(--color-text-muted);">+19 (Idle)</span>
          <Button
            variant="primary"
            style="padding: 4px 10px; font-size:11px; flex-shrink:0;"
            onclick={onapplyrenice}
            disabled={renicing || !canmanageprocess(process)}
            title={canmanageprocess(process) ? 'Apply the selected niceness value' : PROCESS_PERMISSION_HINT}
          >
            {renicing ? 'Applying…' : 'Set Priority'}
          </Button>
        </div>
      </div>

      <!-- Full Command Line -->
      <div style="background:var(--color-bg-card); border:1px solid var(--color-border); border-radius:10px; padding:14px;">
        <div style="display:flex; justify-content:space-between; align-items:center; margin-bottom:8px;">
          <span style="font-size:11px; font-weight:700; text-transform:uppercase; letter-spacing:0.05em; color:var(--color-text-muted);">
            Full Execution Command
          </span>
          <button
            type="button"
            class="action-btn"
            onclick={() => oncopycmd(process.cmdline)}
            title="Copy command"
            style="font-size:11px; display:flex; align-items:center; gap:4px; color:var(--color-accent); background:transparent; border:none; cursor:pointer;"
          >
            {#if copiedCmd}
              <Check size={13} /> Copied!
            {:else}
              <Copy size={13} /> Copy
            {/if}
          </button>
        </div>
        <div style="font-family:var(--font-mono); font-size:11px; color:var(--color-text-primary); background:var(--color-bg-surface); border:1px solid var(--color-border); border-radius:6px; padding:10px; word-break:break-all; max-height:120px; overflow-y:auto; line-height:1.4;">
          {process.cmdline || process.name}
        </div>
      </div>

      <!-- Static details: live CPU/MEM/RSS now sit in the top KPI strip. -->
      <div style="display:grid; grid-template-columns:1fr 1fr; gap:10px;">
        <div style="background:var(--color-bg-card); border:1px solid var(--color-border); border-radius:8px; padding:12px;">
          <div style="font-size:10px; color:var(--color-text-muted); text-transform:uppercase;">Active Threads</div>
          <div style="font-size:16px; font-weight:600; color:var(--color-text-primary); margin-top:2px;">{process.threads || 1}</div>
        </div>
        <div style="background:var(--color-bg-card); border:1px solid var(--color-border); border-radius:8px; padding:12px;">
          <div style="font-size:10px; color:var(--color-text-muted); text-transform:uppercase;">Owner User</div>
          <div style="font-size:16px; font-weight:600; color:var(--color-success); margin-top:2px;">{process.user}</div>
        </div>
      </div>

    </div>
  {/if}
</SideDrawer>

<style>
  /* Inline button colors must not make a disabled fieldset look clickable. */
  .signal-fieldset:disabled .sig-btn {
    background: var(--color-bg-raised) !important;
    border-color: var(--color-border) !important;
    color: var(--color-text-muted) !important;
    cursor: not-allowed !important;
  }
  .inspector-kpis {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 8px;
  }
  .inspector-trail {
    display: flex;
    align-items: center;
    gap: 4px;
    flex-wrap: wrap;
    font-size: 11px;
    color: var(--color-text-muted);
  }
  .inspector-trail :global(.trail-chevron) { color: var(--color-text-muted); flex-shrink: 0; }
  .trail-crumb {
    max-width: 110px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .trail-current {
    color: var(--color-text-primary);
    font-weight: 700;
    max-width: 110px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
