<script lang="ts">
  import { Check, CheckCircle2, Copy, Database, FileText, Folder, Info, Layers, Play, RefreshCcw, RotateCw, Save, Settings, Shield, Square, Trash2 } from '@lucide/svelte';
  import Badge from '../../components/ui/Badge.svelte';
  import Button from '../../components/ui/Button.svelte';
  import { formatBytes, formatRelativeTime } from './pm2Format';
  import type { Pm2DumpInfo, Pm2LogOverview, Pm2Process, Pm2SavedDumpApp, Pm2StartupStatus, Pm2SystemStatus } from './types';

  let {
    systemStatus,
    startupStatus,
    startupStatusKnown,
    startupActionBusy,
    logOverview,
    logOverviewLoading,
    savedDumpApps,
    dumpInfo,
    copiedCommand,
    copyToClipboard,
    promptSetStartupEnabled,
    openLogFolder,
    loadLogOverview,
    promptFlushLogs,
    handleSaveDump,
    handleResurrect,
    promptResurrect,
    handleStartSavedApp,
    handleProcessAction,
    promptDeleteSavedApp,
  }: {
    systemStatus: Pm2SystemStatus;
    startupStatus: Pm2StartupStatus | null;
    startupStatusKnown: boolean;
    startupActionBusy: boolean;
    logOverview: Pm2LogOverview | null;
    logOverviewLoading: boolean;
    savedDumpApps: Pm2SavedDumpApp[];
    dumpInfo: Pm2DumpInfo | null;
    copiedCommand: string | null;
    copyToClipboard: (text: string, label: string) => void;
    promptSetStartupEnabled: (enable: boolean) => void;
    openLogFolder: () => void | Promise<void>;
    loadLogOverview: () => void | Promise<void>;
    promptFlushLogs: (proc?: Pm2Process | null) => void;
    handleSaveDump: () => unknown;
    handleResurrect: () => unknown;
    promptResurrect: () => void;
    handleStartSavedApp: (app: Pm2SavedDumpApp) => unknown;
    handleProcessAction: (action: string, target: string | number, confirmed?: boolean) => unknown;
    promptDeleteSavedApp: (app: Pm2SavedDumpApp) => void;
  } = $props();
</script>

        <div class="pm2-scope-note">
          <Info size={14} class="flex-shrink-0" />
          <div>
            <strong>Scope: current user only</strong>
            <p>
              This view reads the PM2 instance for
              <code>{startupStatus?.user || 'the current user'}</code> in
              <code>{systemStatus.pm2_home}</code>. Apps started by root or another Linux user
              are not visible from this page.
            </p>
          </div>
        </div>

        <div class="daemon-grid">
          <!-- Daemon Status Card -->
          <div class="daemon-card">
            <div class="daemon-card-header">
              <div class="icon-bubble">
                <Settings size={18} class="text-accent" />
              </div>
              <div>
                <h3>PM2 Daemon Runtime</h3>
                <p>System runtime environment & directories</p>
              </div>
            </div>

            <div class="details-list">
              <div class="detail-row">
                <span class="detail-label">PM2 Home Directory</span>
                <code class="detail-code">{systemStatus.pm2_home}</code>
              </div>
              <div class="detail-row">
                <span class="detail-label">Executable Path</span>
                <code class="detail-code">{systemStatus.executable_path || 'Standard Path'}</code>
              </div>
              <div class="detail-row">
                <span class="detail-label">Node.js Version</span>
                <span class="detail-val font-mono">{systemStatus.node_version || '–'}</span>
              </div>
              <div class="detail-row">
                <span class="detail-label">NPM Version</span>
                <span class="detail-val font-mono">{systemStatus.npm_version || '–'}</span>
              </div>
              <div class="detail-row">
                <span class="detail-label">Daemon Active</span>
                <span class="detail-val text-emerald">
                  <CheckCircle2 size={14} />
                  {systemStatus.daemon_running ? 'Running' : 'Ready'}
                </span>
              </div>
            </div>

            <div class="card-footer-actions">
              <Button variant="outline" size="sm" onclick={handleSaveDump}>
                <Save size={13} />
                <span>Save Dump State</span>
              </Button>
              <Button variant="outline" size="sm" onclick={handleResurrect}>
                <RefreshCcw size={13} />
                <span>Resurrect State</span>
              </Button>
            </div>
          </div>

          <!-- Systemd Startup Hook Card -->
          <div class="daemon-card">
            <div class="daemon-card-header">
              <div class="icon-bubble" style="background: rgba(16, 185, 129, 0.12); color: #34d399;">
                <Shield size={18} />
              </div>
              <div>
                <h3>Systemd Startup Hook</h3>
                <p>Keep Node.js apps running automatically across system reboots</p>
              </div>
            </div>

            <div class="details-list">
              <div class="detail-row">
                <span class="detail-label">Startup Service Status</span>
                {#if !startupStatusKnown}
                  <Badge variant="info">Status Unavailable</Badge>
                {:else if startupStatus?.is_enabled}
                  <Badge variant="success">Enabled (pm2-{startupStatus?.user})</Badge>
                {:else if startupStatus?.unit_file_state === 'disabled'}
                  <Badge variant="warning">Installed · Disabled</Badge>
                {:else if startupStatus?.unit_exists}
                  <Badge variant="warning">Installed · Not enabled at boot</Badge>
                {:else}
                  <Badge variant="muted">Not Configured</Badge>
                {/if}
              </div>
              <div class="detail-row">
                <span class="detail-label">Active User</span>
                <span class="detail-val font-mono">{startupStatus?.user || 'user'}</span>
              </div>
            </div>

            {#if startupStatusKnown && startupStatus?.unit_exists}
              <div class="card-footer-actions">
                {#if startupStatus?.is_enabled}
                  <Button
                    variant="danger"
                    size="xs"
                    disabled={startupActionBusy}
                    loading={startupActionBusy}
                    onclick={() => promptSetStartupEnabled(false)}
                  >
                    Disable boot startup
                  </Button>
                {:else}
                  <Button
                    size="xs"
                    disabled={startupActionBusy}
                    loading={startupActionBusy}
                    onclick={() => promptSetStartupEnabled(true)}
                  >
                    Enable boot startup
                  </Button>
                {/if}
              </div>
            {/if}

            <div class="startup-hint-box">
              <p class="hint-title">To enable PM2 systemd boot auto-start, run this command in terminal:</p>
              <div class="code-terminal">
                <code>{startupStatus?.startup_command_hint || `pm2 startup systemd -u ${startupStatus?.user || 'user'}`}</code>
                <button
                  class="copy-btn"
                  onclick={() => copyToClipboard(startupStatus?.startup_command_hint || 'pm2 startup', 'startup')}
                >
                  {#if copiedCommand === 'startup'}
                    <Check size={14} class="text-emerald" />
                  {:else}
                    <Copy size={14} />
                  {/if}
                </button>
              </div>
            </div>
          </div>

          <!-- Log Health & Rotation Card -->
          <div class="daemon-card log-health-card">
            <div class="daemon-card-header">
              <div class="icon-bubble" style="background: rgba(56, 189, 248, 0.12); color: #38bdf8;">
                <FileText size={18} />
              </div>
              <div>
                <h3>Log Health &amp; Rotation</h3>
                <p>
                  {logOverview?.directory || `${systemStatus.pm2_home}/logs`}
                </p>
              </div>
            </div>

            {#if logOverviewLoading && !logOverview}
              <p class="daemon-note">
                <RotateCw size={13} class="spin" /> Measuring log files…
              </p>
            {:else if logOverview}
              <div class="log-health-summary">
                <div>
                  <span class="log-health-label">Total log size</span>
                  <strong class="log-health-value font-mono">{formatBytes(logOverview.total_size)}</strong>
                </div>
                <div>
                  <span class="log-health-label">pm2-logrotate</span>
                  {#if logOverview.logrotate_installed}
                    <span class="badge badge-success">
                      Installed{logOverview.logrotate_version ? ` v${logOverview.logrotate_version}` : ''}
                    </span>
                  {:else}
                    <span class="badge badge-neutral">Not installed</span>
                  {/if}
                </div>
              </div>

              {#if logOverview.files.length > 0}
                <div class="log-file-list">
                  {#each logOverview.files as file}
                    <div class="log-file-row">
                      <span class="log-file-name font-mono" title={file.name}>{file.name}</span>
                      <span class="log-file-size font-mono">{formatBytes(file.size)}</span>
                    </div>
                  {/each}
                  {#if logOverview.hidden_files}
                    <div class="log-file-row log-file-more">
                      <span>+{logOverview.hidden_files} more files</span>
                    </div>
                  {/if}
                </div>
              {:else}
                <p class="daemon-note">No log files have been written yet.</p>
              {/if}

              {#if !logOverview.logrotate_installed}
                <div class="logrotate-install">
                  <p>Install rotation to stop logs from growing without limit:</p>
                  <div class="code-terminal">
                    <code>pm2 install pm2-logrotate</code>
                    <button
                      class="copy-btn"
                      onclick={() => copyToClipboard('pm2 install pm2-logrotate', 'logrotate')}
                      title="Copy install command"
                    >
                      {#if copiedCommand === 'logrotate'}
                        <Check size={14} class="text-emerald" />
                      {:else}
                        <Copy size={14} />
                      {/if}
                    </button>
                  </div>
                </div>
              {/if}
            {:else}
              <p class="daemon-note">Log metrics are unavailable.</p>
            {/if}

            <div class="card-footer-actions">
              <Button variant="outline" size="sm" onclick={openLogFolder} title="Open the PM2 log directory">
                <Folder size={12} />
                <span>Open folder</span>
              </Button>
              <Button
                variant="outline"
                size="sm"
                onclick={loadLogOverview}
                disabled={logOverviewLoading}
                title="Measure log files again"
              >
                <RefreshCcw size={12} class={logOverviewLoading ? 'spin' : ''} />
                <span>Refresh</span>
              </Button>
              <Button variant="outline" size="sm" onclick={() => promptFlushLogs(null)} title="Empty every PM2 log file">
                <Trash2 size={12} class="text-amber" />
                <span>Flush all</span>
              </Button>
            </div>
          </div>

          <!-- Saved Applications Snapshot Catalog Card (Full Width) -->
          <div class="daemon-card dump-catalog-card">
            <div class="daemon-card-header">
              <div class="icon-bubble" style="background: rgba(168, 85, 247, 0.12); color: #c084fc;">
                <Database size={18} />
              </div>
              <div class="catalog-header-flex">
                <div>
                  <h3>Saved Applications Snapshot</h3>
                  <p>
                    Applications persisted in <code>{systemStatus.pm2_home}/dump.pm2</code>
                    ({savedDumpApps.length} apps saved)
                    {#if dumpInfo?.exists}
                      · last saved {formatRelativeTime(dumpInfo.modified)}
                      ({(dumpInfo.size / 1024).toFixed(1)} KB)
                    {:else}
                      · no dump file yet
                    {/if}
                  </p>
                </div>
                <div class="catalog-header-actions">
                  <Button variant="outline" size="sm" onclick={handleSaveDump} title="Overwrite dump with current running processes">
                    <Save size={13} />
                    <span>Save Current Fleet</span>
                  </Button>
                  <Button variant="primary" size="sm" onclick={promptResurrect} title="Restore all saved processes into active PM2 memory">
                    <RefreshCcw size={13} />
                    <span>Resurrect All ({savedDumpApps.length})</span>
                  </Button>
                </div>
              </div>
            </div>

            {#if savedDumpApps.length === 0}
              <div class="catalog-empty">
                <Layers size={36} class="text-muted" />
                <h4>No Applications Saved in PM2 Dump</h4>
                <p>Launch your applications in the Fleet Console and click <strong>"Save Dump"</strong> to persist them across system reboots.</p>
              </div>
            {:else}
              <div class="saved-apps-grid">
                {#each savedDumpApps as app}
                  <div class="saved-app-card" class:running={app.is_currently_running}>
                    <div class="saved-app-top">
                      <div class="saved-app-identity">
                        <span class="status-dot {app.is_currently_running ? 'online' : 'stopped'}"></span>
                        <span class="saved-app-name font-mono">{app.name}</span>
                        {#if app.namespace && app.namespace !== 'default'}
                          <span class="mode-badge" title="PM2 namespace">{app.namespace}</span>
                        {/if}
                        <span class="mode-badge {app.exec_mode.includes('cluster') ? 'cluster' : 'fork'}">
                          {app.exec_mode.includes('cluster') ? `cluster (${app.instances})` : 'fork'}
                        </span>
                      </div>
                      <span class="state-pill {app.is_currently_running ? 'online' : 'inactive'}">
                        {app.is_currently_running ? `● Online (#${app.current_pm_id ?? '–'})` : '○ Saved (Offline)'}
                      </span>
                    </div>

                    <div class="saved-app-paths">
                      <div class="path-row">
                        <span class="path-label">Script</span>
                        <code class="path-code font-mono" title={app.script_path}>{app.script_path}</code>
                      </div>
                      {#if app.cwd}
                        <div class="path-row">
                          <span class="path-label">CWD</span>
                          <code class="path-code font-mono" title={app.cwd}>{app.cwd}</code>
                        </div>
                      {/if}
                    </div>

                    <div class="saved-app-footer">
                      <div class="saved-app-actions">
                        {#if !app.is_currently_running}
                          <Button
                            variant="primary"
                            size="xs"
                            onclick={() => handleStartSavedApp(app)}
                            title="Launch this saved application"
                          >
                            <Play size={12} />
                            <span>Run App</span>
                          </Button>
                        {:else}
                          <Button
                            variant="outline"
                            size="xs"
                            onclick={() => handleProcessAction('restart', app.current_pm_id!)}
                            title="Restart application"
                          >
                            <RotateCw size={12} />
                            <span>Restart</span>
                          </Button>
                          <Button
                            variant="outline"
                            size="xs"
                            onclick={() => handleProcessAction('stop', app.current_pm_id!)}
                            title="Stop application"
                          >
                            <Square size={12} />
                            <span>Stop</span>
                          </Button>
                        {/if}

                        <Button
                          variant="ghost"
                          size="xs"
                          onclick={() => promptDeleteSavedApp(app)}
                          title="Remove this app entry from dump.pm2"
                        >
                          <Trash2 size={12} class="text-error" />
                        </Button>
                      </div>
                    </div>
                  </div>
                {/each}
              </div>
            {/if}
          </div>
        </div>

<style>
  .mode-badge {
    display: inline-flex;
    align-items: center;
    padding: 1px 6px;
    border-radius: 4px;
    font-size: 10px;
    font-weight: 700;
    text-transform: uppercase;
    background: var(--color-bg-raised);
    border: 1px solid var(--color-border);
    color: var(--color-text-secondary);
  }
  .mode-badge.cluster { color: var(--color-info); border-color: rgba(56, 189, 248, 0.35); }
  .status-dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    flex-shrink: 0;
    position: relative;
  }
  .status-dot.online { background: var(--color-success, #10b981); }
  .status-dot.stopped { background: var(--color-text-muted, #71717a); }
/* ═════════════════════════════════════════════════════════════════════════ */ /* VIEW 3: DAEMON RUNTIME & STARTUP */ /* ═════════════════════════════════════════════════════════════════════════ */ .pm2-scope-note {
    flex-shrink: 0;
    display: flex;
    align-items: flex-start;
    gap: 8px;
    margin-bottom: 12px;
    padding: 9px 12px;
    border: 1px solid var(--color-border);
    border-radius: 10px;
    background: var(--color-bg-card);
    color: var(--color-text-secondary);
    font-size: 11.5px;
  }.pm2-scope-note strong {
    display: block;
    margin-bottom: 1px;
    color: var(--color-text-primary);
  }.pm2-scope-note p {
    margin: 0;
    line-height: 1.45;
  }.pm2-scope-note code {
    font-family: var(--font-mono);
    font-size: 10.5px;
    color: var(--color-accent);
  }.daemon-grid {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 14px;
    overflow-y: auto;
  }
@media (max-width: 1000px) {.daemon-grid {
      grid-template-columns: 1fr;
    }
}.daemon-card {
    background: var(--color-bg-card);
    border: 1px solid var(--color-border);
    border-radius: 12px;
    padding: 18px;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }.daemon-card-header {
    display: flex;
    align-items: center;
    gap: 12px;
  }.icon-bubble {
    width: 38px;
    height: 38px;
    border-radius: 10px;
    background: var(--color-accent-muted);
    display: flex;
    align-items: center;
    justify-content: center;
  }.daemon-card-header h3 {
    font-size: 14px;
    font-weight: 600;
    margin: 0;
  }.daemon-card-header p {
    font-size: 12px;
    color: var(--color-text-muted);
    margin: 0;
  }.card-footer-actions {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 4px;
    flex-wrap: wrap;
  }.log-health-summary {
    display: flex;
    justify-content: space-between;
    gap: 12px;
    flex-wrap: wrap;
  }.log-health-card {
    grid-column: 1 / -1;
  }.log-health-label {
    display: block;
    margin-bottom: 2px;
    font-size: 9.5px;
    font-weight: 600;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: var(--color-text-muted);
  }.log-health-value {
    font-size: 16px;
    color: var(--color-text-primary);
  }.log-file-list {
    display: flex;
    flex-direction: column;
    gap: 2px;
    max-height: 150px;
    overflow-y: auto;
    padding: 6px 8px;
    border: 1px solid var(--color-border-subtle);
    border-radius: 8px;
    background: var(--color-bg-surface);
  }.log-file-row {
    display: flex;
    justify-content: space-between;
    gap: 10px;
    font-size: 10.5px;
  }.log-file-name {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--color-text-secondary);
  }.log-file-size {
    flex-shrink: 0;
    color: var(--color-text-muted);
  }.log-file-more {
    padding-top: 3px;
    border-top: 1px dashed var(--color-border-subtle);
    color: var(--color-text-muted);
    font-size: 10px;
  }.logrotate-install {
    display: flex;
    flex-direction: column;
    gap: 5px;
  }.logrotate-install p {
    margin: 0;
    font-size: 10.5px;
    color: var(--color-text-muted);
  }.daemon-note {
    display: flex;
    align-items: center;
    gap: 6px;
    margin: 0;
    font-size: 11px;
    color: var(--color-text-muted);
  }.startup-hint-box {
    display: flex;
    flex-direction: column;
    gap: 8px;
    background: var(--color-bg-raised);
    border: 1px solid var(--color-border-subtle);
    border-radius: 8px;
    padding: 12px;
  }.hint-title {
    font-size: 12px;
    color: var(--color-text-secondary);
    margin: 0;
  }.badge {
    display: inline-flex;
    padding: 2px 8px;
    border-radius: 6px;
    font-size: 11px;
    font-weight: 600;
  }.badge-success {
    background: rgba(16, 185, 129, 0.12);
    color: #34d399;
    border: 1px solid rgba(16, 185, 129, 0.3);
  }.badge-neutral {
    background: var(--color-bg-surface);
    color: var(--color-text-muted);
    border: 1px solid var(--color-border-subtle);
  }/* Dump Catalog Full-Width Card */ .dump-catalog-card {
    grid-column: 1 / -1;
  }.catalog-header-flex {
    display: flex;
    align-items: center;
    justify-content: space-between;
    width: 100%;
    gap: 12px;
  }.catalog-header-actions {
    display: flex;
    align-items: center;
    gap: 8px;
  }.catalog-empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    padding: 30px 20px;
    text-align: center;
    gap: 8px;
    color: var(--color-text-muted);
  }.catalog-empty h4 {
    font-size: 14px;
    color: var(--color-text-primary);
    margin: 0;
  }.catalog-empty p {
    font-size: 12px;
    margin: 0;
  }.saved-apps-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(320px, 1fr));
    gap: 12px;
  }.saved-app-card {
    background: var(--color-bg-raised);
    border: 1px solid var(--color-border-subtle);
    border-radius: 10px;
    padding: 14px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    transition: all 0.15s ease;
  }.saved-app-card:hover {
    border-color: var(--color-border);
    transform: translateY(-1px);
    box-shadow: 0 4px 12px rgba(0, 0, 0, 0.05);
  }.saved-app-card.running {
    border-color: rgba(16, 185, 129, 0.3);
  }.saved-app-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }.saved-app-identity {
    display: flex;
    align-items: center;
    gap: 6px;
    overflow: hidden;
  }.saved-app-name {
    font-size: 13px;
    font-weight: 600;
    color: var(--color-text-primary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }.state-pill {
    font-size: 10.5px;
    font-weight: 600;
    padding: 2px 7px;
    border-radius: 6px;
    white-space: nowrap;
  }.state-pill.online {
    background: rgba(16, 185, 129, 0.12);
    color: #34d399;
    border: 1px solid rgba(16, 185, 129, 0.3);
  }.state-pill.inactive {
    background: var(--color-bg-surface);
    color: var(--color-text-muted);
    border: 1px solid var(--color-border-subtle);
  }.saved-app-paths {
    display: flex;
    flex-direction: column;
    gap: 4px;
    background: var(--color-bg-surface);
    border: 1px solid var(--color-border-subtle);
    border-radius: 6px;
    padding: 8px 10px;
  }.path-row {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 11px;
    overflow: hidden;
  }.path-label {
    font-weight: 600;
    color: var(--color-text-muted);
    width: 38px;
    flex-shrink: 0;
  }.path-code {
    color: var(--color-text-secondary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    font-size: 11px;
  }.saved-app-footer {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    margin-top: 2px;
  }.saved-app-actions {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .details-list { display: flex; flex-direction: column; gap: 8px; }
  .detail-row {
    display: flex; justify-content: space-between; align-items: center;
    font-size: 12px; gap: 12px; padding-bottom: 6px;
    border-bottom: 1px solid var(--color-border-subtle);
  }
  .detail-label { color: var(--color-text-muted); font-weight: 500; flex-shrink: 0; }
  .detail-val { color: var(--color-text-primary); font-weight: 600; text-align: right; }
  .detail-code {
    font-family: var(--font-mono, monospace); font-size: 11px;
    background: var(--color-bg-surface); padding: 2px 6px; border-radius: 4px;
    border: 1px solid var(--color-border-subtle);
    white-space: nowrap; overflow: hidden; text-overflow: ellipsis; max-width: 260px;
  }
  .code-terminal {
    display: flex; align-items: center; justify-content: space-between;
    background: #090d13; border: 1px solid rgba(255, 255, 255, 0.08);
    border-radius: 6px; padding: 6px 10px;
  }
  .code-terminal code {
    font-family: var(--font-mono, monospace); font-size: 12px; color: #38bdf8;
  }
  .copy-btn {
    background: transparent; border: none; color: #94a3b8; cursor: pointer;
    padding: 2px 4px; border-radius: 4px; display: flex; align-items: center;
  }
  .copy-btn:hover { color: #f8fafc; }
</style>
