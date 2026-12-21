<script lang="ts">
  import { AlertCircle, Boxes, CheckCircle2, ChevronRight, HardDrive, Layers, MoreHorizontal, Package, Play, RefreshCw, SlidersHorizontal, Square } from '@lucide/svelte';
  import Badge from '../../components/ui/Badge.svelte';
  import Button from '../../components/ui/Button.svelte';
  import Card from '../../components/ui/Card.svelte';
  import { uiStore } from '../../stores/ui.svelte.ts';
  import { diskSeverityClass, formatAppSize } from './dashboardFormat';
  import type {
    AttentionSummary,
    DashboardLogEntry,
    DiskMount,
    FootprintContextItem,
    GroupedLogEntry,
    ProcessItem,
    ServiceDaemon,
    StorageContextItem,
  } from './types';

  let {
    attentionSummary,
    checksPending,
    checksUnavailable,
    showWatchdogModal = $bindable(false),
    failedPinnedCount,
    displayServices,
    servicesLoaded,
    servicesError,
    serviceActionRunning,
    confirmAllServicesAction,
    loadAvailableUnitsForModal,
    handleServiceContextMenu,
    logsLoaded,
    logsError,
    displayEvents,
    handleLogContextMenu,
    processesError,
    processesLoaded,
    displayTopProcesses,
    handleProcessContextMenu,
    detailsCollapsed = $bindable(true),
    detailsSectionRef = $bindable(null),
    storageSpotlight,
    diskUsage,
    diskUsageError,
    openStoragePathModal,
    handleStorageContextMenu,
    appFootprint,
    appFootprintError,
    handleFootprintContextMenu,
  }: {
    attentionSummary: AttentionSummary;
    checksPending: boolean;
    checksUnavailable: boolean;
    showWatchdogModal?: boolean;
    failedPinnedCount: number;
    displayServices: ServiceDaemon[];
    servicesLoaded: boolean;
    servicesError: boolean;
    serviceActionRunning: string | null;
    confirmAllServicesAction: (action: 'start' | 'stop') => void;
    loadAvailableUnitsForModal: () => void | Promise<void>;
    handleServiceContextMenu: (e: MouseEvent, svc: ServiceDaemon) => void;
    logsLoaded: boolean;
    logsError: boolean;
    displayEvents: GroupedLogEntry[];
    handleLogContextMenu: (e: MouseEvent, log: DashboardLogEntry) => void;
    processesError: boolean;
    processesLoaded: boolean;
    displayTopProcesses: ProcessItem[];
    handleProcessContextMenu: (e: MouseEvent, proc: ProcessItem) => void;
    detailsCollapsed?: boolean;
    detailsSectionRef?: HTMLDivElement | null;
    storageSpotlight: boolean;
    diskUsage: DiskMount[];
    diskUsageError: boolean;
    openStoragePathModal: (mount: string, device: string, used_gb: number, total_gb: number, fs_type?: string) => void;
    handleStorageContextMenu: (e: MouseEvent, item: StorageContextItem) => void;
    appFootprint: Record<'Flatpak' | 'RPM', { count: number; sizeBytes: number }> | null;
    appFootprintError: boolean;
    handleFootprintContextMenu: (e: MouseEvent, item: FootprintContextItem) => void;
  } = $props();

  function activateOnKeyboard(e: KeyboardEvent, action: () => void) {
    if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      action();
    }
  }
</script>

    <!-- 4. Two-Column Row (1:1): Needs Attention & Services -->
    <div class="two-col-grid col-1-1">
      <!-- "Needs attention" card -->
      <div id="needs-attention-card" class="card-wrap">
        <Card title="Needs Attention">
          {#snippet headerActions()}
            {#if attentionSummary.count > 0}
              <Badge variant={attentionSummary.severity === 'critical' ? 'error' : 'warning'}>
                {attentionSummary.count}
              </Badge>
            {/if}
          {/snippet}

          {#if attentionSummary.count === 0}
            <div class="all-clear-state">
              {#if checksPending}
                <RefreshCw size={18} class="all-clear-icon" />
              {:else if checksUnavailable}
                <AlertCircle size={18} class="all-clear-icon" />
              {:else}
                <CheckCircle2 size={22} class="all-clear-icon" />
              {/if}
              <div class="all-clear-text">
                <span class="all-clear-title">
                  {#if checksPending}Checking system health…
                  {:else if checksUnavailable}Some checks are unavailable
                  {:else}All systems normal{/if}
                </span>
                <span class="all-clear-sub">
                  {#if checksUnavailable}Unavailable checks are not counted as alerts.
                  {:else if attentionSummary.count === 0}No warnings or critical conditions detected{/if}
                </span>
              </div>
            </div>
          {:else}
            <div class="card-row-list">
              {#each attentionSummary.list as item (item.id)}
                <button
                  type="button"
                  class="data-row clickable-row"
                  onclick={() => item.action()}
                  title={item.guidance}
                >
                  <div class="data-row-left">
                    <span class="status-dot {item.severity}"></span>
                    <span class="data-row-label">{item.label}</span>
                  </div>
                  <span class="data-row-value mono">{item.value}<span class="attention-checked-at">{item.checkedAt}</span></span>
                </button>
              {/each}
            </div>
          {/if}
        </Card>
      </div>

      <!-- "Services" card -->
      <div class="card-wrap service-card-wrap">
        <Card title="Services">
          {#snippet headerActions()}
            {#if failedPinnedCount > 0}
              <Badge variant="error">{failedPinnedCount} failed</Badge>
            {/if}
            {#if displayServices.length > 0}
              <Button
                variant="ghost"
                size="sm"
                onclick={() => confirmAllServicesAction('start')}
                disabled={!!serviceActionRunning}
                title="Start all pinned services"
              >
                <Play size={12} />
                <span>Start All</span>
              </Button>
              <Button
                variant="ghost"
                size="sm"
                onclick={() => confirmAllServicesAction('stop')}
                disabled={!!serviceActionRunning}
                title="Stop all running pinned services"
              >
                <Square size={12} />
                <span>Stop All</span>
              </Button>
            {/if}
            <button
              type="button"
              class="icon-ghost-btn"
              onclick={() => {
                showWatchdogModal = true;
                loadAvailableUnitsForModal();
              }}
              title="Configure Watchdog Services"
            >
              <SlidersHorizontal size={13} />
            </button>
            <button
              type="button"
              class="card-header-link"
              onclick={() => {
                uiStore.serviceSearchQuery = '';
                uiStore.serviceFilter = 'all';
                uiStore.navigateTo('service-manager');
              }}
            >
              Show all
            </button>
          {/snippet}

          <div class="card-row-list services-card-list">
            {#if servicesError}
              <div class="all-clear-state compact"><span class="all-clear-title">Service status unavailable</span></div>
            {:else if !servicesLoaded}
              <div class="all-clear-state compact"><span class="all-clear-title">Loading services…</span></div>
            {:else if displayServices.length === 0}
              <div class="all-clear-state compact"><span class="all-clear-title">No services pinned</span></div>
            {:else}
            {#each displayServices as svc (svc.name)}
              <div
                class="data-row hoverable-row"
                role="button"
                tabindex="0"
                onclick={() => {
                  uiStore.serviceFilter = svc.status === 'failed' ? 'failed' : 'all';
                  uiStore.serviceSearchQuery = svc.name.replace(/\.service$/, '');
                  uiStore.navigateTo('service-manager');
                }}
                onkeydown={(e) => { if (e.target === e.currentTarget) activateOnKeyboard(e, () => { uiStore.serviceFilter = svc.status === 'failed' ? 'failed' : 'all'; uiStore.serviceSearchQuery = svc.name.replace(/\.service$/, ''); uiStore.navigateTo('service-manager'); }); }}
                oncontextmenu={(e) => handleServiceContextMenu(e, svc)}
                title="Open service in Service Manager"
              >
                <div class="data-row-left">
                  <span class="status-dot {svc.status === 'active' ? 'active' : svc.status === 'failed' ? 'critical' : 'inactive'}"></span>
                  <span class="data-row-label">{svc.label || svc.name}</span>
                  {#if svc.status === 'inactive' || svc.subState === 'dead' || svc.subState === 'stopped'}
                    <span class="status-muted-text">stopped</span>
                  {:else if svc.status === 'unknown'}
                    <span class="status-muted-text">{svc.subState}</span>
                  {/if}
                </div>
                <div class="data-row-right">
                  <button
                    type="button"
                    class="row-kebab-trigger"
                    onclick={(e) => {
                      e.stopPropagation();
                      handleServiceContextMenu(e, svc);
                    }}
                    title="Service actions"
                    aria-label="Service actions"
                  >
                    <MoreHorizontal size={14} />
                  </button>
                </div>
              </div>
            {/each}
            {/if}
          </div>
        </Card>
      </div>
    </div>

    <!-- 5. Two-Column Row (3:2): Recent Events & Top Processes -->
    <div class="two-col-grid col-3-2">
      <!-- "Recent events" card (3) -->
      <div class="card-wrap flex-3">
        <Card title="Recent Events">
          {#snippet headerActions()}
            <button
              type="button"
              class="card-header-link"
              onclick={() => {
                uiStore.preAppliedJournalPriority = '4';
                uiStore.preAppliedJournalSearch = '';
                uiStore.navigateTo('journal-logs', 'journal');
              }}
            >
              Full logs
            </button>
          {/snippet}

          {#if !logsLoaded}
            <div class="all-clear-state compact"><span class="all-clear-title">Loading recent events…</span></div>
          {:else if logsError}
            <div class="all-clear-state compact"><span class="all-clear-title">Recent events unavailable</span></div>
          {:else if displayEvents.length === 0}
            <div class="all-clear-state compact">
              <CheckCircle2 size={18} class="all-clear-icon" />
              <span class="all-clear-title">No recent warnings or errors</span>
            </div>
          {:else}
            <div class="card-row-list">
              {#each displayEvents as log}
                <div
                  class="data-row hoverable-row event-row"
                  role="button"
                  tabindex="0"
                  onclick={() => {
                    uiStore.preAppliedJournalPriority = log.level === 'Err' ? '3' : '4';
                    uiStore.preAppliedJournalSearch = log.service || '';
                    uiStore.navigateTo('journal-logs', 'journal');
                  }}
                  onkeydown={(e) => { if (e.target === e.currentTarget) activateOnKeyboard(e, () => { uiStore.preAppliedJournalPriority = log.level === 'Err' ? '3' : '4'; uiStore.preAppliedJournalSearch = log.service || ''; uiStore.navigateTo('journal-logs', 'journal'); }); }}
                  oncontextmenu={(e) => handleLogContextMenu(e, log)}
                  title="Open event in Journal"
                >
                  <div class="event-row-main">
                    <Badge variant={log.level === 'Err' ? 'error' : 'warning'} class="event-badge">
                      {log.level}
                    </Badge>
                    <span class="event-time mono">{log.time}</span>
                    <span class="event-service mono" title={log.service}>{log.service}</span>
                    <span class="event-msg mono" title={log.message}>{log.message}</span>
                    {#if log.count > 1}
                      <Badge variant="muted" class="event-count" title={`${log.count} identical entries in a row`}>
                        ×{log.count}
                      </Badge>
                    {/if}
                  </div>
                  <div class="data-row-right">
                    <button
                      type="button"
                      class="row-kebab-trigger"
                      onclick={(e) => {
                        e.stopPropagation();
                        handleLogContextMenu(e, log);
                      }}
                      title="Log actions"
                      aria-label="Log actions"
                    >
                      <MoreHorizontal size={14} />
                    </button>
                  </div>
                </div>
              {/each}
            </div>
          {/if}
        </Card>
      </div>

      <!-- "Top processes" card (2) -->
      <div class="card-wrap flex-2">
        <Card title="Top Processes">
          {#snippet headerActions()}
            <button
              type="button"
              class="card-header-link"
              onclick={() => {
                uiStore.processSearchQuery = '';
                uiStore.navigateTo('system-monitor');
              }}
            >
              All processes
            </button>
          {/snippet}

          <div class="card-row-list">
            {#if processesError}
              <div class="all-clear-state compact"><span class="all-clear-title">Process data unavailable</span></div>
            {:else if !processesLoaded}
              <div class="all-clear-state compact"><span class="all-clear-title">Loading processes…</span></div>
            {:else if displayTopProcesses.length === 0}
              <div class="all-clear-state compact"><span class="all-clear-title">No processes to show</span></div>
            {:else}
            {#each displayTopProcesses as proc (proc.pid)}
              <div
                class="data-row hoverable-row"
                role="button"
                tabindex="0"
                onclick={() => {
                  uiStore.processSearchQuery = proc.name;
                  uiStore.navigateTo('system-monitor');
                }}
                onkeydown={(e) => { if (e.target === e.currentTarget) activateOnKeyboard(e, () => { uiStore.processSearchQuery = proc.name; uiStore.navigateTo('system-monitor'); }); }}
                oncontextmenu={(e) => handleProcessContextMenu(e, proc)}
                title="Open {proc.name} in System Monitor"
              >
                <div class="data-row-left">
                  <span class="proc-pid mono">{proc.pid}</span>
                  <span class="data-row-label">{proc.name}</span>
                </div>
                <div class="data-row-right">
                  <span class="proc-stat mono" title="CPU usage">CPU {(proc.cpu_percent ?? 0).toFixed(1)}%</span>
                  <span class="proc-stat mono text-muted" title="Memory usage">RAM {proc.mem_percent !== undefined || proc.memory_percent !== undefined ? `${((proc.mem_percent ?? proc.memory_percent) ?? 0).toFixed(1)}%` : '—'}</span>
                  <button
                    type="button"
                    class="row-kebab-trigger"
                    onclick={(e) => {
                      e.stopPropagation();
                      handleProcessContextMenu(e, proc);
                    }}
                    title="Process actions"
                    aria-label="Process actions"
                  >
                    <MoreHorizontal size={14} />
                  </button>
                </div>
              </div>
            {/each}
            {/if}
          </div>
        </Card>
      </div>
    </div>

    <!-- 6. Collapsed "Details" section (collapsed by default) -->
    <div
      class="details-card-container"
      class:spotlight={storageSpotlight}
      bind:this={detailsSectionRef}
    >
      <Card collapsible={true} bind:collapsed={detailsCollapsed} title="Storage Breakdown & Footprint" class="details-card">
      <div class="details-grid">
        <!-- Sub-panel 1: Storage Breakdown -->
        <div class="subpanel">
          <div class="subpanel-head">
            <span class="subpanel-chip"><HardDrive size={13} /></span>
            <span class="subpanel-title">Storage Breakdown</span>
            <span class="subpanel-meta">
              {diskUsage?.length ? `${diskUsage.length} mount${diskUsage.length === 1 ? '' : 's'}` : ''}
            </span>
          </div>
          <div class="card-row-list storage-list">
            {#if diskUsage && diskUsage.length > 0}
              {#each diskUsage as disk (disk.mount)}
                <!-- svelte-ignore a11y_click_events_have_key_events -->
                <!-- svelte-ignore a11y_no_static_element_interactions -->
                <div
                  class="data-row hoverable-row storage-row"
                  role="button"
                  tabindex="0"
                  onclick={() => openStoragePathModal(disk.mount, disk.device, disk.used_gb, disk.total_gb, disk.fs_type)}
                  onkeydown={(e) => { if (e.target === e.currentTarget) activateOnKeyboard(e, () => openStoragePathModal(disk.mount, disk.device, disk.used_gb, disk.total_gb, disk.fs_type)); }}
                  oncontextmenu={(e) => handleStorageContextMenu(e, { title: `${disk.mount} Storage`, mount: disk.mount, device: disk.device, fs_type: disk.fs_type, used_gb: disk.used_gb, total_gb: disk.total_gb })}
                  title="Inspect {disk.mount} storage"
                >
                  <div class="data-row-left">
                    <span class="row-icon-wrap"><HardDrive size={13} /></span>
                    <span class="data-row-label mono">{disk.mount}</span>
                    <span class="storage-device">({disk.device})</span>
                  </div>
                  <div class="data-row-right storage-row-right">
                    <span class="capacity-bar" title="{disk.percent ?? 0}% used">
                      <span class="capacity-fill {diskSeverityClass(disk.percent ?? 0)}" style="width: {Math.min(100, disk.percent ?? 0)}%"></span>
                    </span>
                    <span class="data-row-value mono">{(disk.used_gb ?? 0).toFixed(1)} / {(disk.total_gb ?? 0).toFixed(0)} GB</span>
                    <span class="pct-badge mono {diskSeverityClass(disk.percent ?? 0)}">{(disk.percent ?? 0).toFixed(0)}%</span>
                  </div>
                </div>
              {/each}
            {:else}
              <div class="panel-empty">
                <span class="panel-empty-icon">
                  {#if diskUsageError}
                    <AlertCircle size={18} />
                  {:else}
                    <RefreshCw size={18} class="animate-spin-slow" />
                  {/if}
                </span>
                <span class="panel-empty-title">
                  {diskUsageError ? 'Storage data unavailable' : 'Loading storage…'}
                </span>
                <span class="panel-empty-sub">
                  {diskUsageError
                    ? 'The mounted filesystems could not be read. Use Reload in the header to try again.'
                    : 'Reading mounted filesystems and their capacity…'}
                </span>
              </div>
            {/if}
          </div>
        </div>

        <!-- Sub-panel 2: Application & Disk Footprint -->
        <div class="subpanel">
          <div class="subpanel-head">
            <span class="subpanel-chip"><Layers size={13} /></span>
            <span class="subpanel-title">Application &amp; System Footprint</span>
          </div>
          <div class="footprint-summary-list">
            {#each ['Flatpak', 'RPM'] as source}
              {@const stats = appFootprint?.[source as 'Flatpak' | 'RPM']}
              <Button
                variant="ghost"
                class="footprint-summary-row"
                onclick={() => uiStore.navigateTo('app-manager', source)}
                oncontextmenu={(e) => handleFootprintContextMenu(e, { title: `${source} applications`, size: stats ? `${stats.count} apps · ${formatAppSize(stats.sizeBytes)}` : 'Application size summary', type: source === 'Flatpak' ? 'flatpak' : 'rpm' })}
              >
                <span class="footprint-chip">
                  {#if source === 'Flatpak'}<Boxes size={13} />{:else}<Package size={13} />{/if}
                </span>
                <span class="footprint-summary-main">
                  <span class="footprint-summary-name">{source} applications</span>
                  <span class="footprint-summary-meta">
                    {#if stats}
                      {stats.count} {stats.count === 1 ? 'app' : 'apps'}
                    {:else if appFootprintError}
                      Details unavailable
                    {:else}
                      Loading details…
                    {/if}
                  </span>
                </span>
                <span class="footprint-summary-size">{stats ? formatAppSize(stats.sizeBytes) : '—'}</span>
                <ChevronRight size={14} class="footprint-chevron" />
              </Button>
            {/each}
            <span class="status-muted-text footprint-hint">Installed size total for detected desktop apps.</span>
          </div>
        </div>
      </div>
    </Card>
    </div>

<style>
  /* ── Two-Column Grids (17px gutter, with strict minmax for responsiveness) ── */
  .two-col-grid {
    display: grid;
    gap: 17px;
    align-items: stretch;
    width: 100%;
    max-width: 100%;
    min-width: 0;
    box-sizing: border-box;
  }

  .two-col-grid.col-1-1 {
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
  }

  .two-col-grid.col-3-2 {
    grid-template-columns: minmax(0, 3fr) minmax(0, 2fr);
  }

  .card-wrap {
    display: flex;
    flex-direction: column;
    min-width: 0;
    max-width: 100%;
    overflow: hidden;
  }

  .card-wrap :global(.card) {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-width: 0;
    max-width: 100%;
    padding: 12px 16px 8px 16px;
    box-sizing: border-box;
    overflow: hidden;
  }

  .service-card-wrap {
    align-self: start;
    width: 100%;
  }

  .service-card-wrap :global(.card) {
    height: auto;
  }

  .card-wrap :global(.card .card-header-row) {
    margin-bottom: 6px;
    padding-bottom: 6px;
    border-bottom: 1px solid var(--color-border-subtle);
    min-width: 0;
  }

  .card-wrap :global(.card-title-header) {
    font-size: 13.5px;
    font-weight: 700;
    color: var(--color-text-primary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .icon-ghost-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    background: transparent;
    border: none;
    color: var(--color-text-muted);
    cursor: pointer;
    padding: 3px;
    border-radius: 4px;
    transition: color 0.15s ease, background 0.15s ease;
    flex-shrink: 0;
  }

  .icon-ghost-btn:hover {
    color: var(--color-text-primary);
    background: var(--color-bg-hover);
  }

  .card-header-link {
    background: none;
    border: none;
    font-size: 12px;
    color: var(--color-text-muted);
    cursor: pointer;
    padding: 2px 4px;
    border-radius: 4px;
    transition: color 0.15s ease;
    flex-shrink: 0;
    white-space: nowrap;
  }

  .card-header-link:hover {
    color: var(--color-text-primary);
    text-decoration: underline;
  }

  /* ── Card Row List & Dividers ── */
  .card-row-list {
    display: flex;
    flex-direction: column;
    flex: 1;
    min-width: 0;
    width: 100%;
    overflow: hidden;
  }

  .services-card-list {
    flex: 0 1 auto;
    min-height: 0;
    max-height: 182px;
    overflow-y: auto;
    scrollbar-width: thin;
    overscroll-behavior: contain;
  }

  .services-card-list .data-row {
    flex: 0 0 auto;
    min-height: 26px;
    padding: 4px 8px;
  }

  .data-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 7px 8px;
    border-bottom: 1px solid var(--color-border-subtle);
    background: transparent;
    border-top: none;
    border-left: none;
    border-right: none;
    text-align: left;
    width: 100%;
    min-width: 0;
    box-sizing: border-box;
    font-size: 12.5px;
    color: var(--color-text-primary);
    border-radius: 4px;
    transition: background 0.12s ease;
    overflow: hidden;
  }

  .data-row:last-child {
    border-bottom: none;
  }

  .data-row.hoverable-row,
  .data-row.clickable-row {
    cursor: pointer;
  }

  .data-row.hoverable-row:hover,
  .data-row.clickable-row:hover {
    background: var(--color-bg-hover);
  }

  .data-row-left {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    flex: 1 1 auto;
    overflow: hidden;
  }

  .data-row-label {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    font-weight: 500;
  }

  .data-row-right {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-shrink: 0;
  }

  .data-row-value {
    font-size: 12px;
    color: var(--color-text-secondary);
    white-space: nowrap;
    flex-shrink: 0;
  }

  /* Status Dots (Semantic green/amber/red only) */
  .status-dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    flex-shrink: 0;
  }

  .status-dot.active {
    background: var(--color-success);
  }

  .status-dot.critical {
    background: var(--color-error);
  }

  .status-dot.warning {
    background: var(--color-warning);
  }

  .status-dot.inactive {
    background: #6b7280;
  }

  .health-dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    flex-shrink: 0;
  }

  .health-dot.critical {
    background: var(--color-error);
  }

  .health-dot.warning {
    background: var(--color-warning);
  }

  .status-muted-text {
    font-size: 11px;
    color: var(--color-text-muted);
    font-style: italic;
  }

  .row-kebab-trigger {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 20px;
    height: 20px;
    border-radius: 4px;
    background: transparent;
    border: none;
    color: var(--color-text-muted);
    cursor: pointer;
    opacity: 0;
    transition: opacity 0.12s ease, background 0.12s ease, color 0.12s ease;
    flex-shrink: 0;
  }

  .data-row:hover .row-kebab-trigger,
  .row-kebab-trigger:focus {
    opacity: 1;
  }

  @media (hover: none) {
    .row-kebab-trigger { opacity: 1; }
  }

  .row-kebab-trigger:hover {
    background: rgba(255, 255, 255, 0.08);
    color: var(--color-text-primary);
  }

  /* All Clear Empty State */
  .all-clear-state {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 12px;
    padding: 24px 16px;
    flex: 1;
  }

  .all-clear-state.compact {
    padding: 16px;
    gap: 8px;
  }

  .all-clear-icon {
    color: var(--color-success);
    flex-shrink: 0;
  }

  .all-clear-text {
    display: flex;
    flex-direction: column;
  }

  .all-clear-title {
    font-size: 13px;
    font-weight: 600;
    color: var(--color-text-primary);
  }

  .all-clear-sub {
    font-size: 11.5px;
    color: var(--color-text-muted);
  }

  /* Recent Events Row (Guaranteed Responsiveness & Truncation) */
  .event-row {
    padding: 6px 8px;
    min-width: 0;
    width: 100%;
    box-sizing: border-box;
    overflow: hidden;
  }

  .event-row-main {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    flex: 1 1 0%;
    overflow: hidden;
  }

  .event-badge {
    flex-shrink: 0;
  }

  .event-time {
    font-size: 11.5px;
    color: var(--color-text-muted);
    flex-shrink: 0;
  }

  .event-service {
    font-size: 11.5px;
    color: var(--color-text-muted);
    flex-shrink: 0;
    max-width: 140px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .event-count {
    flex-shrink: 0;
  }

  .event-msg {
    font-size: 12px;
    color: var(--color-text-secondary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    min-width: 0;
    flex: 1 1 0%;
  }

  /* Top Processes Specific */
  .proc-pid {
    font-size: 11.5px;
    color: var(--color-text-muted);
    width: 44px;
    flex-shrink: 0;
  }

  .proc-stat {
    font-size: 12px;
    color: var(--color-text-primary);
    min-width: 44px;
    text-align: right;
  }

  /* ── 6. Details Section (Whole Row Clickable) ── */
  .details-card-container {
    width: 100%;
    max-width: 100%;
    box-sizing: border-box;
    scroll-margin-top: 12px;
    border-radius: var(--radius, 10px);
  }

  /* Brief outline after the Disk tile jumps here, so the eye lands on it. */
  .details-card-container.spotlight {
    animation: storage-spotlight 1.8s ease-out;
  }

  @keyframes storage-spotlight {
    0% {
      box-shadow: 0 0 0 2px var(--color-accent);
    }
    100% {
      box-shadow: 0 0 0 2px transparent;
    }
  }

  .details-card-container :global(.card-header-row) {
    user-select: none;
    border-radius: 6px;
    padding: 4px 6px;
    margin: -4px -6px 8px -6px;
    transition: background 0.15s ease;
  }

  .details-card-container :global(.card-title-header:hover) {
    color: var(--color-accent);
  }

  .details-card-container :global(.card-collapse-btn) {
    transition: background 0.15s ease, border-color 0.15s ease, color 0.15s ease, transform 0.15s ease;
  }

  .details-card-container :global(.card-collapse-btn:hover) {
    transform: scale(1.06);
  }

  :global(.details-card) {
    background: var(--color-bg-card) !important;
  }

  .details-grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 17px;
    padding: 8px 0 4px 0;
  }

  .attention-checked-at {
    display: block;
    margin-top: 2px;
    color: var(--color-text-muted);
    font-size: 10px;
    font-family: var(--font-sans);
  }

  /* Sub-panel header — a raised band so it reads as a header, not as content */
  .subpanel {
    display: flex;
    flex-direction: column;
    border: 1px solid var(--color-border);
    border-radius: 10px;
    overflow: hidden;
    background: var(--color-bg-card);
  }

  .subpanel-head {
    display: flex;
    align-items: center;
    gap: 9px;
    padding: 10px 14px;
    background: var(--color-bg-raised);
    border-bottom: 1px solid var(--color-border);
  }

  .subpanel-chip {
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    border-radius: 6px;
    background: var(--color-module-icon-bg);
    border: 1px solid var(--color-module-icon-border);
    color: var(--color-accent);
    flex-shrink: 0;
  }

  .subpanel-title {
    font-size: 11.5px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.6px;
    color: var(--color-text-primary);
  }

  .subpanel-meta {
    margin-left: auto;
    font-size: 11px;
    color: var(--color-text-muted);
    white-space: nowrap;
  }

  /* ── Sub-panel empty state ───────────────────────────────────── */
  .panel-empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 7px;
    padding: 30px 20px;
    text-align: center;
  }

  .panel-empty-icon {
    display: grid;
    place-items: center;
    width: 40px;
    height: 40px;
    border-radius: 10px;
    background: var(--color-bg-raised);
    border: 1px solid var(--color-border);
    color: var(--color-text-muted);
    margin-bottom: 2px;
  }

  .panel-empty-title {
    font-size: 13px;
    font-weight: 600;
    color: var(--color-text-primary);
  }

  .panel-empty-sub {
    font-size: 11.5px;
    color: var(--color-text-muted);
    max-width: 330px;
    line-height: 1.5;
  }

  .footprint-summary-list {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 8px;
  }

  /* Ghost button + row styling. :global() is required because the <Button>
     element carries the Button component's scope hash, not this component's.
     The default button size is used on purpose — the global .btn-sm rules
     force a 28px height with !important, which a row cannot live with. */
  .footprint-summary-list :global(.footprint-summary-row) {
    display: flex;
    align-items: center;
    justify-content: flex-start;
    gap: 10px;
    width: 100%;
    min-height: 52px;
    padding: 9px 10px;
    border: 1px solid transparent;
    border-radius: 8px;
    background: transparent;
    text-align: left;
    font-size: 12px;
    transition: background 0.15s ease, border-color 0.15s ease;
  }

  .footprint-summary-list :global(.footprint-summary-row:hover) {
    background: var(--color-accent-muted);
    border-color: var(--color-accent-glow);
  }

  .footprint-chip {
    display: grid;
    place-items: center;
    width: 26px;
    height: 26px;
    border-radius: 7px;
    background: var(--color-bg-raised);
    border: 1px solid var(--color-border);
    color: var(--color-text-muted);
    flex-shrink: 0;
    transition: color 0.15s ease, border-color 0.15s ease;
  }

  .footprint-summary-list :global(.footprint-summary-row:hover .footprint-chip) {
    color: var(--color-accent);
    border-color: var(--color-accent-glow);
  }

  .footprint-summary-main {
    display: flex;
    flex: 1;
    min-width: 0;
    flex-direction: column;
    gap: 3px;
  }

  .footprint-summary-name {
    color: var(--color-text-primary);
    font-size: 12px;
    font-weight: 600;
  }

  .footprint-summary-meta {
    color: var(--color-text-muted);
    font-size: 10.5px;
  }

  .footprint-summary-size {
    color: var(--color-text-secondary);
    font-family: var(--font-mono);
    font-size: 12px;
    font-weight: 700;
    white-space: nowrap;
  }

  .footprint-chevron {
    color: var(--color-text-muted);
    flex-shrink: 0;
    transition: transform 0.15s ease, color 0.15s ease;
  }

  .footprint-summary-list :global(.footprint-summary-row:hover .footprint-chevron) {
    color: var(--color-accent);
    transform: translateX(2px);
  }

  .footprint-hint {
    padding: 10px 10px 4px;
  }

  /* ── Storage rows ─────────────────────────────────────────────────── */
  .storage-list {
    padding: 4px 6px;
  }

  .storage-row {
    gap: 10px;
    border-radius: 8px;
    border-bottom: none;
    padding: 9px 8px;
  }

  .storage-row:hover {
    background: var(--color-accent-muted);
    box-shadow: inset 2px 0 0 var(--color-accent);
  }

  .row-icon-wrap {
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    border-radius: 6px;
    background: var(--color-bg-raised);
    color: var(--color-text-muted);
    flex-shrink: 0;
    transition: color 0.15s ease;
  }

  .storage-row:hover .row-icon-wrap {
    color: var(--color-accent);
  }

  .storage-device {
    font-size: 11px;
    color: var(--color-text-muted);
    white-space: nowrap;
  }

  .storage-row-right {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-shrink: 0;
  }

  .capacity-bar {
    display: block;
    width: 90px;
    height: 5px;
    border-radius: 999px;
    background: var(--color-bg-raised);
    overflow: hidden;
    flex-shrink: 0;
  }

  .capacity-fill {
    display: block;
    height: 100%;
    border-radius: 999px;
    background: var(--color-accent);
    transition: width 0.3s ease, background 0.2s ease;
  }

  .capacity-fill.is-warning {
    background: var(--color-warning);
  }

  .capacity-fill.is-critical {
    background: var(--color-error);
  }

  .pct-badge {
    font-size: 11px;
    color: var(--color-text-secondary);
    padding: 2px 7px;
    border-radius: 999px;
    background: var(--color-bg-raised);
    border: 1px solid var(--color-border);
    white-space: nowrap;
  }

  .pct-badge.is-warning {
    color: var(--color-warning);
    background: var(--color-warning-muted);
    border-color: rgba(245, 158, 11, 0.3);
  }

  .pct-badge.is-critical {
    color: var(--color-error);
    background: var(--color-error-muted);
    border-color: rgba(239, 68, 68, 0.3);
  }

  .mono {
    font-family: var(--font-mono);
  }

  .text-muted {
    color: var(--color-text-muted);
  }

  @media (max-width: 1050px) {
    .two-col-grid.col-1-1,
    .two-col-grid.col-3-2 { grid-template-columns: minmax(0, 1fr); gap: 10px; }
    .details-grid { grid-template-columns: minmax(0, 1fr); gap: 8px; }
  }
</style>
