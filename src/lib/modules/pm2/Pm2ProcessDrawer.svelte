<script lang="ts">
  import { Activity, Clock, Copy, Cpu, Eye, FileCode, FileText, Globe, HardDrive, KeyRound, Play, RotateCw, Square, Trash2, Zap } from '@lucide/svelte';
  import Button from '../../components/ui/Button.svelte';
  import SearchBar from '../../components/ui/SearchBar.svelte';
  import SideDrawer from '../../components/SideDrawer.svelte';
  import KebabMenu from '../../components/KebabMenu.svelte';
  import Table from '../../components/ui/Table.svelte';
  import { tableFeatures } from '../../actions/tableFeatures.ts';
  import { envIsSensitive, formatBytes, formatUptime, memoryLimitLabel, parseMemoryLimit, sparklinePoints } from './pm2Format';
  import type { Pm2Process, Pm2SystemStatus } from './types';

  let {
    selectedProcess,
    processHistory,
    showProcessDrawer = $bindable(false),
    drawerTab = $bindable('vitals'),
    envSearchQuery = $bindable(''),
    filteredEnvVars,
    systemStatus,
    revealedEnvKeys,
    handleProcessAction,
    exposeViaNginx,
    promptFlushLogs,
    promptDeleteProcess,
    copyValue,
    envDisplayValue,
    toggleEnvReveal,
  }: {
    selectedProcess: Pm2Process | null;
    processHistory: Record<number, { cpu: number[]; mem: number[] }>;
    showProcessDrawer?: boolean;
    drawerTab?: 'logs' | 'vitals' | 'env';
    envSearchQuery?: string;
    filteredEnvVars: [string, string][];
    systemStatus: Pm2SystemStatus | null;
    revealedEnvKeys: Set<string>;
    handleProcessAction: (action: string, target: string | number, confirmed?: boolean) => unknown;
    exposeViaNginx?: (proc: Pm2Process) => void;
    promptFlushLogs: (proc?: Pm2Process | null) => void;
    promptDeleteProcess: (proc: Pm2Process) => void;
    copyValue: (value: string, label: string) => void | Promise<void>;
    envDisplayValue: (key: string, value: string) => string;
    toggleEnvReveal: (key: string) => void;
  } = $props();
</script>

{#if selectedProcess}
  {@const selectedHistory = processHistory[selectedProcess.pm_id]}
  {@const selectedMemoryLimit = parseMemoryLimit(selectedProcess.max_memory_restart)}
  <SideDrawer
    bind:isOpen={showProcessDrawer}
    title="{selectedProcess.name} (#{selectedProcess.pm_id})"
    width="640px"
  >
    {#snippet headerActions()}
      <div class="drawer-actions-row">
        {#if selectedProcess.status === 'online'}
          <Button
            variant="outline"
            size="xs"
            onclick={() => handleProcessAction('restart', selectedProcess!.pm_id)}
            title="Quick restart process"
          >
            <RotateCw size={12} />
            <span>Restart</span>
          </Button>
        {:else}
          <Button
            variant="primary"
            size="xs"
            onclick={() => handleProcessAction('start', selectedProcess!.pm_id)}
            title="Start process"
          >
            <Play size={12} />
            <span>Start</span>
          </Button>
        {/if}

        <KebabMenu align="right" title="Process Control Actions">
          <button class="menu-item" onclick={() => handleProcessAction('restart', selectedProcess!.pm_id)}>
            <RotateCw size={14} />
            <span>Restart Process</span>
          </button>

          <button class="menu-item" onclick={() => handleProcessAction('reload', selectedProcess!.pm_id)}>
            <Zap size={14} class="text-accent" />
            <span>0-Downtime Reload</span>
          </button>

          {#if selectedProcess.status === 'online'}
            <button class="menu-item" onclick={() => handleProcessAction('stop', selectedProcess!.pm_id)}>
              <Square size={14} class="text-amber" />
              <span>Stop Process</span>
            </button>
          {:else}
            <button class="menu-item" onclick={() => handleProcessAction('start', selectedProcess!.pm_id)}>
              <Play size={14} class="text-emerald" />
              <span>Start Process</span>
            </button>
          {/if}

          {#if exposeViaNginx}
            <button class="menu-item" onclick={() => exposeViaNginx(selectedProcess!)}>
              <Globe size={14} class="text-accent" />
              <span>Expose via Nginx…</span>
            </button>
          {/if}

          <button class="menu-item" onclick={() => promptFlushLogs(selectedProcess)}>
            <Trash2 size={14} />
            <span>Flush Log Files</span>
          </button>

          <div style="height: 1px; background: var(--color-border-subtle); margin: 4px 0;"></div>

          <button class="menu-item text-danger" onclick={() => promptDeleteProcess(selectedProcess!)}>
            <Trash2 size={14} class="text-error" />
            <span>Delete Process</span>
          </button>
        </KebabMenu>
      </div>
    {/snippet}

    <div class="drawer-body-wrap">
      <!-- Top Overview Banner -->
      <div class="drawer-proc-overview">
        <div class="drawer-proc-main">
          <span class="status-dot {selectedProcess.status}"></span>
          <span class="drawer-proc-name font-mono">{selectedProcess.name}</span>
          <span class="status-badge status-{selectedProcess.status}">{selectedProcess.status}</span>
          <span class="detail-meta-chip font-mono">{selectedProcess.exec_mode}</span>
          {#if selectedProcess.pid}
            <span class="detail-meta-chip font-mono">PID {selectedProcess.pid}</span>
          {/if}
          {#if selectedProcess.watch}
            <span class="watch-badge">watch</span>
          {/if}
        </div>
        <div class="drawer-proc-path font-mono" title={selectedProcess.script_path}>
          {selectedProcess.script_path}
        </div>
      </div>

      <!-- Drawer Subtabs Bar -->
      <div class="drawer-subtabs">
        <button
          class="drawer-tab-btn"
          class:active={drawerTab === 'vitals'}
          onclick={() => drawerTab = 'vitals'}
        >
          <Activity size={13} />
          <span>Metrics & Vitals</span>
        </button>
        <button
          class="drawer-tab-btn"
          class:active={drawerTab === 'env'}
          onclick={() => drawerTab = 'env'}
        >
          <KeyRound size={13} />
          <span>Environment ({Object.keys(selectedProcess.env_vars || {}).length})</span>
        </button>
      </div>

      {#if drawerTab === 'vitals'}
        <!-- 4 Live Gauge Cards -->
        <div class="vitals-kpi-row">
          <div class="vital-card">
            <div class="vital-card-top">
              <span class="vital-card-title">CPU Utilization</span>
              <Cpu size={15} class="text-accent" />
            </div>
            <span class="vital-value font-mono text-accent">{selectedProcess.cpu.toFixed(1)}%</span>
            <div class="v-track">
              <div
                class="v-bar"
                style="width: {Math.min(100, selectedProcess.cpu)}%; background: {selectedProcess.cpu > 80 ? 'var(--color-error)' : selectedProcess.cpu > 40 ? 'var(--color-warning)' : 'var(--color-accent)'};"
              ></div>
            </div>
            <svg class="vital-spark cpu-spark" viewBox="0 0 100 18" preserveAspectRatio="none">
              <polyline points={sparklinePoints(selectedHistory?.cpu || [], 100, 18, 100)} />
            </svg>
            <span class="vital-sub">Multi-core process load</span>
          </div>

          <div class="vital-card">
            <div class="vital-card-top">
              <span class="vital-card-title">Memory Heap</span>
              <HardDrive size={15} class="text-purple" />
            </div>
            <span class="vital-value font-mono text-purple">
              {formatBytes(selectedProcess.memory)}
              {#if selectedMemoryLimit}<span class="vital-limit">/ {memoryLimitLabel(selectedProcess.max_memory_restart)}</span>{/if}
            </span>
            <div class="v-track">
              <div
                class="v-bar"
                style="width: {Math.min(100, selectedMemoryLimit ? (selectedProcess.memory / selectedMemoryLimit) * 100 : (selectedProcess.memory / (1024 * 1024 * 1024)) * 100)}%; background: {selectedMemoryLimit && selectedProcess.memory / selectedMemoryLimit > 0.8 ? 'var(--color-warning)' : '#a855f7'};"
              ></div>
            </div>
            <svg class="vital-spark mem-spark" viewBox="0 0 100 18" preserveAspectRatio="none">
              <polyline
                points={sparklinePoints(selectedHistory?.mem || [], 100, 18, selectedMemoryLimit || undefined)}
              />
            </svg>
            <span class="vital-sub">RSS resident memory</span>
          </div>

          <div class="vital-card">
            <div class="vital-card-top">
              <span class="vital-card-title">Process Uptime</span>
              <Clock size={15} class="text-emerald" />
            </div>
            <span class="vital-value font-mono text-emerald">{selectedProcess.status === 'online' ? formatUptime(selectedProcess.uptime) : '–'}</span>
            <span class="vital-sub">PID: {selectedProcess.pid || '–'}</span>
          </div>

          <div class="vital-card">
            <div class="vital-card-top">
              <span class="vital-card-title">Restarts & Reliability</span>
              <RotateCw size={15} class={selectedProcess.unstable_restarts > 0 ? 'text-rose' : 'text-muted'} />
            </div>
            <span class="vital-value font-mono {selectedProcess.unstable_restarts > 0 ? 'text-rose' : ''}">
              {selectedProcess.restarts}
            </span>
            <span class="vital-sub {selectedProcess.unstable_restarts > 0 ? 'text-rose font-semibold' : ''}">
              {selectedProcess.unstable_restarts > 0 ? `${selectedProcess.unstable_restarts} unstable restarts!` : 'Stable runtime'}
            </span>
          </div>
        </div>

        <!-- Deep Execution Info Card -->
        <div class="vitals-info-card">
          <div class="card-section-header">
            <FileCode size={14} class="text-accent" />
            <h3>Execution Paths & Configuration</h3>
          </div>

          <div class="details-list">
            <div class="detail-row">
              <span class="detail-label">Script Entrypoint</span>
              <div class="detail-code-wrap">
                <code class="detail-code">{selectedProcess.script_path}</code>
                <button class="mini-copy-btn" onclick={() => copyValue(selectedProcess!.script_path, 'Script Path')}>
                  <Copy size={11} />
                </button>
              </div>
            </div>

            <div class="detail-row">
              <span class="detail-label">Working Directory (CWD)</span>
              <div class="detail-code-wrap">
                <code class="detail-code">{selectedProcess.cwd || '–'}</code>
                {#if selectedProcess.cwd}
                  <button class="mini-copy-btn" onclick={() => copyValue(selectedProcess!.cwd, 'Working Directory')}>
                    <Copy size={11} />
                  </button>
                {/if}
              </div>
            </div>

            <div class="detail-row">
              <span class="detail-label">Execution Mode</span>
              <span class="detail-val font-mono">{selectedProcess.exec_mode} ({selectedProcess.instances} instances)</span>
            </div>

            <div class="detail-row">
              <span class="detail-label">Namespace</span>
              <span class="detail-val font-mono">{selectedProcess.namespace || 'default'}</span>
            </div>

            {#if selectedProcess.node_version}
              <div class="detail-row">
                <span class="detail-label">Node.js Version</span>
                <span class="detail-val font-mono">{selectedProcess.node_version}</span>
              </div>
            {/if}

            {#if selectedProcess.interpreter}
              <div class="detail-row">
                <span class="detail-label">Interpreter</span>
                <span class="detail-val font-mono">{selectedProcess.interpreter}</span>
              </div>
            {/if}

            {#if selectedProcess.max_memory_restart}
              <div class="detail-row">
                <span class="detail-label">Memory Limit</span>
                <span class="detail-val font-mono">{selectedProcess.max_memory_restart}</span>
              </div>
            {/if}

            <div class="detail-row">
              <span class="detail-label">Watch Mode</span>
              <span class="detail-val">{selectedProcess.watch ? 'Enabled (auto-restarts on code change)' : 'Disabled'}</span>
            </div>

            {#if selectedProcess.args && selectedProcess.args.length > 0}
              <div class="detail-row">
                <span class="detail-label">Arguments</span>
                <code class="detail-code">{selectedProcess.args.join(' ')}</code>
              </div>
            {/if}
          </div>
        </div>

        <!-- Log Files Card -->
        <div class="vitals-info-card">
          <div class="card-section-header">
            <FileText size={14} class="text-accent" />
            <h3>Log File Locations</h3>
          </div>

          <div class="details-list">
            <div class="detail-row">
              <span class="detail-label">Stdout Log Path</span>
              <div class="detail-code-wrap">
                <code class="detail-code">{selectedProcess.out_log_path}</code>
                <button class="mini-copy-btn" onclick={() => copyValue(selectedProcess!.out_log_path, 'Stdout Log Path')}>
                  <Copy size={11} />
                </button>
              </div>
            </div>

            <div class="detail-row">
              <span class="detail-label">Stderr Log Path</span>
              <div class="detail-code-wrap">
                <code class="detail-code">{selectedProcess.err_log_path}</code>
                <button class="mini-copy-btn" onclick={() => copyValue(selectedProcess!.err_log_path, 'Stderr Log Path')}>
                  <Copy size={11} />
                </button>
              </div>
            </div>

            <div class="detail-row">
              <span class="detail-label">PM2 Home Dir</span>
              <code class="detail-code">{systemStatus?.pm2_home}</code>
            </div>

            <div class="detail-row">
              <span class="detail-label">Node Runtime</span>
              <span class="detail-val font-mono">{systemStatus?.node_version || 'Node.js'}</span>
            </div>
          </div>
        </div>

      {:else if drawerTab === 'env'}
        <!-- Environment Variables -->
        <div class="env-tab-wrap">
          <div class="env-tab-toolbar">
            <SearchBar
              bind:value={envSearchQuery}
              placeholder="Search environment keys or values..."
              style="margin: 0; flex: 1; min-width: 0;"
            />
            <span class="env-mask-note" title="Keys such as TOKEN, SECRET, PASSWORD and API_KEY are masked">
              <Eye size={12} /> Sensitive values are masked
            </span>
          </div>

          {#if filteredEnvVars.length === 0}
            <div class="empty-env-box">
              <KeyRound size={26} class="text-muted" />
              <p>No environment variables match the search filter.</p>
            </div>
          {:else}
            <div class="env-table-wrap">
              <Table tableAction={tableFeatures} showDensityToggle={false} style="border:none; border-radius:0; table-layout: fixed; width: 100%;">
                <thead>
                  <tr>
                    <th style="width: 35%; min-width: 140px;">Variable Name</th>
                    <th style="width: 60%;">Value</th>
                    <th style="width: 5%; min-width: 40px; text-align: right;"></th>
                  </tr>
                </thead>
                <tbody>
                  {#each filteredEnvVars as [k, v]}
                    <tr>
                      <td class="font-mono" style="font-weight: 600; color: var(--color-accent); vertical-align: top; padding-top: 9px;">
                        {k}
                      </td>
                      <td
                        class="font-mono"
                        style="word-break: break-all; vertical-align: top; padding-top: 9px;"
                        title={envIsSensitive(k) && !revealedEnvKeys.has(k) ? 'Sensitive value hidden' : v || ''}
                      >
                        {#if v === '' || v === undefined || v === null}
                          <span class="empty-env-tag font-mono">(empty string)</span>
                        {:else}
                          <span>{envDisplayValue(k, v)}</span>
                        {/if}
                      </td>
                      <td style="text-align: right; vertical-align: top; padding-top: 6px; white-space: nowrap;">
                        {#if envIsSensitive(k)}
                          <button
                            class="action-btn"
                            onclick={() => toggleEnvReveal(k)}
                            title={revealedEnvKeys.has(k) ? 'Hide value' : 'Reveal value'}
                          >
                            <Eye size={13} />
                          </button>
                        {/if}
                        <button
                          class="action-btn"
                          onclick={() => copyValue(v || '', k)}
                          title="Copy value"
                        >
                          <Copy size={13} />
                        </button>
                      </td>
                    </tr>
                  {/each}
                </tbody>
              </Table>
            </div>
          {/if}
        </div>
      {/if}
    </div>
  </SideDrawer>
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
/* Drawer Styles */ .drawer-actions-row {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
  }.drawer-body-wrap {
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: 4px 0;
  }.drawer-proc-overview {
    background: var(--color-bg-base);
    border: 1px solid var(--color-border);
    border-radius: 10px;
    padding: 12px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }.drawer-proc-main {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }.drawer-proc-name {
    font-size: 14px;
    font-weight: 700;
    color: var(--color-text-primary);
  }.drawer-proc-path {
    font-size: 11.5px;
    color: var(--color-text-secondary);
    word-break: break-all;
  }.drawer-subtabs {
    display: flex;
    gap: 6px;
    border-bottom: 1px solid var(--color-border-subtle);
    padding-bottom: 8px;
  }.drawer-tab-btn {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 6px 12px;
    border-radius: 8px;
    border: 1px solid var(--color-border);
    background: var(--color-bg-raised);
    color: var(--color-text-secondary);
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
    transition: all 0.15s ease;
  }.drawer-tab-btn:hover {
    color: var(--color-text-primary);
  }.drawer-tab-btn.active {
    background: var(--color-accent-muted);
    color: var(--color-accent);
    border-color: var(--color-accent);
  }.detail-meta-chip {
    font-size: 11px;
    color: var(--color-text-secondary);
    background: var(--color-bg-raised);
    padding: 1px 6px;
    border-radius: 4px;
  }.watch-badge {
    font-size: 10px;
    font-weight: 600;
    background: rgba(0, 218, 243, 0.12);
    color: var(--color-accent);
    border: 1px solid rgba(0, 218, 243, 0.3);
    padding: 1px 6px;
    border-radius: 4px;
  }/* ── TAB 2: VITALS & METRICS ── */ .vitals-tab-wrap {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding-right: 4px;
  }.vitals-kpi-row {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 10px;
  }
@media (max-width: 1200px) {.vitals-kpi-row {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
}.vital-card {
    background: var(--color-bg-raised);
    border: 1px solid var(--color-border-subtle);
    border-radius: 10px;
    padding: 12px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }.vital-card-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }.vital-card-title {
    font-size: 11px;
    font-weight: 600;
    color: var(--color-text-secondary);
  }.vital-value {
    font-size: 20px;
    font-weight: 700;
  }.vital-sub {
    font-size: 11px;
    color: var(--color-text-muted);
  }.v-track {
    height: 5px;
    background: var(--color-bg-surface);
    border-radius: 3px;
    overflow: hidden;
    margin-top: 2px;
  }.v-bar {
    height: 100%;
    border-radius: 3px;
    transition: width 0.3s ease;
  }.vitals-sections-grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
  }
@media (max-width: 1100px) {.vitals-sections-grid {
      grid-template-columns: 1fr;
    }
}.vitals-info-card {
    background: var(--color-bg-raised);
    border: 1px solid var(--color-border-subtle);
    border-radius: 10px;
    padding: 14px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }.card-section-header {
    display: flex;
    align-items: center;
    gap: 8px;
  }.card-section-header h3 {
    font-size: 13px;
    font-weight: 600;
    color: var(--color-text-primary);
    margin: 0;
  }.details-list {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }.detail-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    font-size: 12px;
    gap: 12px;
    padding-bottom: 6px;
    border-bottom: 1px solid var(--color-border-subtle);
  }.detail-label {
    color: var(--color-text-muted);
    font-weight: 500;
    flex-shrink: 0;
  }.detail-val {
    color: var(--color-text-primary);
    font-weight: 600;
    text-align: right;
  }.detail-code-wrap {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }.detail-code {
    font-family: var(--font-mono, monospace);
    font-size: 11px;
    background: var(--color-bg-surface);
    padding: 2px 6px;
    border-radius: 4px;
    border: 1px solid var(--color-border-subtle);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 260px;
  }.mini-copy-btn {
    background: transparent;
    border: none;
    padding: 2px 4px;
    color: var(--color-text-muted);
    cursor: pointer;
    border-radius: 3px;
  }.mini-copy-btn:hover {
    color: var(--color-accent);
    background: var(--color-bg-hover);
  }/* ── TAB 3: ENVIRONMENT TAB ── */ .env-tab-wrap {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }.env-tab-toolbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }.env-count-pill {
    font-size: 11px;
    color: var(--color-text-muted);
    background: var(--color-bg-raised);
    padding: 3px 8px;
    border-radius: 6px;
    border: 1px solid var(--color-border-subtle);
  }.env-table-wrap {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    border: 1px solid var(--color-border-subtle);
    border-radius: 8px;
    background: var(--color-bg-raised);
  }.env-table {
    width: 100%;
    border-collapse: collapse;
    font-size: 12px;
  }.env-key {
    color: var(--color-accent);
    font-weight: 600;
  }.env-val {
    color: var(--color-text-primary);
    word-break: break-all;
  }.empty-env-tag {
    color: var(--color-text-muted);
    font-style: italic;
    font-size: 11px;
    opacity: 0.7;
  }.env-copy-btn {
    background: transparent;
    border: none;
    color: var(--color-text-muted);
    cursor: pointer;
    padding: 3px;
    border-radius: 4px;
  }.env-copy-btn:hover {
    color: var(--color-text-primary);
    background: var(--color-bg-hover);
  }.empty-env-box {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    height: 100%;
    min-height: 180px;
    gap: 8px;
    color: var(--color-text-muted);
    font-size: 12px;
  }/* ═════════════════════════════════════════════════════════════════════════ */ /* STATUS BADGES & PILLS */ /* ═════════════════════════════════════════════════════════════════════════ */ .status-badge {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 2px 8px;
    border-radius: 6px;
    font-size: 11px;
    font-weight: 600;
    text-transform: capitalize;
  }.status-online {
    background: rgba(16, 185, 129, 0.12);
    color: #34d399;
    border: 1px solid rgba(16, 185, 129, 0.3);
  }.status-stopped {
    background: var(--color-bg-raised);
    color: var(--color-text-muted);
    border: 1px solid var(--color-border);
  }.status-errored {
    background: rgba(244, 63, 94, 0.12);
    color: #fb7185;
    border: 1px solid rgba(244, 63, 94, 0.3);
  }.vital-spark {
    width: 100%;
    height: 20px;
    margin-top: 4px;
  }.vital-spark polyline {
    fill: none;
    stroke-width: 1.5px;
    stroke-linejoin: round;
    stroke-linecap: round;
  }.vital-spark.cpu-spark polyline {
    stroke: var(--color-accent);
  }.vital-spark.mem-spark polyline {
    stroke: #a855f7;
  }.vital-limit {
    font-size: 10px;
    color: var(--color-text-muted);
    font-weight: 500;
  }.env-mask-note {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 10px;
    color: var(--color-text-muted);
    white-space: nowrap;
  }</style>
