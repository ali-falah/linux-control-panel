<script lang="ts">
  import { Copy, Globe, Info, Layers, Play, RefreshCcw, RotateCw, Square, Terminal, Trash2, Zap } from '@lucide/svelte';
  import type { Pm2Process } from './types';

  let {
    procContextMenu,
    closeProcessContextMenu,
    openLogsForProcess,
    handleSelectProcess,
    copyPm2Command,
    exposeViaNginx,
    handleProcessAction,
    openScaleModal,
    promptFlushLogs,
    promptDeleteProcess,
  }: {
    procContextMenu: { show: boolean; x: number; y: number; process: Pm2Process | null };
    closeProcessContextMenu: () => void;
    openLogsForProcess: (proc: Pm2Process) => void;
    handleSelectProcess: (id: number, openDetails?: boolean) => void;
    copyPm2Command: (proc: Pm2Process) => void | Promise<void>;
    exposeViaNginx?: (proc: Pm2Process) => void;
    handleProcessAction: (action: string, target: string | number, confirmed?: boolean) => unknown;
    openScaleModal: (proc: Pm2Process) => void;
    promptFlushLogs: (proc?: Pm2Process | null) => void;
    promptDeleteProcess: (proc: Pm2Process) => void;
  } = $props();
</script>

{#if procContextMenu.show && procContextMenu.process}
  <div
    class="process-context-menu"
    style="left: {procContextMenu.x}px; top: {procContextMenu.y}px;"
    role="menu"
    tabindex="-1"
    onclick={(event) => event.stopPropagation()}
    onkeydown={(event) => event.stopPropagation()}
    oncontextmenu={(event) => event.preventDefault()}
  >
    <div class="ctx-menu-title" title={procContextMenu.process.name}>
      <span class="status-dot {procContextMenu.process.status}"></span>
      <span>{procContextMenu.process.name}</span>
      <span class="ctx-menu-id">#{procContextMenu.process.pm_id}</span>
    </div>

    <button class="ctx-item" role="menuitem" onclick={() => { const proc = procContextMenu.process!; closeProcessContextMenu(); openLogsForProcess(proc); }}>
      <Terminal size={14} class="text-accent" />
      <span>View logs</span>
    </button>
    <button class="ctx-item" role="menuitem" onclick={() => { const proc = procContextMenu.process!; closeProcessContextMenu(); handleSelectProcess(proc.pm_id, true); }}>
      <Info size={14} class="text-accent" />
      <span>Details &amp; environment</span>
    </button>
    <button class="ctx-item" role="menuitem" onclick={() => { const proc = procContextMenu.process!; closeProcessContextMenu(); copyPm2Command(proc); }}>
      <Copy size={14} class="text-accent" />
      <span>Copy pm2 command</span>
    </button>
    {#if exposeViaNginx}
      <button class="ctx-item" role="menuitem" onclick={() => { const proc = procContextMenu.process!; closeProcessContextMenu(); exposeViaNginx(proc); }}>
        <Globe size={14} class="text-accent" />
        <span>Expose via Nginx…</span>
      </button>
    {/if}

    <div class="ctx-sep"></div>

    {#if procContextMenu.process.status === 'online'}
      <button class="ctx-item" role="menuitem" onclick={() => { const proc = procContextMenu.process!; closeProcessContextMenu(); handleProcessAction('reload', proc.pm_id); }}>
        <Zap size={14} class="text-accent" />
        <span>Reload (zero downtime)</span>
      </button>
      <button class="ctx-item" role="menuitem" onclick={() => { const proc = procContextMenu.process!; closeProcessContextMenu(); handleProcessAction('restart', proc.pm_id); }}>
        <RotateCw size={14} />
        <span>Restart</span>
      </button>
      <button class="ctx-item" role="menuitem" onclick={() => { const proc = procContextMenu.process!; closeProcessContextMenu(); handleProcessAction('stop', proc.pm_id); }}>
        <Square size={14} class="text-amber" />
        <span>Stop</span>
      </button>
    {:else}
      <button class="ctx-item" role="menuitem" onclick={() => { const proc = procContextMenu.process!; closeProcessContextMenu(); handleProcessAction('start', proc.pm_id); }}>
        <Play size={14} class="text-emerald" />
        <span>Start</span>
      </button>
    {/if}

    {#if procContextMenu.process.exec_mode === 'cluster_mode'}
      <button class="ctx-item" role="menuitem" onclick={() => { const proc = procContextMenu.process!; closeProcessContextMenu(); openScaleModal(proc); }}>
        <Layers size={14} class="text-accent" />
        <span>Scale instances…</span>
      </button>
    {/if}
    <button class="ctx-item" role="menuitem" onclick={() => { const proc = procContextMenu.process!; closeProcessContextMenu(); handleProcessAction('reset', proc.pm_id); }}>
      <RefreshCcw size={14} class="text-accent" />
      <span>Reset restart counters</span>
    </button>
    <button class="ctx-item" role="menuitem" onclick={() => { const proc = procContextMenu.process!; closeProcessContextMenu(); promptFlushLogs(proc); }}>
      <Trash2 size={14} class="text-amber" />
      <span>Flush logs</span>
    </button>

    <div class="ctx-sep"></div>

    <button class="ctx-item ctx-danger" role="menuitem" onclick={() => { const proc = procContextMenu.process!; closeProcessContextMenu(); promptDeleteProcess(proc); }}>
      <Trash2 size={14} />
      <span>Delete process</span>
    </button>
  </div>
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
/* Process right-click context menu */ .process-context-menu {
    position: fixed;
    z-index: 10000;
    min-width: 232px;
    padding: 5px;
    background: var(--color-bg-popover, var(--color-bg-card));
    border: 1px solid var(--color-border);
    border-radius: 9px;
    box-shadow: 0 12px 30px -8px rgba(0, 0, 0, 0.28);
  }.ctx-menu-title {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 5px 8px 6px;
    font-family: var(--font-mono);
    font-size: 11px;
    font-weight: 700;
    color: var(--color-text-primary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    border-bottom: 1px solid var(--color-border-subtle);
    margin-bottom: 4px;
  }.ctx-menu-title > span:nth-child(2) {
    overflow: hidden;
    text-overflow: ellipsis;
  }.ctx-menu-id {
    margin-left: auto;
    font-size: 9.5px;
    font-weight: 500;
    color: var(--color-text-muted);
  }.ctx-item {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    padding: 6px 8px;
    border: none;
    border-radius: 6px;
    background: transparent;
    color: var(--color-text-primary);
    font-family: inherit;
    font-size: 11.5px;
    text-align: left;
    cursor: pointer;
  }.ctx-item:hover {
    background: var(--color-bg-hover);
    color: var(--color-accent);
  }.ctx-item.ctx-danger {
    color: var(--color-error);
  }.ctx-item.ctx-danger:hover {
    background: rgba(244, 63, 94, 0.1);
    color: var(--color-error);
  }.ctx-sep {
    height: 1px;
    background: var(--color-border-subtle);
    margin: 4px 2px;
  }</style>
