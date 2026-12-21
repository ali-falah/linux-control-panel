<script lang="ts">
  import { ArrowDown, ArrowUp, Check, Plus, RefreshCw, RotateCcw, Search, ShieldCheck, X } from '@lucide/svelte';
  import Button from '../../components/ui/Button.svelte';
  import { portal } from '../../actions/portal.ts';
  import type { ServiceDaemon, WatchdogUnit } from './types';

  let {
    showWatchdogModal = $bindable(false),
    watchdogServices,
    availableUnits,
    filteredAvailableUnits,
    loadingUnits,
    watchdogSearchQuery = $bindable(''),
    draggedIndex,
    dragOverIndex,
    handleDragStart,
    handleDragOver,
    handleDragLeave,
    handleDrop,
    handleDragEnd,
    togglePinService,
    resetWatchdogDefaults,
    addPresetBundle,
    moveWatchdogService,
  }: {
    showWatchdogModal?: boolean;
    watchdogServices: ServiceDaemon[];
    availableUnits: WatchdogUnit[];
    filteredAvailableUnits: WatchdogUnit[];
    loadingUnits: boolean;
    watchdogSearchQuery?: string;
    draggedIndex: number | null;
    dragOverIndex: number | null;
    handleDragStart: (e: DragEvent, index: number) => void;
    handleDragOver: (e: DragEvent, index: number) => void;
    handleDragLeave: (index: number) => void;
    handleDrop: (e: DragEvent, targetIndex: number) => void;
    handleDragEnd: () => void;
    togglePinService: (name: string, defaultLabel?: string, active_state?: string) => void;
    resetWatchdogDefaults: () => void;
    addPresetBundle: (bundle: Array<{ name: string; label: string }>) => void;
    moveWatchdogService: (index: number, direction: -1 | 1) => void;
  } = $props();
</script>

{#if showWatchdogModal}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <div use:portal class="modal-backdrop" onclick={() => showWatchdogModal = false} role="presentation">
    <div class="modal-glass-card modal-watchdog-card" onclick={(e) => e.stopPropagation()} role="dialog" aria-modal="true" tabindex="-1">
      <div class="modal-header-row">
        <div style="display:flex; align-items:center; gap:10px;">
          <ShieldCheck size={20} style="color:var(--color-success);" />
          <div>
            <h3 style="margin:0; font-size:16px; font-weight:700; color:var(--color-text-primary);">Customize Watchdog Services</h3>
            <span style="font-size:11.5px; color:var(--color-text-muted);">Select and configure critical system services to monitor on your dashboard</span>
          </div>
        </div>
        <button type="button" class="close-modal-btn" onclick={() => showWatchdogModal = false}>&times;</button>
      </div>

      <div class="watchdog-modal-body-2col">
        <!-- LEFT COLUMN: System Directory Search & Custom Adder (58% width) -->
        <div class="watchdog-col-left">
          <div class="watchdog-section" style="flex:1; min-height:0; display:flex; flex-direction:column;">
            <div style="display:flex; justify-content:space-between; align-items:center; margin-bottom:8px;">
              <label for="watchdog-search-input" style="font-size:12.5px; font-weight:700; color:var(--color-text-primary);">
                System Services Directory
              </label>
              <span style="font-size:11px; color:var(--color-text-muted);">
                {loadingUnits ? 'Loading…' : `${availableUnits.length} available`}
              </span>
            </div>

            <div class="search-input-wrap">
              <Search size={14} class="search-icon" />
              <input
                id="watchdog-search-input"
                type="text"
                class="form-input"
                placeholder="Search installed services (e.g. docker, redis, nginx, firewalld, ufw)..."
                bind:value={watchdogSearchQuery}
              />
            </div>

            <div class="available-services-list-expanded">
              {#if loadingUnits}
                <div style="padding:32px; text-align:center; color:var(--color-text-muted); font-size:12.5px;">
                  <RefreshCw size={16} class="animate-spin-slow" style="margin-right:6px;" /> Loading installed service units…
                </div>
              {:else if filteredAvailableUnits.length === 0}
                <div style="padding:32px; text-align:center; color:var(--color-text-muted); font-size:12.5px;">
                  {watchdogSearchQuery ? `No service found matching "${watchdogSearchQuery}".` : 'No services available.'}
                </div>
              {:else}
                {#each filteredAvailableUnits as u}
                  {@const isPinned = watchdogServices.some(s => s.name === u.name)}
                  <div class="avail-unit-row-card" class:is-pinned-row={isPinned}>
                    <div class="avail-unit-meta">
                      <div style="display:flex; align-items:center; gap:8px;">
                        <span class="avail-unit-name font-mono">{u.name}</span>
                        <span class="unit-state-tag" class:active={u.active_state === 'active'} class:failed={u.active_state === 'failed'}>
                          {u.active_state}
                        </span>
                      </div>
                      {#if u.description}
                        <span class="avail-unit-desc">{u.description}</span>
                      {/if}
                    </div>
                    <button
                      type="button"
                      class="pin-toggle-btn"
                      class:pinned={isPinned}
                      onclick={() => togglePinService(u.name, u.description, u.active_state)}
                    >
                      {#if isPinned}
                        <Check size={13} />
                        <span>Pinned</span>
                      {:else}
                        <Plus size={13} />
                        <span>Pin to Watchdog</span>
                      {/if}
                    </button>
                  </div>
                {/each}
              {/if}
            </div>
          </div>
        </div>

        <!-- RIGHT COLUMN: Pinned Services & Quick Presets (42% width) -->
        <div class="watchdog-col-right">
          <!-- Section 1: Active Pinned Services -->
          <div class="watchdog-section" style="flex:1; min-height:0; display:flex; flex-direction:column;">
            <div style="display:flex; justify-content:space-between; align-items:center; margin-bottom:8px;">
              <span style="font-size:12.5px; font-weight:700; color:var(--color-text-primary);">
                Pinned on Dashboard ({watchdogServices.length})
              </span>
              <button
                type="button"
                onclick={resetWatchdogDefaults}
                style="font-size:11px; color:var(--color-text-muted); background:transparent; border:none; cursor:pointer; display:flex; align-items:center; gap:4px;"
                title="Reset to default 6 services"
              >
                <RotateCcw size={11} /> Reset Defaults
              </button>
            </div>

            <div class="pinned-services-scroll-panel">
              {#if watchdogServices.length === 0}
                <div style="padding:24px; text-align:center; color:var(--color-text-muted); font-size:12px; font-style:italic;">
                  No services currently pinned.<br />Pick services from the left or click a preset below.
                </div>
              {:else}
                {#each watchdogServices as svc, i (svc.name)}
                  <div
                    class="pinned-service-row"
                    class:is-dragging={draggedIndex === i}
                    class:is-dragover={dragOverIndex === i}
                    role="listitem"
                    title="Drag to reorder. Use the up and down buttons with a keyboard."
                    draggable="true"
                    ondragstart={(e) => handleDragStart(e, i)}
                    ondragover={(e) => handleDragOver(e, i)}
                    ondragleave={() => handleDragLeave(i)}
                    ondrop={(e) => handleDrop(e, i)}
                    ondragend={handleDragEnd}
                  >
                    <div class="service-reorder-buttons" aria-label="Reorder service">
                      <Button variant="ghost" size="sm" class="drag-handle" aria-label="Move {svc.label} up" title="Move up" disabled={i === 0} onclick={() => moveWatchdogService(i, -1)}><ArrowUp size={11} /></Button>
                      <Button variant="ghost" size="sm" class="drag-handle" aria-label="Move {svc.label} down" title="Move down" disabled={i === watchdogServices.length - 1} onclick={() => moveWatchdogService(i, 1)}><ArrowDown size={11} /></Button>
                    </div>
                    <div class="pinned-row-left">
                      <span class="chip-status-dot" class:active={svc.status === 'active'} class:failed={svc.status === 'failed'}></span>
                      <div class="chip-info">
                        <span class="chip-label">{svc.label}</span>
                        <span class="chip-unit font-mono">{svc.name}</span>
                      </div>
                    </div>
                    <button
                      type="button"
                      class="chip-remove-btn"
                      onclick={() => togglePinService(svc.name)}
                      title="Unpin {svc.name}"
                    >
                      <X size={13} />
                    </button>
                  </div>
                {/each}
              {/if}
            </div>
          </div>

          <!-- Section 2: Quick Presets -->
          <div class="watchdog-section" style="border-top:1px solid var(--color-border); padding-top:12px; margin-top:10px;">
            <span style="font-size:11.5px; font-weight:600; color:var(--color-text-secondary); margin-bottom:6px; display:block;">
              Quick Preset Bundles
            </span>
            <div class="preset-buttons-grid">
              <button
                type="button"
                class="preset-add-card"
                onclick={() => addPresetBundle([
                  { name: 'systemd-journald.service', label: 'Journal Logging' },
                  { name: 'firewalld.service', label: 'Firewall Daemon' },
                  { name: 'sshd.service', label: 'OpenSSH Server' },
                  { name: 'NetworkManager.service', label: 'Network Manager' },
                  { name: 'crond.service', label: 'Cron Scheduler' }
                ])}
              >
                <Plus size={12} />
                <span>Core Daemons</span>
              </button>

              <button
                type="button"
                class="preset-add-card"
                onclick={() => addPresetBundle([
                  { name: 'nginx.service', label: 'NGINX Web Server' },
                  { name: 'caddy.service', label: 'Caddy Server' },
                  { name: 'apache2.service', label: 'Apache HTTP' },
                  { name: 'httpd.service', label: 'HTTPD Daemon' }
                ])}
              >
                <Plus size={12} />
                <span>Web &amp; Proxy</span>
              </button>

              <button
                type="button"
                class="preset-add-card"
                onclick={() => addPresetBundle([
                  { name: 'postgresql.service', label: 'PostgreSQL Database' },
                  { name: 'mariadb.service', label: 'MariaDB Server' },
                  { name: 'mysqld.service', label: 'MySQL Database' },
                  { name: 'redis.service', label: 'Redis In-Memory Cache' }
                ])}
              >
                <Plus size={12} />
                <span>Databases</span>
              </button>

              <button
                type="button"
                class="preset-add-card"
                onclick={() => addPresetBundle([
                  { name: 'docker.service', label: 'Docker Engine' },
                  { name: 'podman.service', label: 'Podman Container Manager' },
                  { name: 'containerd.service', label: 'containerd Runtime' }
                ])}
              >
                <Plus size={12} />
                <span>Containers</span>
              </button>
            </div>
          </div>
        </div>
      </div>

      <div style="margin-top:14px; display:flex; justify-content:flex-end; border-top:1px solid var(--color-border); padding-top:12px;">
        <Button variant="primary" onclick={() => showWatchdogModal = false}>
          Done
        </Button>
      </div>
    </div>
  </div>
{/if}

<style>
  .modal-glass-card.modal-watchdog-card,
  .modal-watchdog-card {
    width: 1060px !important;
    max-width: calc(100vw - 40px) !important;
    height: 680px !important;
    max-height: 90vh !important;
    display: flex !important;
    flex-direction: column !important;
    box-sizing: border-box !important;
    padding: 22px !important;
  }

  .watchdog-modal-body-2col {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: 1.35fr 1fr;
    gap: 22px;
    overflow: hidden;
    padding-top: 6px;
  }

  .watchdog-col-left,
  .watchdog-col-right {
    display: flex;
    flex-direction: column;
    min-height: 0;
    height: 100%;
    overflow: hidden;
  }

  .watchdog-section {
    display: flex;
    flex-direction: column;
  }

  .available-services-list-expanded {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 5px;
    border: 1px solid var(--color-border);
    border-radius: 8px;
    background: var(--color-bg-surface);
    padding: 6px;
    scrollbar-width: thin;
  }

  .avail-unit-row-card {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 7px 10px;
    border-radius: 7px;
    background: var(--color-bg-card);
    border: 1px solid var(--color-border-subtle, var(--color-border));
    transition: all 0.12s ease;
  }
  .avail-unit-row-card:hover {
    border-color: var(--color-accent);
    background: rgba(255, 255, 255, 0.03);
  }
  .avail-unit-row-card.is-pinned-row {
    border-color: rgba(34, 197, 94, 0.35);
    background: rgba(34, 197, 94, 0.04);
  }

  .unit-state-tag {
    font-size: 9.5px;
    font-weight: 700;
    padding: 1px 5px;
    border-radius: 4px;
    background: rgba(255, 255, 255, 0.06);
    color: var(--color-text-muted);
    text-transform: uppercase;
  }
  .unit-state-tag.active {
    background: var(--color-success-muted);
    color: var(--color-success);
  }
  .unit-state-tag.failed {
    background: var(--color-error-muted);
    color: var(--color-error);
  }

  .pinned-services-scroll-panel {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 5px;
    border: 1px solid var(--color-border);
    border-radius: 8px;
    background: var(--color-bg-surface);
    padding: 6px;
    scrollbar-width: thin;
  }

  .pinned-service-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 7px 10px;
    background: var(--color-bg-card);
    border: 1px solid var(--color-border);
    border-radius: 7px;
    cursor: grab;
    transition: transform 0.15s ease, background 0.15s ease, border-color 0.15s ease, opacity 0.15s ease;
    user-select: none;
  }
  .pinned-service-row:hover {
    border-color: var(--color-accent);
    background: rgba(255, 255, 255, 0.03);
  }
  .pinned-service-row:active {
    cursor: grabbing;
  }
  .pinned-service-row.is-dragging {
    opacity: 0.35;
    border-style: dashed;
    border-color: var(--color-accent);
  }
  .pinned-service-row.is-dragover {
    border-color: var(--color-accent);
    background: var(--color-accent-muted, rgba(0, 218, 243, 0.12));
    transform: translateY(-2px);
    box-shadow: 0 4px 12px rgba(0, 0, 0, 0.2);
  }

  :global(.drag-handle) {
    color: var(--color-text-muted);
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 2px;
    background: transparent;
    border: 0;
    border-radius: 4px;
    cursor: pointer;
    opacity: 1;
    transition: opacity 0.15s ease, color 0.15s ease;
    flex-shrink: 0;
  }
  .service-reorder-buttons { display: flex; flex-direction: column; gap: 1px; }
  :global(.drag-handle:disabled) { opacity: 0.35; cursor: not-allowed; }
  .pinned-service-row:hover :global(.drag-handle) {
    opacity: 1;
    color: var(--color-accent);
  }

  .pinned-row-left {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    flex: 1;
  }

  .chip-status-dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--color-text-muted);
    flex-shrink: 0;
  }
  .chip-status-dot.active { background: var(--color-success); box-shadow: 0 0 6px rgba(34, 197, 94, 0.5); }
  .chip-status-dot.failed { background: var(--color-error); box-shadow: 0 0 6px rgba(239, 68, 68, 0.5); }

  .chip-info {
    display: flex;
    flex-direction: column;
    min-width: 0;
    flex: 1;
  }

  .chip-label {
    font-size: 11.5px;
    font-weight: 600;
    color: var(--color-text-primary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .chip-unit {
    font-size: 9.5px;
    color: var(--color-text-muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .chip-remove-btn {
    background: transparent;
    border: none;
    color: var(--color-text-muted);
    cursor: pointer;
    padding: 3px;
    display: flex;
    align-items: center;
    border-radius: 4px;
    transition: all 0.15s ease;
  }
  .chip-remove-btn:hover {
    color: #ffffff;
    background: var(--color-error, #ef4444);
  }

  .preset-buttons-grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 6px;
  }

  .preset-add-card {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 7px 10px;
    border-radius: 7px;
    font-size: 11px;
    font-weight: 600;
    background: var(--color-bg-surface);
    border: 1px solid var(--color-border-subtle, var(--color-border));
    color: var(--color-text-secondary);
    cursor: pointer;
    transition: all 0.15s ease;
  }
  .preset-add-card:hover {
    color: var(--color-accent);
    border-color: var(--color-accent);
    background: var(--color-accent-muted, rgba(0, 218, 243, 0.1));
  }

  .search-input-wrap {
    position: relative;
    margin-bottom: 6px;
  }
  :global(.search-input-wrap .search-icon) {
    position: absolute;
    left: 10px;
    top: 50%;
    transform: translateY(-50%);
    color: var(--color-text-muted);
    pointer-events: none;
  }
  .search-input-wrap .form-input {
    padding-left: 32px;
    width: 100%;
    box-sizing: border-box;
  }

  .form-input {
    background: var(--color-bg-raised);
    border: 1px solid var(--color-border);
    border-radius: 6px;
    padding: 7px 10px;
    font-size: 12px;
    color: var(--color-text-primary);
    font-family: inherit;
    outline: none;
  }
  .form-input:focus {
    border-color: var(--color-accent);
  }

  .avail-unit-meta {
    display: flex;
    flex-direction: column;
    gap: 1px;
    min-width: 0;
    flex: 1;
  }
  .avail-unit-name {
    font-size: 12px;
    font-weight: 600;
    color: var(--color-text-primary);
  }
  .avail-unit-desc {
    font-size: 10.5px;
    color: var(--color-text-muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .pin-toggle-btn {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 4px 10px;
    border-radius: 6px;
    font-size: 11px;
    font-weight: 600;
    background: var(--color-bg-raised);
    border: 1px solid var(--color-border);
    color: var(--color-text-secondary);
    cursor: pointer;
    transition: all 0.12s ease;
    flex-shrink: 0;
  }
  .pin-toggle-btn:hover {
    border-color: var(--color-accent);
    color: var(--color-accent);
  }
  .pin-toggle-btn.pinned {
    background: var(--color-success-muted);
    border-color: var(--color-success);
    color: var(--color-success);
  }

  /* ── Modal Backdrop ── */
  .modal-backdrop {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.65);
    z-index: 99990;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 16px;
  }

  .modal-glass-card {
    background: var(--color-bg-card);
    border: 1px solid var(--color-border);
    border-radius: 14px;
    padding: 20px;
    box-shadow: 0 20px 50px rgba(0, 0, 0, 0.45);
  }

  .close-modal-btn {
    background: transparent;
    border: none;
    color: var(--color-text-muted);
    font-size: 18px;
    cursor: pointer;
    padding: 0 4px;
  }


  .modal-header-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 12px;
    padding-bottom: 8px;
    border-bottom: 1px solid var(--color-border);
  }
</style>
