<script lang="ts">
  import { AlertTriangle, ArrowDown, Check, Clock, Copy, Database, Download, FileCode, FileText, Folder, Info, Layers, LayoutGrid, Pause, Play, Plus, RefreshCcw, RotateCw, Save, Square, Table2, Terminal, Trash2, Zap } from '@lucide/svelte';
  import Button from '../../components/ui/Button.svelte';
  import Badge from '../../components/ui/Badge.svelte';
  import EmptyState from '../../components/ui/EmptyState.svelte';
  import Table from '../../components/ui/Table.svelte';
  import SearchBar from '../../components/ui/SearchBar.svelte';
  import Select from '../../components/ui/Select.svelte';
  import SideDrawer from '../../components/SideDrawer.svelte';
  import KebabMenu from '../../components/KebabMenu.svelte';
  import { formatBytes, formatRelativeTime, formatUptime, memoryLimitLabel, parseMemoryLimit, sparklinePoints } from './pm2Format';
  import type { ParsedLogLine, Pm2DumpInfo, Pm2LogFileInfo, Pm2Process, Pm2SavedDumpApp } from './types';

  let {
    activeTab = $bindable('fleet'),
    processes,
    savedDumpApps,
    searchQuery = $bindable(''),
    processSortKey = $bindable('name'),
    processSortAsc = $bindable(true),
    namespaceFilter = $bindable('all'),
    statusFilter = $bindable('all'),
    fleetView = $bindable('table'),
    filteredProcesses,
    namespaceOptions,
    selectedProcess,
    processHistory,
    dumpInfo,
    dumpDrift,
    showLaunchModal = $bindable(false),
    showLogsDrawer = $bindable(false),
    showProcessDrawer = $bindable(false),
    selectedLogType = $bindable('combined'),
    logTailLines = $bindable('200'),
    logSearchQuery = $bindable(''),
    logErrorsOnly = $bindable(false),
    logAutoRefresh = $bindable(true),
    logRefreshInterval,
    logFollow = $bindable(true),
    logLoading,
    parsedLogs,
    currentLogFile,
    logAtBottom = $bindable(true),
    logContainerRef = $bindable(null),
    copiedLogs,
    exportingLog,
    promptResurrect,
    handleStartSavedApp,
    handleSaveDump,
    handleSelectProcess,
    handleProcessAction,
    openProcessContextMenu,
    openLogsForProcess,
    copyPm2Command,
    openScaleModal,
    promptFlushLogs,
    promptDeleteProcess,
    loadLogs,
    jumpToLatest,
    handleLogScroll,
    openLogFolder,
    downloadLogFile,
    copyCurrentLogs,
    toggleProcessSort,
  }: {
    activeTab?: 'fleet' | 'ecosystem' | 'daemon';
    processes: Pm2Process[];
    savedDumpApps: Pm2SavedDumpApp[];
    searchQuery?: string;
    processSortKey?: 'name' | 'status' | 'cpu' | 'memory' | 'restarts' | 'uptime' | 'instances';
    processSortAsc?: boolean;
    namespaceFilter?: string;
    statusFilter?: 'all' | 'online' | 'stopped' | 'errored';
    fleetView?: 'cards' | 'table';
    filteredProcesses: Pm2Process[];
    namespaceOptions: string[];
    selectedProcess: Pm2Process | null;
    processHistory: Record<number, { cpu: number[]; mem: number[] }>;
    dumpInfo: Pm2DumpInfo | null;
    dumpDrift: { hasDrift: boolean; noDump: boolean; notSaved: Pm2Process[]; notRunning: Pm2SavedDumpApp[] };
    showLaunchModal?: boolean;
    showLogsDrawer?: boolean;
    showProcessDrawer?: boolean;
    selectedLogType?: 'combined' | 'err';
    logTailLines?: string;
    logSearchQuery?: string;
    logErrorsOnly?: boolean;
    logAutoRefresh?: boolean;
    logRefreshInterval: number;
    logFollow?: boolean;
    logLoading: boolean;
    parsedLogs: ParsedLogLine[];
    currentLogFile: Pm2LogFileInfo | null;
    logAtBottom?: boolean;
    logContainerRef?: HTMLDivElement | null;
    copiedLogs: boolean;
    exportingLog: boolean;
    promptResurrect: () => void;
    handleStartSavedApp: (app: Pm2SavedDumpApp) => unknown;
    handleSaveDump: () => unknown;
    handleSelectProcess: (id: number, openDetails?: boolean) => void;
    handleProcessAction: (action: string, target: string | number, confirmed?: boolean) => unknown;
    openProcessContextMenu: (event: MouseEvent, proc: Pm2Process) => void;
    openLogsForProcess: (proc: Pm2Process) => void;
    copyPm2Command: (proc: Pm2Process) => void | Promise<void>;
    openScaleModal: (proc: Pm2Process) => void;
    promptFlushLogs: (proc?: Pm2Process | null) => void;
    promptDeleteProcess: (proc: Pm2Process) => void;
    loadLogs: () => unknown;
    jumpToLatest: () => void;
    handleLogScroll: () => void;
    openLogFolder: () => unknown;
    downloadLogFile: () => unknown;
    copyCurrentLogs: () => unknown;
    toggleProcessSort: (key: 'name' | 'status' | 'cpu' | 'memory' | 'restarts' | 'uptime' | 'instances') => void;
  } = $props();
</script>

        {#if processes.length === 0}
          <div class="fleet-empty">
            <div class="fleet-empty-hero">
              <div class="fleet-empty-icon"><Layers size={34} /></div>
              <h2>No PM2 applications yet</h2>
              <p>
                Launch your first Node.js app, restore a saved process list, or start an ecosystem
                config. PM2 keeps it running and restarts it automatically if it crashes.
              </p>
              <div class="fleet-empty-actions">
                <Button variant="primary" onclick={() => showLaunchModal = true}>
                  <Plus size={15} /> Launch application
                </Button>
                {#if savedDumpApps.length > 0}
                  <Button variant="outline" onclick={promptResurrect}>
                    <RefreshCcw size={14} /> Restore saved dump ({savedDumpApps.length})
                  </Button>
                {/if}
                <Button variant="outline" onclick={() => activeTab = 'ecosystem'}>
                  <FileCode size={14} /> Browse ecosystem configs
                </Button>
              </div>
            </div>

            {#if savedDumpApps.length > 0}
              <div class="fleet-empty-saved">
                <div class="fleet-empty-saved-head">
                  <span><Database size={13} /> Saved processes ({savedDumpApps.length})</span>
                  <Button variant="ghost" size="xs" onclick={promptResurrect}>
                    <RefreshCcw size={12} /> Resurrect all
                  </Button>
                </div>
                {#each savedDumpApps as app (app.namespace + ':' + app.name)}
                  <div class="fleet-empty-saved-row">
                    <div class="fleet-empty-saved-info">
                      <strong>{app.name}</strong>
                      <span title={app.script_path}>{app.script_path.split('/').pop() || app.script_path}</span>
                    </div>
                    <Button variant="primary" size="xs" onclick={() => handleStartSavedApp(app)}>
                      <Play size={11} /> Run
                    </Button>
                  </div>
                {/each}
              </div>
            {/if}
          </div>
        {:else}
          <div class="fleet-workspace">
          <!-- ── PROCESSES PANE ─────────────────────────────────────────────── -->
          <div class="fleet-master-pane">
            <!-- Search & Filter Header -->
            <div class="master-header">
              <div class="master-search-row">
                <SearchBar
                  bind:value={searchQuery}
                  placeholder="Filter by name, PID, ID…"
                  style="margin: 0; flex: 1; min-width: 0;"
                />
                <div class="master-sort-wrap">
                  <Select
                    value={processSortKey}
                    size="sm"
                    ariaLabel="Sort processes by"
                    style="width: 100%;"
                    onchange={(event) => {
                      const key = event.target.value as typeof processSortKey;
                      processSortKey = key;
                      processSortAsc = key === 'name' || key === 'status';
                    }}
                  >
                    <option value="name">Name</option>
                    <option value="status">Status</option>
                    <option value="cpu">CPU</option>
                    <option value="memory">Memory</option>
                    <option value="restarts">Restarts</option>
                    <option value="uptime">Uptime</option>
                    <option value="instances">Instances</option>
                  </Select>
                </div>
                <button
                  type="button"
                  class="sort-dir-btn"
                  onclick={() => processSortAsc = !processSortAsc}
                  title={processSortAsc ? 'Sort ascending' : 'Sort descending'}
                  aria-label={processSortAsc ? 'Sort ascending' : 'Sort descending'}
                >
                  {processSortAsc ? '↑' : '↓'}
                </button>
              </div>
              <div class="master-toolbar-row">
                {#if namespaceOptions.length > 1}
                  <div class="master-ns-wrap">
                    <Select
                      bind:value={namespaceFilter}
                      size="sm"
                      ariaLabel="Filter by namespace"
                      style="width: 100%;"
                    >
                      <option value="all">All namespaces</option>
                      {#each namespaceOptions as namespace}
                        <option value={namespace}>{namespace}</option>
                      {/each}
                    </Select>
                  </div>
                {/if}

                <div class="view-toggle" role="group" aria-label="Fleet view">
                  <button
                    type="button"
                    class:active={fleetView === 'cards'}
                    aria-pressed={fleetView === 'cards'}
                    onclick={() => fleetView = 'cards'}
                    title="Card view"
                  >
                    <LayoutGrid size={13} />
                  </button>
                  <button
                    type="button"
                    class:active={fleetView === 'table'}
                    aria-pressed={fleetView === 'table'}
                    onclick={() => fleetView = 'table'}
                    title="Table view"
                  >
                    <Table2 size={13} />
                  </button>
                </div>

                <span class="master-count">{filteredProcesses.length} / {processes.length}</span>
              </div>
            </div>

            <!-- Scrollable Process Cards List -->
            <div class="master-cards-list" class:table-list={fleetView === 'table'}>
              {#if filteredProcesses.length === 0}
                <div class="empty-list-container">
                  <EmptyState
                    icon={Layers}
                    title="No apps match"
                    description="No processes match the current search or status filter."
                    actionLabel="Clear filters"
                    actionIcon={RefreshCcw}
                    onAction={() => { searchQuery = ''; statusFilter = 'all'; namespaceFilter = 'all'; }}
                  />
                </div>
              {:else if fleetView === 'table'}
                <Table class="fleet-table" style="border:none; border-radius:0; width:100%;">
                  <thead>
                    <tr>
                      <th class="sortable-th" onclick={() => toggleProcessSort('name')}>
                        <div class="th-content">App <span class="th-sort-icon">{processSortKey === 'name' ? (processSortAsc ? '↑' : '↓') : '↕'}</span></div>
                      </th>
                      <th class="sortable-th" onclick={() => toggleProcessSort('status')}>
                        <div class="th-content">Status <span class="th-sort-icon">{processSortKey === 'status' ? (processSortAsc ? '↑' : '↓') : '↕'}</span></div>
                      </th>
                      <th class="sortable-th" onclick={() => toggleProcessSort('cpu')}>
                        <div class="th-content">CPU <span class="th-sort-icon">{processSortKey === 'cpu' ? (processSortAsc ? '↑' : '↓') : '↕'}</span></div>
                      </th>
                      <th class="sortable-th" onclick={() => toggleProcessSort('memory')}>
                        <div class="th-content">RAM <span class="th-sort-icon">{processSortKey === 'memory' ? (processSortAsc ? '↑' : '↓') : '↕'}</span></div>
                      </th>
                      <th class="sortable-th" onclick={() => toggleProcessSort('restarts')}>
                        <div class="th-content">RST <span class="th-sort-icon">{processSortKey === 'restarts' ? (processSortAsc ? '↑' : '↓') : '↕'}</span></div>
                      </th>
                      <th class="sortable-th" onclick={() => toggleProcessSort('uptime')}>
                        <div class="th-content">Up <span class="th-sort-icon">{processSortKey === 'uptime' ? (processSortAsc ? '↑' : '↓') : '↕'}</span></div>
                      </th>
                      <th></th>
                    </tr>
                  </thead>
                  <tbody>
                    {#each filteredProcesses as p (p.pm_id)}
                      {@const memoryLimit = parseMemoryLimit(p.max_memory_restart)}
                      {@const memoryRatio = memoryLimit ? (p.memory || 0) / memoryLimit : 0}
                      <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
                      <tr
                        class:selected={selectedProcess?.pm_id === p.pm_id}
                        tabindex="0"
                        class="fleet-row"
                        onclick={() => handleSelectProcess(p.pm_id)}
                        oncontextmenu={(event) => openProcessContextMenu(event, p)}
                        onkeydown={(event) => {
                          if (event.key === 'Enter' || event.key === ' ') {
                            event.preventDefault();
                            handleSelectProcess(p.pm_id);
                          }
                        }}
                      >
                        <td>
                          <div class="fleet-app-cell">
                            <span class="status-dot {p.status}"></span>
                            <div class="fleet-app-info">
                              <span class="fleet-app-name" title={p.name}>{p.name}</span>
                              <span class="fleet-app-sub">
                                #{p.pm_id} · {p.exec_mode === 'cluster_mode' ? `cluster×${p.instances}` : 'fork'}
                                {#if p.namespace && p.namespace !== 'default'} · {p.namespace}{/if}
                                {#if p.is_module} · module{/if}
                              </span>
                            </div>
                          </div>
                        </td>
                        <td>
                          <span class="status-text {p.status}">{p.status}</span>
                        </td>
                        <td class="fleet-num">{p.cpu.toFixed(1)}%</td>
                        <td
                          class="fleet-num"
                          title={memoryLimit
                            ? `${formatBytes(p.memory)} of ${memoryLimitLabel(p.max_memory_restart)}`
                            : formatBytes(p.memory)}
                        >
                          {formatBytes(p.memory)}
                          {#if memoryLimit}
                            <span class="fleet-limit" class:warn={memoryRatio > 0.8}>
                              /{memoryLimitLabel(p.max_memory_restart)}
                            </span>
                          {/if}
                        </td>
                        <td class="fleet-num" class:text-rose={p.unstable_restarts > 0}>
                          {p.restarts}{#if p.unstable_restarts > 0} ⚠{/if}
                        </td>
                        <td class="fleet-num">{p.status === 'online' ? formatUptime(p.uptime) : '—'}</td>
                        <td
                          class="fleet-actions"
                          onclick={(event) => event.stopPropagation()}
                          onkeydown={(event) => event.stopPropagation()}
                        >
                          <KebabMenu align="right" title="Process actions">
                            <button class="menu-item" onclick={() => openLogsForProcess(p)}>
                              <Terminal size={14} class="text-accent" />
                              <span>View logs</span>
                            </button>
                            <button class="menu-item" onclick={() => handleSelectProcess(p.pm_id, true)}>
                              <Info size={14} class="text-accent" />
                              <span>Details &amp; environment</span>
                            </button>
                            <button class="menu-item" onclick={() => copyPm2Command(p)}>
                              <Copy size={14} class="text-accent" />
                              <span>Copy pm2 command</span>
                            </button>
                            {#if p.status === 'online'}
                              <button class="menu-item" onclick={() => handleProcessAction('reload', p.pm_id)}>
                                <Zap size={14} class="text-accent" />
                                <span>Reload (zero downtime)</span>
                              </button>
                              <button class="menu-item" onclick={() => handleProcessAction('restart', p.pm_id)}>
                                <RotateCw size={14} />
                                <span>Restart</span>
                              </button>
                              <button class="menu-item" onclick={() => handleProcessAction('stop', p.pm_id)}>
                                <Square size={14} class="text-amber" />
                                <span>Stop</span>
                              </button>
                            {:else}
                              <button class="menu-item" onclick={() => handleProcessAction('start', p.pm_id)}>
                                <Play size={14} class="text-emerald" />
                                <span>Start</span>
                              </button>
                            {/if}
                            {#if p.exec_mode === 'cluster_mode'}
                              <button class="menu-item" onclick={() => openScaleModal(p)}>
                                <Layers size={14} class="text-accent" />
                                <span>Scale instances…</span>
                              </button>
                            {/if}
                            <button class="menu-item" onclick={() => handleProcessAction('reset', p.pm_id)}>
                              <RefreshCcw size={14} class="text-accent" />
                              <span>Reset restart counters</span>
                            </button>
                            <button class="menu-item" onclick={() => promptFlushLogs(p)}>
                              <Trash2 size={14} class="text-amber" />
                              <span>Flush logs</span>
                            </button>
                            <div style="height: 1px; background: var(--color-border-subtle); margin: 4px 0;"></div>
                            <button class="menu-item text-danger" onclick={() => promptDeleteProcess(p)}>
                              <Trash2 size={14} class="text-error" />
                              <span>Delete process</span>
                            </button>
                          </KebabMenu>
                        </td>
                      </tr>
                    {/each}
                  </tbody>
                </Table>
              {:else}
                {#each filteredProcesses as p (p.pm_id)}
                  {@const isSelected = selectedProcess?.pm_id === p.pm_id}
                  {@const isOnline = p.status === 'online'}
                  {@const isErrored = p.status === 'errored'}
                  {@const memoryLimit = parseMemoryLimit(p.max_memory_restart)}
                  {@const memoryRatio = memoryLimit ? (p.memory || 0) / memoryLimit : 0}
                  {@const history = processHistory[p.pm_id]}

                  <div 
                    class="proc-card"
                    class:selected={isSelected}
                    class:errored={isErrored}
                    role="button"
                    tabindex="0"
                    onclick={() => handleSelectProcess(p.pm_id)}
                    oncontextmenu={(event) => openProcessContextMenu(event, p)}
                    onkeydown={(e) => { if (e.key === 'Enter' || e.key === ' ') handleSelectProcess(p.pm_id); }}
                  >
                    <!-- Card Top Line: Status Dot, Name, ID, Mode -->
                    <div class="proc-card-top">
                      <div class="proc-identity">
                        <span class="status-dot {p.status}">
                          {#if isOnline}<span class="dot-pulse"></span>{/if}
                        </span>
                        <span class="proc-name" title={p.name}>{p.name}</span>
                        <span class="proc-id-tag font-mono">#{p.pm_id}</span>
                        {#if p.version}
                          <span class="proc-version-tag">v{p.version}</span>
                        {/if}
                        {#if p.is_module}
                          <span class="proc-version-tag">module</span>
                        {/if}
                      </div>

                      <div class="proc-card-badges">
                        <Badge variant={p.status === 'online' ? 'success' : isErrored ? 'error' : 'muted'}>
                          {p.status.toUpperCase()}
                        </Badge>
                        <span class="mode-tag {p.exec_mode === 'cluster_mode' ? 'cluster' : 'fork'}">
                          {p.exec_mode === 'cluster_mode' ? `cluster (${p.instances})` : 'fork'}
                        </span>
                      </div>
                    </div>

                    <!-- Path Subtext -->
                    <div class="proc-path-line" title={p.script_path}>
                      {p.script_path}
                    </div>

                    <!-- Telemetry Meters Bar -->
                    <div class="proc-meters-grid">
                      <div class="meter-col">
                        <div class="meter-label-row">
                          <span class="m-label">CPU</span>
                          <span class="m-val font-mono">{p.cpu.toFixed(1)}%</span>
                        </div>
                        <div class="mini-track">
                          <div 
                            class="mini-bar cpu-bar" 
                            style="width: {Math.min(100, p.cpu)}%; background: {p.cpu > 80 ? 'var(--color-error)' : p.cpu > 40 ? 'var(--color-warning)' : 'var(--color-accent)'};"
                          ></div>
                        </div>
                        <svg class="meter-spark cpu-spark" viewBox="0 0 100 16" preserveAspectRatio="none">
                          <polyline points={sparklinePoints(history?.cpu || [], 100, 16, 100)} />
                        </svg>
                      </div>

                      <div class="meter-col">
                        <div class="meter-label-row">
                          <span class="m-label">RAM</span>
                          <span class="m-val font-mono">
                            {formatBytes(p.memory)}
                            {#if memoryLimit}<span class="limit-hint"> / {memoryLimitLabel(p.max_memory_restart)}</span>{/if}
                          </span>
                        </div>
                        <div class="mini-track">
                          <div
                            class="mini-bar mem-bar"
                            style="width: {memoryLimit
                              ? Math.min(100, memoryRatio * 100)
                              : Math.min(100, (p.memory / (1024 * 1024 * 1024)) * 100)}%; background: {memoryRatio > 0.9
                              ? 'var(--color-error)'
                              : memoryRatio > 0.8
                                ? 'var(--color-warning)'
                                : '#a855f7'};"
                          ></div>
                        </div>
                        <svg class="meter-spark mem-spark" viewBox="0 0 100 16" preserveAspectRatio="none">
                          <polyline
                            points={sparklinePoints(history?.mem || [], 100, 16, memoryLimit || undefined)}
                          />
                        </svg>
                      </div>
                    </div>

                    <!-- Card Footer: Uptime, Restarts, Quick Actions -->
                    <div class="proc-card-footer">
                      <div class="proc-meta-tags">
                        <span class="meta-item font-mono" title="Uptime">
                          <Clock size={11} /> {isOnline ? formatUptime(p.uptime) : 'stopped'}
                        </span>
                        {#if p.pid}
                          <span class="meta-item font-mono" title="System PID">
                            PID: {p.pid}
                          </span>
                        {/if}
                        <span class="meta-item font-mono {p.unstable_restarts > 0 ? 'text-rose' : ''}" title="{p.restarts} restarts">
                          {p.restarts} rst{#if p.unstable_restarts > 0} ⚠️{/if}
                        </span>
                      </div>

                      <div class="proc-hover-actions" onclick={(e) => e.stopPropagation()} role="presentation">
                        <button
                          class="card-action-btn"
                          onclick={() => handleSelectProcess(p.pm_id, true)}
                          title="Inspect application details"
                        >
                          <Info size={12} />
                        </button>
                        {#if isOnline}
                          <button
                            class="card-action-btn action-restart"
                            onclick={() => handleProcessAction('restart', p.pm_id)}
                            title="Restart process"
                          >
                            <RotateCw size={12} />
                          </button>
                          <button
                            class="card-action-btn action-reload"
                            onclick={() => handleProcessAction('reload', p.pm_id)}
                            title="0-downtime reload"
                          >
                            <Zap size={12} />
                          </button>
                          <button
                            class="card-action-btn action-stop"
                            onclick={() => handleProcessAction('stop', p.pm_id)}
                            title="Stop process"
                          >
                            <Square size={12} />
                          </button>
                        {:else}
                          <button
                            class="card-action-btn action-start"
                            onclick={() => handleProcessAction('start', p.pm_id)}
                            title="Start process"
                          >
                            <Play size={12} />
                          </button>
                        {/if}
                        <KebabMenu align="right" title="More actions">
                          <button class="menu-item" onclick={() => openLogsForProcess(p)}>
                            <Terminal size={14} class="text-accent" />
                            <span>View logs</span>
                          </button>
                          <button class="menu-item" onclick={() => handleSelectProcess(p.pm_id, true)}>
                            <Info size={14} class="text-accent" />
                            <span>Details &amp; environment</span>
                          </button>
                          <button class="menu-item" onclick={() => copyPm2Command(p)}>
                            <Copy size={14} class="text-accent" />
                            <span>Copy pm2 command</span>
                          </button>
                          {#if p.exec_mode === 'cluster_mode'}
                            <button class="menu-item" onclick={() => openScaleModal(p)}>
                              <Layers size={14} class="text-accent" />
                              <span>Scale instances…</span>
                            </button>
                          {/if}
                          <button class="menu-item" onclick={() => handleProcessAction('reset', p.pm_id)}>
                            <RefreshCcw size={14} class="text-accent" />
                            <span>Reset restart counters</span>
                          </button>
                          <button class="menu-item" onclick={() => promptFlushLogs(p)}>
                            <Trash2 size={14} class="text-amber" />
                            <span>Flush logs</span>
                          </button>
                          <div style="height: 1px; background: var(--color-border-subtle); margin: 4px 0;"></div>
                          <button class="menu-item text-danger" onclick={() => promptDeleteProcess(p)}>
                            <Trash2 size={14} class="text-error" />
                            <span>Delete process</span>
                          </button>
                        </KebabMenu>
                      </div>
                    </div>
                  </div>
                {/each}
              {/if}
            </div>
          </div>

          <aside class="fleet-saved-pane">
            <div class="saved-pane-head">
              <div class="saved-pane-title">
                <Database size={15} />
                <span>Saved processes</span>
              </div>
              <Button variant="ghost" size="xs" onclick={() => activeTab = 'daemon'} title="Open the saved apps manager">
                Manage
              </Button>
            </div>
            <div class="saved-pane-meta">
              {#if dumpInfo?.exists}
                <span>{savedDumpApps.length} app{savedDumpApps.length === 1 ? '' : 's'} · saved {formatRelativeTime(dumpInfo.modified)}</span>
              {:else}
                <span>No dump file yet</span>
              {/if}
              {#if dumpDrift.hasDrift}
                <span class="saved-pane-warn">
                  {#if dumpDrift.notRunning.length > 0}{dumpDrift.notRunning.length} not running{/if}
                  {#if dumpDrift.notRunning.length > 0 && dumpDrift.notSaved.length > 0} · {/if}
                  {#if dumpDrift.notSaved.length > 0}{dumpDrift.notSaved.length} not saved{/if}
                </span>
              {/if}
            </div>
            <div class="saved-pane-actions">
              <Button variant="outline" size="xs" onclick={handleSaveDump}>
                <Save size={12} /> Save
              </Button>
              <Button
                variant="outline"
                size="xs"
                onclick={promptResurrect}
                disabled={savedDumpApps.length === 0}
              >
                <RefreshCcw size={12} /> Resurrect
              </Button>
            </div>

            {#if savedDumpApps.length === 0}
              <p class="saved-pane-empty">No saved apps yet. Save the current fleet to persist it across reboots.</p>
            {:else}
              <div class="saved-pane-list">
                {#each savedDumpApps as app (app.namespace + ':' + app.name)}
                  <div class="saved-pane-row">
                    <span class="status-dot {app.is_currently_running ? 'online' : 'stopped'}"></span>
                    <div class="saved-pane-info">
                      <strong title={app.name}>{app.name}</strong>
                      <span title={app.script_path}>{app.script_path.split('/').pop() || app.script_path}</span>
                    </div>
                    {#if app.is_currently_running && app.current_pm_id != null}
                      <Button
                        variant="ghost"
                        size="xs"
                        onclick={() => {
                          const proc = processes.find((item) => item.pm_id === app.current_pm_id);
                          if (proc) openLogsForProcess(proc);
                        }}
                        title="Open this app's logs"
                      >
                        Logs
                      </Button>
                    {:else}
                      <Button
                        variant="primary"
                        size="xs"
                        onclick={() => handleStartSavedApp(app)}
                        title="Start this saved app"
                      >
                        <Play size={11} /> Run
                      </Button>
                    {/if}
                  </div>
                {/each}
              </div>
            {/if}
          </aside>
          </div>

          <SideDrawer
            bind:isOpen={showLogsDrawer}
            title={`Logs — ${selectedProcess?.name ?? 'PM2'}`}
            width="900px"
          >
            <div class="logs-drawer">
            {#if selectedProcess}
              {@const detailMemoryLimit = parseMemoryLimit(selectedProcess.max_memory_restart)}
              <div class="detail-app-head">
                <div class="detail-app-identity">
                  <span class="status-dot {selectedProcess.status}"></span>
                  <strong class="detail-app-name" title={selectedProcess.name}>{selectedProcess.name}</strong>
                  <span class="proc-id-tag">#{selectedProcess.pm_id}</span>
                  <span class="mode-tag {selectedProcess.exec_mode === 'cluster_mode' ? 'cluster' : 'fork'}">
                    {selectedProcess.exec_mode === 'cluster_mode' ? `cluster (${selectedProcess.instances})` : 'fork'}
                  </span>
                </div>
                <div class="detail-app-meta">
                  <span>CPU <strong>{selectedProcess.cpu.toFixed(1)}%</strong></span>
                  <span>
                    RAM <strong>{formatBytes(selectedProcess.memory)}</strong>
                    {#if detailMemoryLimit}<span class="limit-hint"> / {memoryLimitLabel(selectedProcess.max_memory_restart)}</span>{/if}
                  </span>
                  <span>{selectedProcess.status === 'online' ? formatUptime(selectedProcess.uptime) : 'stopped'}</span>
                  {#if selectedProcess.node_version}
                    <span title="Node.js version">node {selectedProcess.node_version}</span>
                  {/if}
                  {#if selectedProcess.interpreter && selectedProcess.interpreter !== 'node'}
                    <span title="Interpreter">{selectedProcess.interpreter}</span>
                  {/if}
                  {#if selectedProcess.namespace && selectedProcess.namespace !== 'default'}
                    <span title="PM2 namespace">{selectedProcess.namespace}</span>
                  {/if}
                </div>
                <div class="detail-app-actions">
                  {#if selectedProcess.status === 'online'}
                    <button
                      class="card-action-btn action-reload"
                      onclick={() => handleProcessAction('reload', selectedProcess!.pm_id)}
                      title="Reload (zero downtime)"
                    >
                      <Zap size={13} />
                    </button>
                    <button
                      class="card-action-btn action-restart"
                      onclick={() => handleProcessAction('restart', selectedProcess!.pm_id)}
                      title="Restart"
                    >
                      <RotateCw size={13} />
                    </button>
                    <button
                      class="card-action-btn action-stop"
                      onclick={() => handleProcessAction('stop', selectedProcess!.pm_id)}
                      title="Stop"
                    >
                      <Square size={13} />
                    </button>
                  {:else}
                    <button
                      class="card-action-btn action-start"
                      onclick={() => handleProcessAction('start', selectedProcess!.pm_id)}
                      title="Start"
                    >
                      <Play size={13} />
                    </button>
                  {/if}
                  <button
                    class="card-action-btn"
                    onclick={() => showProcessDrawer = true}
                    title="Inspect details and environment"
                  >
                    <Info size={13} />
                  </button>
                  <KebabMenu align="right" title="Application options">
                    <button class="menu-item" onclick={() => showProcessDrawer = true}>
                      <Info size={14} class="text-accent" />
                      <span>Details &amp; environment</span>
                    </button>
                    <button class="menu-item" onclick={() => copyPm2Command(selectedProcess!)}>
                      <Copy size={14} class="text-accent" />
                      <span>Copy pm2 command</span>
                    </button>
                    {#if selectedProcess.exec_mode === 'cluster_mode'}
                      <button class="menu-item" onclick={() => openScaleModal(selectedProcess!)}>
                        <Layers size={14} class="text-accent" />
                        <span>Scale instances…</span>
                      </button>
                    {/if}
                    <button class="menu-item" onclick={() => handleProcessAction('reset', selectedProcess!.pm_id)}>
                      <RefreshCcw size={14} class="text-accent" />
                      <span>Reset restart counters</span>
                    </button>
                    <button class="menu-item" onclick={() => promptFlushLogs(selectedProcess)}>
                      <Trash2 size={14} class="text-error" />
                      <span>Flush logs</span>
                    </button>
                    <button class="menu-item text-danger" onclick={() => promptDeleteProcess(selectedProcess!)}>
                      <Trash2 size={14} class="text-error" />
                      <span>Delete process</span>
                    </button>
                  </KebabMenu>
                </div>
              </div>
              <div class="logs-deck-wrap">
                <!-- Logs Top Controls Ribbon -->
                <div class="logs-deck-controls">
                  <div class="logs-controls-left">
                    <!-- Stdout / Stderr Segment -->
                    <div class="segmented-control">
                      <button
                        class="seg-btn"
                        class:active={selectedLogType === 'combined'}
                        onclick={() => { selectedLogType = 'combined'; loadLogs(); }}
                      >
                        Stdout
                      </button>
                      <button
                        class="seg-btn"
                        class:active={selectedLogType === 'err'}
                        onclick={() => { selectedLogType = 'err'; loadLogs(); }}
                      >
                        Stderr
                      </button>
                    </div>

                    <!-- Tail lines count -->
                    <div class="select-field">
                      <span class="field-label">Lines:</span>
                      <Select
                        bind:value={logTailLines}
                        onchange={() => loadLogs()}
                        size="sm"
                        style="width: 95px;"
                      >
                        <option value="100">100</option>
                        <option value="200">200</option>
                        <option value="500">500</option>
                        <option value="1000">1000</option>
                      </Select>
                    </div>
                  </div>

                  <div class="logs-controls-right">
                    <SearchBar
                      bind:value={logSearchQuery}
                      placeholder="Filter logs..."
                      style="margin: 0; width: 160px;"
                    />

                    <Button
                      variant={logErrorsOnly ? 'primary' : 'outline'}
                      size="sm"
                      onclick={() => logErrorsOnly = !logErrorsOnly}
                      title="Show only ERROR lines"
                    >
                      <AlertTriangle size={12} />
                      <span>Errors</span>
                    </Button>

                    <Button
                      variant={logAutoRefresh ? 'ghost' : 'primary'}
                      size="sm"
                      onclick={() => logAutoRefresh = !logAutoRefresh}
                      title={logAutoRefresh ? `Pause log auto-refresh (re-reads the file every ${logRefreshInterval}s)` : 'Resume log auto-refresh'}
                    >
                      {#if logAutoRefresh}<Pause size={12} /> Pause{:else}<Play size={12} /> Resume{/if}
                    </Button>

                    <Button
                      variant={logFollow ? 'outline' : 'ghost'}
                      size="sm"
                      onclick={() => {
                        if (logFollow) {
                          logFollow = false;
                        } else {
                          jumpToLatest();
                        }
                      }}
                      title="Auto-scroll to the newest log line"
                    >
                      <ArrowDown size={12} />
                      <span>{logFollow ? 'Following' : 'Follow'}</span>
                    </Button>

                    <KebabMenu align="right" title="Application & Log Options">
                      <button class="menu-item" onclick={() => showProcessDrawer = true}>
                        <Info size={14} class="text-accent" />
                        <span>App Details & Telemetry</span>
                      </button>

                      <button class="menu-item" onclick={openLogFolder}>
                        <Folder size={14} class="text-accent" />
                        <span>Open log folder</span>
                      </button>

                      <button class="menu-item" onclick={downloadLogFile} disabled={exportingLog}>
                        <Download size={14} class="text-accent" />
                        <span>{exportingLog ? 'Saving log…' : 'Download log'}</span>
                      </button>

                      <button class="menu-item" onclick={copyCurrentLogs}>
                        {#if copiedLogs}
                          <Check size={14} class="text-emerald" />
                          <span class="text-emerald">Copied to Clipboard!</span>
                        {:else}
                          <Copy size={14} />
                          <span>Copy Log Stream</span>
                        {/if}
                      </button>

                      <div style="height: 1px; background: var(--color-border-subtle); margin: 4px 0;"></div>

                      <button class="menu-item text-danger" onclick={() => promptFlushLogs(selectedProcess)}>
                        <Trash2 size={14} class="text-error" />
                        <span>Flush Logs</span>
                      </button>
                      <button class="menu-item text-danger" onclick={() => promptFlushLogs(null)}>
                        <Trash2 size={14} class="text-error" />
                        <span>Flush all logs</span>
                      </button>
                    </KebabMenu>
                  </div>
                </div>

                <!-- Terminal Card -->
                <div class="log-stream-card">
                  <div class="log-stream-header">
                    <div class="log-source-info">
                      <FileText size={13} class="text-accent" />
                      <span class="log-source-path font-mono" title={selectedLogType === 'err' ? selectedProcess.err_log_path : selectedProcess.out_log_path}>
                        {selectedLogType === 'err' ? selectedProcess.err_log_path : selectedProcess.out_log_path}
                      </span>
                      {#if currentLogFile}
                        <span
                          class="log-source-meta font-mono"
                          title={currentLogFile.modified ? `Last written ${new Date(currentLogFile.modified * 1000).toLocaleString()}` : 'Last write time is not available'}
                        >
                          {formatBytes(currentLogFile.size)}{#if currentLogFile.modified} · written {formatRelativeTime(currentLogFile.modified)}{/if}
                        </span>
                      {/if}
                    </div>
                    <div class="log-header-actions">
                      <button
                        type="button"
                        class="log-header-btn"
                        onclick={openLogFolder}
                        title="Open log folder"
                      >
                        <Folder size={12} />
                      </button>
                      <button
                        type="button"
                        class="log-header-btn"
                        onclick={downloadLogFile}
                        disabled={exportingLog}
                        title="Download the full log file"
                      >
                        <Download size={12} />
                      </button>
                      <span class="log-count-tag font-mono">
                        {parsedLogs.length} lines
                      </span>
                    </div>
                  </div>

                  <div class="log-lines-container" bind:this={logContainerRef} onscroll={handleLogScroll}>
                    {#if logLoading && parsedLogs.length === 0}
                      <div class="log-state-msg">
                        <RotateCw size={22} class="spin text-accent" />
                        <span>Reading PM2 log file… auto-refresh every {logRefreshInterval}s</span>
                      </div>
                    {:else if parsedLogs.length === 0}
                      <div class="log-state-msg">
                        <Terminal size={28} class="text-muted" />
                        <p>
                          {logSearchQuery.trim() || logErrorsOnly
                            ? 'No log lines match the current filters.'
                            : 'No log output recorded in this file yet.'}
                        </p>
                      </div>
                    {:else}
                      <div class="log-table">
                        <div class="log-table-head">
                          <span>#</span>
                          <span>Time</span>
                          <span>Level</span>
                          <span>Context</span>
                          <span>Message</span>
                        </div>
                        {#each parsedLogs as entry}
                          <div class="log-row {entry.level === 'error' ? 'row-error' : entry.level === 'warn' ? 'row-warn' : ''}">
                            <span class="log-line-no font-mono">{entry.lineNumber}</span>
                            <span class="log-ts font-mono">{entry.timestamp || '—'}</span>
                            <span class="log-level-badge {entry.level === 'error' ? 'level-err' : entry.level === 'warn' ? 'level-warn' : 'level-info'}">
                              {entry.level === 'error' ? 'ERROR' : entry.level === 'warn' ? 'WARN' : 'INFO'}
                            </span>
                            <span class="log-context font-mono" title={entry.context || ''}>{entry.context || '—'}</span>
                            <span class="log-msg font-mono">{entry.message}</span>
                          </div>
                        {/each}
                      </div>
                    {/if}
                  </div>
                  {#if !logAtBottom}
                    <button
                      type="button"
                      class="jump-latest-btn"
                      onclick={jumpToLatest}
                      title="Jump to the newest log line"
                    >
                      <ArrowDown size={14} />
                      <span>Jump to latest</span>
                    </button>
                  {/if}
                </div>
              </div>
            {:else}
              <div class="no-selection-wrap">
                <Layers size={40} class="text-muted" />
                <h3>No application matches</h3>
                <p>Clear the search or status filter to bring your applications back.</p>
                <Button variant="outline" onclick={() => { searchQuery = ''; statusFilter = 'all'; namespaceFilter = 'all'; }}>
                  <RefreshCcw size={14} /> Clear filters
                </Button>
              </div>
            {/if}
            </div>
          </SideDrawer>
        {/if}

<style>
  .cpu-bar { background: var(--color-accent); }
/* ═════════════════════════════════════════════════════════════════════════ */ /* FLEET WORKSPACE: PROCESSES + SAVED DUMP */ /* ═════════════════════════════════════════════════════════════════════════ */ .fleet-workspace {
    display: flex;
    gap: 14px;
    flex: 1;
    min-height: 0;
    overflow: hidden;
  }/* ── PROCESSES PANE ── */ .fleet-master-pane {
    flex: 1;
    min-width: 0;
    background: var(--color-bg-card);
    border: 1px solid var(--color-border);
    border-radius: 12px;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    box-shadow: 0 1px 3px rgba(0, 0, 0, 0.03);
  }.master-header {
    padding: 8px 10px;
    display: flex;
    flex-direction: column;
    gap: 6px;
    border-bottom: 1px solid var(--color-border-subtle);
    background: var(--color-bg-surface);
  }.master-search-row {
    display: flex;
    align-items: center;
    gap: 6px;
  }.master-sort-wrap {
    width: 112px;
    flex-shrink: 0;
  }.master-ns-wrap {
    width: 132px;
    flex-shrink: 0;
  }.master-toolbar-row {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
  }.master-count {
    margin-left: auto;
    flex-shrink: 0;
    font-family: var(--font-mono);
    font-size: 10.5px;
    color: var(--color-text-muted);
  }.sort-dir-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 26px;
    height: 26px;
    padding: 0;
    border: 1px solid var(--color-border);
    border-radius: 6px;
    background: var(--color-bg-surface);
    color: var(--color-text-secondary);
    font-size: 12px;
    cursor: pointer;
  }.sort-dir-btn:hover {
    border-color: var(--color-accent);
    color: var(--color-accent);
  }.view-toggle {
    display: inline-flex;
    gap: 2px;
    padding: 2px;
    border: 1px solid var(--color-border);
    border-radius: 6px;
    background: var(--color-bg-surface);
  }.view-toggle button {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 24px;
    height: 22px;
    padding: 0;
    border: none;
    border-radius: 4px;
    background: transparent;
    color: var(--color-text-muted);
    cursor: pointer;
  }.view-toggle button.active {
    background: var(--color-bg-hover);
    color: var(--color-accent);
  }.empty-list-container {
    grid-column: 1 / -1;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 12px;
  }/* Process Cards List */ .master-cards-list {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 8px;
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    align-content: start;
    gap: 8px;
  }.master-cards-list.table-list {
    display: flex;
    flex-direction: column;
    padding: 0;
    gap: 0;
  }@media (max-width: 760px) {
    .master-cards-list:not(.table-list) {
      grid-template-columns: 1fr;
    }
  }/* Dense fleet table */.fleet-table :global(table) {
    width: 100%;
    border-collapse: separate;
    border-spacing: 0;
  }.fleet-table :global(thead th) {
    padding: 5px 6px;
    font-size: 9.5px;
    white-space: nowrap;
  }.fleet-table :global(tbody td) {
    padding: 5px 6px;
    font-size: 10.5px;
  }.fleet-table :global(thead th.sortable-th) {
    cursor: pointer;
  }.fleet-table :global(.th-content) {
    display: flex;
    align-items: center;
    justify-content: flex-start;
    gap: 3px;
  }.fleet-table :global(.th-sort-icon) {
    font-size: 9px;
    color: var(--color-accent);
    opacity: 0.7;
  }.fleet-row {
    cursor: pointer;
  }.fleet-row.selected {
    background: var(--color-bg-hover);
    box-shadow: inset 2px 0 0 var(--color-accent);
  }.fleet-row:hover {
    background: var(--color-bg-hover);
  }.fleet-app-cell {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }.fleet-app-info {
    display: flex;
    flex-direction: column;
    min-width: 0;
    gap: 0;
  }.fleet-app-name {
    font-size: 11.5px;
    font-weight: 600;
    color: var(--color-text-primary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }.fleet-app-sub {
    font-family: var(--font-mono);
    font-size: 9px;
    color: var(--color-text-muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }.fleet-num {
    font-family: var(--font-mono);
    font-size: 10px;
    text-align: left;
    white-space: nowrap;
  }.fleet-limit {
    font-size: 9px;
    color: var(--color-text-muted);
  }.fleet-limit.warn {
    color: var(--color-warning);
  }.status-text {
    font-size: 9px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.03em;
  }.status-text.online {
    color: var(--color-success);
  }.status-text.stopped {
    color: var(--color-text-muted);
  }.status-text.errored {
    color: var(--color-error);
  }.fleet-actions {
    text-align: right;
    white-space: nowrap;
  }.fleet-table :global(th:last-child),
  .fleet-table :global(td:last-child) {
    width: 76px;
  }/* Single Process Card */ .proc-card {
    background: var(--color-bg-raised);
    border: 1px solid var(--color-border-subtle);
    border-radius: 8px;
    padding: 9px 10px;
    display: flex;
    flex-direction: column;
    gap: 5px;
    cursor: pointer;
    transition: background 0.15s ease, border-color 0.15s ease;
    text-align: left;
    position: relative;
  }.proc-card:hover {
    background: var(--color-bg-hover);
    border-color: var(--color-border);
  }.proc-card.selected {
    background: var(--color-bg-hover);
    border-color: var(--color-accent);
    box-shadow: 0 0 0 1px var(--color-accent), 0 4px 12px rgba(0, 218, 243, 0.08);
  }.proc-card.errored {
    border-color: rgba(244, 63, 94, 0.4);
  }.proc-card.errored.selected {
    border-color: var(--color-error);
    box-shadow: 0 0 0 1px var(--color-error), 0 4px 12px rgba(244, 63, 94, 0.1);
  }.proc-card-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }.proc-card-badges {
    display: flex;
    align-items: center;
    gap: 5px;
    flex-shrink: 0;
  }.proc-identity {
    display: flex;
    align-items: center;
    gap: 6px;
    overflow: hidden;
  }.proc-name {
    font-size: 13px;
    font-weight: 600;
    color: var(--color-text-primary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }.proc-id-tag {
    font-size: 11px;
    color: var(--color-text-muted);
    background: var(--color-bg-surface);
    padding: 1px 5px;
    border-radius: 4px;
    border: 1px solid var(--color-border-subtle);
  }.proc-version-tag {
    font-size: 10px;
    color: var(--color-text-secondary);
    background: var(--color-bg-surface);
    padding: 1px 4px;
    border-radius: 4px;
  }.mode-tag {
    font-size: 10px;
    font-weight: 600;
    padding: 2px 6px;
    border-radius: 4px;
    text-transform: uppercase;
    letter-spacing: 0.3px;
    flex-shrink: 0;
  }.mode-tag.cluster {
    background: rgba(168, 85, 247, 0.12);
    color: #c084fc;
    border: 1px solid rgba(168, 85, 247, 0.25);
  }.mode-tag.fork {
    background: var(--color-bg-surface);
    color: var(--color-text-secondary);
    border: 1px solid var(--color-border-subtle);
  }.proc-path-line {
    font-size: 10px;
    color: var(--color-text-muted);
    font-family: var(--font-mono, monospace);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }/* Mini Meters */ .proc-meters-grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 6px;
    background: var(--color-bg-surface);
    padding: 4px 6px;
    border-radius: 6px;
    border: 1px solid var(--color-border-subtle);
  }.meter-col {
    display: flex;
    flex-direction: column;
    gap: 3px;
  }.meter-label-row {
    display: flex;
    justify-content: space-between;
    font-size: 10px;
  }.m-label {
    color: var(--color-text-muted);
    font-weight: 500;
  }.m-val {
    color: var(--color-text-secondary);
    font-weight: 600;
  }.mini-track {
    height: 4px;
    background: var(--color-bg-raised);
    border-radius: 2px;
    overflow: hidden;
  }.mini-bar {
    height: 100%;
    border-radius: 2px;
    transition: width 0.3s ease;
  }.mem-bar {
    background: #a855f7;
  }/* Card Footer */ .proc-card-footer {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 6px;
    padding-top: 3px;
    border-top: 1px solid var(--color-border-subtle);
  }.proc-meta-tags {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px;
    font-size: 11px;
    color: var(--color-text-muted);
  }.meta-item {
    display: flex;
    align-items: center;
    gap: 4px;
  }.proc-hover-actions {
    display: flex;
    align-items: center;
    gap: 4px;
    opacity: 0.85;
  }.proc-card:hover .proc-hover-actions {
    opacity: 1;
  }.card-action-btn {
    background: transparent;
    border: 1px solid transparent;
    border-radius: 6px;
    padding: 4px;
    color: var(--color-text-muted);
    cursor: pointer;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    transition: all 0.15s cubic-bezier(0.4, 0, 0.2, 1);
  }.card-action-btn:hover {
    transform: scale(1.12);
  }/* Specific Action Colors & Glow on Hover */ .card-action-btn.action-restart:hover {
    color: #38bdf8;
    background: rgba(56, 189, 248, 0.14);
    border-color: rgba(56, 189, 248, 0.35);
    box-shadow: 0 0 8px rgba(56, 189, 248, 0.2);
  }.card-action-btn.action-reload:hover {
    color: var(--color-accent, #00daf3);
    background: rgba(0, 218, 243, 0.14);
    border-color: rgba(0, 218, 243, 0.35);
    box-shadow: 0 0 8px rgba(0, 218, 243, 0.2);
  }.card-action-btn.action-stop:hover {
    color: #f59e0b;
    background: rgba(245, 158, 11, 0.14);
    border-color: rgba(245, 158, 11, 0.35);
    box-shadow: 0 0 8px rgba(245, 158, 11, 0.2);
  }.card-action-btn.action-start:hover {
    color: #10b981;
    background: rgba(16, 185, 129, 0.14);
    border-color: rgba(16, 185, 129, 0.35);
    box-shadow: 0 0 8px rgba(16, 185, 129, 0.2);
  }.card-action-btn.action-delete:hover {
    color: #f43f5e;
    background: rgba(244, 63, 94, 0.14);
    border-color: rgba(244, 63, 94, 0.35);
    box-shadow: 0 0 8px rgba(244, 63, 94, 0.2);
  }/* Status Dot */ .status-dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    flex-shrink: 0;
    position: relative;
  }.status-dot.online {
    background: var(--color-success, #10b981);
  }.status-dot.stopped {
    background: var(--color-text-muted, #71717a);
  }.status-dot.errored {
    background: var(--color-error, #f43f5e);
  }.dot-pulse {
    position: absolute;
    inset: -3px;
    border-radius: 50%;
    border: 1px solid var(--color-success, #10b981);
    animation: ping 2s cubic-bezier(0, 0, 0.2, 1) infinite;
  }
@keyframes ping {75%, 100% {
      transform: scale(2);
      opacity: 0;
    }
}@media (max-width: 980px) {
  .fleet-workspace {
    flex-direction: column;
  }
  .fleet-master-pane {
    width: 100%;
    min-height: 0;
  }
  .fleet-saved-pane {
    width: 100%;
    max-height: 38%;
    flex-shrink: 0;
  }
}
.detail-app-head {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
    padding: 8px 10px;
    margin-bottom: 8px;
    background: var(--color-bg-surface);
    border: 1px solid var(--color-border-subtle);
    border-radius: 8px;
    flex-shrink: 0;
  }.detail-app-identity {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }.detail-app-name {
    font-size: 13px;
    font-weight: 700;
    color: var(--color-text-primary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 220px;
  }.detail-app-meta {
    display: flex;
    align-items: center;
    gap: 10px;
    font-size: 10.5px;
    color: var(--color-text-muted);
    font-family: var(--font-mono);
    flex-wrap: wrap;
  }.detail-app-meta strong {
    color: var(--color-text-secondary);
    font-weight: 600;
  }.detail-app-actions {
    display: flex;
    align-items: center;
    gap: 2px;
    margin-left: auto;
  }/* Full-width empty fleet onboarding */ .fleet-empty {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 20px;
    padding: 24px;
    background: var(--color-bg-card);
    border: 1px solid var(--color-border);
    border-radius: 12px;
  }.fleet-empty-hero {
    display: flex;
    flex-direction: column;
    align-items: center;
    text-align: center;
    gap: 10px;
    max-width: 560px;
  }.fleet-empty-icon {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 68px;
    height: 68px;
    border-radius: 18px;
    background: var(--color-bg-surface);
    border: 1px solid var(--color-border);
    color: var(--color-accent);
    margin-bottom: 2px;
  }.fleet-empty-hero h2 {
    margin: 0;
    font-size: 20px;
    font-weight: 700;
    color: var(--color-text-primary);
  }.fleet-empty-hero p {
    margin: 0;
    font-size: 12.5px;
    line-height: 1.55;
    color: var(--color-text-muted);
  }.fleet-empty-actions {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    flex-wrap: wrap;
    margin-top: 4px;
  }.fleet-empty-saved {
    width: min(560px, 100%);
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 10px 12px;
    background: var(--color-bg-surface);
    border: 1px solid var(--color-border-subtle);
    border-radius: 10px;
  }.fleet-empty-saved-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    font-size: 11px;
    font-weight: 600;
    color: var(--color-text-secondary);
    margin-bottom: 2px;
  }.fleet-empty-saved-head span {
    display: inline-flex;
    align-items: center;
    gap: 5px;
  }.fleet-empty-saved-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: 6px 2px;
    border-bottom: 1px solid var(--color-border-subtle);
  }.fleet-empty-saved-row:last-child {
    border-bottom: none;
  }.fleet-empty-saved-info {
    display: flex;
    flex-direction: column;
    min-width: 0;
    gap: 1px;
  }.fleet-empty-saved-info strong {
    font-family: var(--font-mono);
    font-size: 11.5px;
    color: var(--color-text-primary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }.fleet-empty-saved-info span {
    font-family: var(--font-mono);
    font-size: 10px;
    color: var(--color-text-muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }/* ── SAVED PROCESSES SIDE PANE ── */ .fleet-saved-pane {
    width: 274px;
    flex-shrink: 0;
    background: var(--color-bg-card);
    border: 1px solid var(--color-border);
    border-radius: 12px;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    box-shadow: 0 1px 3px rgba(0, 0, 0, 0.03);
  }.saved-pane-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 9px 10px 7px;
    border-bottom: 1px solid var(--color-border-subtle);
    background: var(--color-bg-surface);
  }.saved-pane-title {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 11.5px;
    font-weight: 700;
    color: var(--color-text-primary);
  }.saved-pane-meta {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 7px 10px;
    font-size: 10px;
    color: var(--color-text-muted);
    border-bottom: 1px solid var(--color-border-subtle);
  }.saved-pane-warn {
    color: var(--color-warning);
  }.saved-pane-actions {
    display: flex;
    gap: 6px;
    padding: 7px 10px;
    border-bottom: 1px solid var(--color-border-subtle);
  }.saved-pane-empty {
    padding: 14px 12px;
    margin: 0;
    font-size: 11px;
    line-height: 1.5;
    color: var(--color-text-muted);
  }.saved-pane-list {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 6px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }.saved-pane-row {
    display: flex;
    align-items: center;
    gap: 7px;
    padding: 6px 7px;
    border: 1px solid var(--color-border-subtle);
    border-radius: 7px;
    background: var(--color-bg-raised);
  }.saved-pane-info {
    display: flex;
    flex-direction: column;
    min-width: 0;
    flex: 1;
    gap: 1px;
  }.saved-pane-info strong {
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--color-text-primary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }.saved-pane-info span {
    font-family: var(--font-mono);
    font-size: 9.5px;
    color: var(--color-text-muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }.meter-spark {
    width: 100%;
    height: 14px;
    margin-top: 2px;
  }.meter-spark polyline {
    fill: none;
    stroke-width: 1.2px;
    stroke-linejoin: round;
    stroke-linecap: round;
  }.meter-spark.cpu-spark polyline {
    stroke: var(--color-info, #38bdf8);
  }.meter-spark.mem-spark polyline {
    stroke: #a855f7;
  }.limit-hint {
    font-size: 9px;
    color: var(--color-text-muted);
    font-weight: 500;
  }
/* ── TAB 1: LOGS DECK ── */ .logs-drawer {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 0;
  }.logs-deck-wrap {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }.logs-deck-controls {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    flex-wrap: wrap;
    min-height: 32px;
    position: relative;
    z-index: 30;
  }.logs-controls-left {
    display: flex;
    align-items: center;
    gap: 8px;
    flex: 1;
    min-width: 0;
    overflow: visible;
  }.logs-controls-right {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-shrink: 0;
  }.menu-item {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 7px 10px;
    background: transparent;
    border: none;
    color: var(--color-text-primary);
    font-size: 12px;
    font-weight: 500;
    cursor: pointer;
    border-radius: 6px;
    transition: background 0.12s ease, color 0.12s ease;
    text-align: left;
    font-family: inherit;
    white-space: nowrap;
  }.menu-item:hover {
    background: var(--color-bg-hover);
    color: var(--color-text-primary);
  }.menu-item.text-danger {
    color: var(--color-error);
  }.menu-item.text-danger:hover {
    background: rgba(244, 63, 94, 0.12);
    color: var(--color-error);
  }.select-field {
    display: flex;
    align-items: center;
    gap: 6px;
  }.field-label {
    font-size: 11px;
    font-weight: 600;
    color: var(--color-text-secondary);
  }.segmented-control {
    display: flex;
    background: var(--color-bg-raised);
    border: 1px solid var(--color-border);
    border-radius: 6px;
    padding: 2px;
  }.seg-btn {
    padding: 4px 10px;
    background: transparent;
    border: none;
    border-radius: 4px;
    font-size: 11px;
    font-weight: 600;
    color: var(--color-text-secondary);
    cursor: pointer;
    transition: all 0.15s ease;
    font-family: inherit;
  }.seg-btn.active {
    background: var(--color-bg-surface);
    color: var(--color-accent);
    box-shadow: 0 1px 2px rgba(0, 0, 0, 0.06);
  }/* Terminal Log Card */ .log-stream-card {
    position: relative;
    flex: 1;
    min-height: 0;
    --log-bg: #090d13;
    --log-header-bg: #111722;
    --log-border: rgba(255, 255, 255, 0.08);
    --log-divider: rgba(255, 255, 255, 0.06);
    --log-head-bg: #0d131c;
    --log-text: #cbd5e1;
    --log-muted: #94a3b8;
    --log-ts: #64748b;
    --log-faint: #475569;
    --log-hover: rgba(255, 255, 255, 0.035);
    --log-error-text: #fda4af;
    --log-error-bg: rgba(244, 63, 94, 0.06);
    --log-warn-text: #fde047;
    --log-warn-bg: rgba(234, 179, 8, 0.05);
    --log-info-bg: rgba(56, 189, 248, 0.12);
    --log-info-text: #7dd3fc;
    --log-info-border: rgba(56, 189, 248, 0.25);
    --log-err-bg: rgba(244, 63, 94, 0.2);
    --log-err-text: #fb7185;
    --log-err-border: rgba(244, 63, 94, 0.4);
    --log-warn-bg-badge: rgba(234, 179, 8, 0.2);
    --log-warn-text-badge: #facc15;
    --log-warn-border: rgba(234, 179, 8, 0.4);
    background: var(--log-bg);
    border: 1px solid var(--log-border);
    border-radius: 8px;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }:global([data-theme="light"]) .log-stream-card,
  :global(html.light-mode) .log-stream-card {
    --log-bg: #ffffff;
    --log-header-bg: #f8fafc;
    --log-border: #e2e8f0;
    --log-divider: #e2e8f0;
    --log-head-bg: #f1f5f9;
    --log-text: #334155;
    --log-muted: #64748b;
    --log-ts: #64748b;
    --log-faint: #94a3b8;
    --log-hover: #f1f5f9;
    --log-error-text: #b91c1c;
    --log-error-bg: #fef2f2;
    --log-warn-text: #a16207;
    --log-warn-bg: #fffbeb;
    --log-info-bg: #e0f2fe;
    --log-info-text: #0369a1;
    --log-info-border: #bae6fd;
    --log-err-bg: #fee2e2;
    --log-err-text: #b91c1c;
    --log-err-border: #fecaca;
    --log-warn-bg-badge: #fef3c7;
    --log-warn-text-badge: #b45309;
    --log-warn-border: #fde68a;
  }.log-stream-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 6px 12px;
    background: var(--log-header-bg);
    border-bottom: 1px solid var(--log-divider);
  }.log-source-info {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 11px;
    color: var(--log-muted);
    overflow: hidden;
  }.log-source-path {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }.log-source-meta {
    flex-shrink: 0;
    white-space: nowrap;
  }.log-count-tag {
    font-size: 10px;
    color: var(--log-ts);
  }.log-header-actions {
    display: flex;
    align-items: center;
    gap: 6px;
  }.log-header-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 22px;
    height: 20px;
    padding: 0;
    border: 1px solid transparent;
    border-radius: 4px;
    background: transparent;
    color: var(--log-muted);
    cursor: pointer;
  }.log-header-btn:hover:not(:disabled) {
    border-color: var(--log-border);
    color: var(--color-accent);
  }.log-header-btn:disabled {
    opacity: 0.4;
    cursor: wait;
  }.log-lines-container {
    flex: 1;
    min-height: 0;
    overflow: auto;
    padding: 8px 12px;
    font-family: var(--font-mono, 'JetBrains Mono', monospace);
    font-size: 11.5px;
    line-height: 1.55;
  }.log-table {
    display: flex;
    flex-direction: column;
    gap: 1px;
    min-width: 640px;
  }.log-table-head {
    display: grid;
    grid-template-columns: 38px 138px 56px 96px minmax(0, 1fr);
    gap: 8px;
    padding: 4px 6px;
    margin: 0 -2px 2px;
    position: sticky;
    top: -8px;
    z-index: 2;
    background: var(--log-head-bg);
    border-bottom: 1px solid var(--log-border);
    font-family: var(--font-mono, monospace);
    font-size: 9px;
    font-weight: 700;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--log-ts);
  }.log-row {
    display: grid;
    grid-template-columns: 38px 138px 56px 96px minmax(0, 1fr);
    align-items: start;
    gap: 8px;
    color: var(--log-text);
    padding: 2px 6px;
    border-radius: 3px;
  }.log-row:hover {
    background: var(--log-hover);
  }.row-error {
    color: var(--log-error-text);
    background: var(--log-error-bg);
  }.row-warn {
    color: var(--log-warn-text);
    background: var(--log-warn-bg);
  }.log-line-no {
    color: var(--log-faint);
    text-align: right;
    user-select: none;
    font-size: 10px;
  }.log-ts {
    color: var(--log-ts);
    font-size: 10px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }.log-level-badge {
    font-size: 8.5px;
    font-weight: 700;
    line-height: 15px;
    text-align: center;
    padding: 0 4px;
    border-radius: 3px;
  }.level-err {
    background: var(--log-err-bg);
    color: var(--log-err-text);
    border: 1px solid var(--log-err-border);
  }.level-warn {
    background: var(--log-warn-bg-badge);
    color: var(--log-warn-text-badge);
    border: 1px solid var(--log-warn-border);
  }.level-info {
    background: var(--log-info-bg);
    color: var(--log-info-text);
    border: 1px solid var(--log-info-border);
  }.log-context {
    font-size: 10px;
    color: var(--log-muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }.log-msg {
    min-width: 0;
    word-break: break-word;
    white-space: pre-wrap;
  }.log-state-msg {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    height: 100%;
    min-height: 180px;
    gap: 10px;
    color: var(--log-ts);
    font-size: 12px;
  }.jump-latest-btn {
    position: absolute;
    right: 16px;
    bottom: 14px;
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 5px 10px;
    border: 1px solid var(--color-border);
    border-radius: 999px;
    background: var(--color-bg-card);
    color: var(--color-text-secondary);
    font-family: inherit;
    font-size: 10.5px;
    font-weight: 600;
    cursor: pointer;
    box-shadow: 0 3px 10px rgba(0, 0, 0, 0.18);
  }.jump-latest-btn:hover {
    border-color: var(--color-accent);
    color: var(--color-accent);
  }/* No Selection Wrap */ .no-selection-wrap {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 12px;
    padding: 40px;
    text-align: center;
    color: var(--color-text-muted);
  }.no-selection-wrap h3 {
    font-size: 16px;
    font-weight: 600;
    color: var(--color-text-primary);
    margin: 0;
  }.no-selection-wrap p {
    font-size: 13px;
    max-width: 360px;
    margin: 0;
  }</style>
