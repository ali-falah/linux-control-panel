<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { listen, type UnlistenFn } from '@tauri-apps/api/event';
  import { onMount, tick } from 'svelte';
  import {
    AppWindow, Search, RefreshCw, Trash2, Terminal, X,
    Layers, AlertTriangle, CheckCircle, Play, FolderOpen, Copy,
    Info, Package, Smartphone, ImagePlus, History, Eye
  } from '@lucide/svelte';
  import { open as openDialog } from '@tauri-apps/plugin-dialog';
  import Button from '../../components/ui/Button.svelte';
  import Card from '../../components/ui/Card.svelte';
  import PageHeader from '../../components/PageHeader.svelte';
  import SearchBar from '../../components/ui/SearchBar.svelte';
  import FilterChips from '../../components/ui/FilterChips.svelte';
  import Select from '../../components/ui/Select.svelte';
  import Toggle from '../../components/ui/Toggle.svelte';
  import ToggleButton from '../../components/ui/ToggleButton.svelte';
  import Badge from '../../components/ui/Badge.svelte';
  import EmptyState from '../../components/ui/EmptyState.svelte';
  import Table from '../../components/ui/Table.svelte';
  import KebabMenu from '../../components/KebabMenu.svelte';
  import ContextMenu, { type ContextMenuItem } from '../../components/ui/ContextMenu.svelte';
  import { tableFeatures } from '../../actions/tableFeatures';
  import { uiStore } from '../../stores/ui.svelte.ts';
  import { statusStore } from '../../stores/status.svelte.ts';

  let { appIcon, apps, confirmDeleteAppImage, confirmRemoveFlatpak, confirmRemoveRpm, confirmUninstall, copyPackageId, duplicates, filter = $bindable(), filteredApps, filteredDuplicates, formatBytes, formatDate, hiddenCount, isRemovable, launchApp, loadApps, loading, openContextMenu, openDetails, revealFile, setAppImageShortcut, showHidden, sortBy, sortDir, sourceFilter = $bindable(), sourceLabel, sourceVariant, toggleSort }: any = $props();
</script>

  <div class="content">
    {#if sourceFilter === 'Duplicates'}
      {#if duplicates.length === 0}
        <EmptyState
          icon={CheckCircle}
          title="No duplicate applications"
          description="No application is installed as both a native package and a Flatpak."
        />
      {:else if filteredDuplicates.length === 0}
        <EmptyState
          icon={Search}
          title="No duplicates match"
          description={`Nothing matches “${filter}”.`}
          actionLabel="Clear search"
          onAction={() => (filter = '')}
        />
      {:else}
        <div class="duplicate-list">
          {#each filteredDuplicates as duplicate (duplicate.common_name + (duplicate.flatpak?.app_id ?? '') + (duplicate.rpm?.name ?? ''))}
            <Card title={duplicate.common_name}>
              <p class="duplicate-recommendation">{duplicate.recommendation}</p>
              <div class="duplicate-options">
                {#if duplicate.flatpak}
                  <div class="duplicate-option">
                    <div class="duplicate-option-info">
                      <Badge variant="muted">Flatpak</Badge>
                      <span class="mono">{duplicate.flatpak.app_id}</span>
                      <span class="muted-small">v{duplicate.flatpak.version} · {duplicate.flatpak.installation}</span>
                    </div>
                    <Button variant="danger" size="sm" onclick={() => confirmRemoveFlatpak(duplicate.flatpak!)}>
                      <Trash2 size={12} /> Remove
                    </Button>
                  </div>
                {/if}
                {#if duplicate.rpm}
                  <div class="duplicate-option">
                    <div class="duplicate-option-info">
                      <Badge variant="info">Native</Badge>
                      <span class="mono">{duplicate.rpm.name}</span>
                      <span class="muted-small">v{duplicate.rpm.version} · {duplicate.rpm.arch}</span>
                    </div>
                    <Button variant="danger" size="sm" onclick={() => confirmRemoveRpm(duplicate.rpm!)}>
                      <Trash2 size={12} /> Remove
                    </Button>
                  </div>
                {/if}
              </div>
            </Card>
          {/each}
        </div>
      {/if}
    {:else if loading && apps.length === 0}
      <div class="loading-state">
        <RefreshCw size={24} class="animate-spin-slow" />
        <span>Scanning installed applications…</span>
      </div>
    {:else if apps.length === 0}
      <EmptyState
        icon={AppWindow}
        title="No applications found"
        description="The panel could not find any desktop entries in the usual application directories."
        actionLabel="Scan again"
        actionIcon={RefreshCw}
        onAction={loadApps}
      />
    {:else if filteredApps.length === 0}
      <EmptyState
        icon={Search}
        title="No applications match"
        description={`Nothing matches “${filter}” in this source filter.${
          hiddenCount > 0 && !showHidden
            ? ` ${hiddenCount} hidden entr${hiddenCount === 1 ? 'y is' : 'ies are'} not shown.`
            : ''
        }`}
        actionLabel="Clear search and filters"
        onAction={() => {
          filter = '';
          sourceFilter = 'All';
        }}
      />
    {:else}
      <Table
        tableAction={tableFeatures}
        actionParams={{ sortable: false }}
        style="border:none; border-radius:0;"
        aria-label="Installed applications"
      >
        <thead>
          <tr>
            <th aria-sort={sortBy === 'name' ? (sortDir === 'asc' ? 'ascending' : 'descending') : 'none'}>
              <button type="button" class="th-sort-btn" onclick={() => toggleSort('name')}>
                Application
                {#if sortBy === 'name'}<span class="sort-mark">{sortDir === 'asc' ? '↑' : '↓'}</span>{/if}
              </button>
            </th>
            <th aria-sort={sortBy === 'source' ? (sortDir === 'asc' ? 'ascending' : 'descending') : 'none'}>
              <button type="button" class="th-sort-btn" onclick={() => toggleSort('source')}>
                Source
                {#if sortBy === 'source'}<span class="sort-mark">{sortDir === 'asc' ? '↑' : '↓'}</span>{/if}
              </button>
            </th>
            <th>Version</th>
            <th aria-sort={sortBy === 'size' ? (sortDir === 'asc' ? 'ascending' : 'descending') : 'none'}>
              <button type="button" class="th-sort-btn" onclick={() => toggleSort('size')}>
                Size
                {#if sortBy === 'size'}<span class="sort-mark">{sortDir === 'asc' ? '↑' : '↓'}</span>{/if}
              </button>
            </th>
            <th
              aria-sort={sortBy === 'date' ? (sortDir === 'asc' ? 'ascending' : 'descending') : 'none'}
              title="Install time; for Flatpak the time of the last update"
            >
              <button type="button" class="th-sort-btn" onclick={() => toggleSort('date')}>
                Installed
                {#if sortBy === 'date'}<span class="sort-mark">{sortDir === 'asc' ? '↑' : '↓'}</span>{/if}
              </button>
            </th>
            <th class="col-actions"><span class="visually-hidden">Actions</span></th>
          </tr>
        </thead>
        <tbody>
          {#each filteredApps as app (app.file_path)}
            {@const AppIcon = appIcon(app)}
            <!-- svelte-ignore a11y_click_events_have_key_events -->
            <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
            <tr
              tabindex="0"
              class="app-row"
              onclick={() => openDetails(app)}
              oncontextmenu={(event) => openContextMenu(event, app)}
              onkeydown={(event) => {
                if (event.key === 'Enter' || event.key === ' ') {
                  event.preventDefault();
                  openDetails(app);
                }
              }}
            >
              <td class="col-name">
                <span class="row-icon" class:has-image={app.icon}>
                  {#if app.icon}
                    <!-- The visible row title names the app, so the image is decorative. -->
                    <img class="row-icon-image" src={app.icon} alt="" aria-hidden="true" />
                  {:else}
                    <AppIcon size={16} />
                  {/if}
                </span>
                <span class="row-text">
                  <span class="row-title">
                    {app.name}
                    {#if app.hidden}
                      <span class="row-flag" title="Not shown in the application menu (NoDisplay/Hidden)">hidden</span>
                    {:else if !isRemovable(app)}
                      <span class="row-flag" title="System-wide launcher without a package owner">system</span>
                    {/if}
                  </span>
                  <span
                    class="row-subtitle"
                    title={app.source === 'AppImage' ? app.file_path : app.package_id || app.file_path}
                  >
                    {app.source === 'AppImage' ? app.file_path : app.package_id || app.exec}
                  </span>
                </span>
              </td>
              <td><Badge variant={sourceVariant(app.source)}>{sourceLabel(app.source)}</Badge></td>
              <td class="mono-col">{app.version || '—'}</td>
              <td class="mono-col">{formatBytes(app.sizeBytes)}</td>
              <td class="col-date">{formatDate(app.installDate)}</td>
              <!-- The row opens the details panel; the menu must not trigger it. -->
              <!-- svelte-ignore a11y_no_static_element_interactions -->
              <td
                class="col-actions"
                onclick={(event) => event.stopPropagation()}
                onkeydown={(event) => event.stopPropagation()}
              >
                <KebabMenu title={`Actions for ${app.name}`}>
                  <button type="button" class="menu-item" onclick={() => launchApp(app)}>
                    <Play size={14} /> Launch
                  </button>
                  <button type="button" class="menu-item" onclick={() => openDetails(app)}>
                    <Info size={14} /> Inspect details
                  </button>
                  <button type="button" class="menu-item" onclick={() => revealFile(app)}>
                    <FolderOpen size={14} /> Show in file manager
                  </button>
                  <button type="button" class="menu-item" onclick={() => copyPackageId(app)}>
                    <Copy size={14} />
                    {app.source === 'AppImage' ? 'Copy file path' : 'Copy package ID'}
                  </button>
                  <div class="menu-divider"></div>
                  {#if app.source === 'AppImage'}
                    <button
                      type="button"
                      class="menu-item"
                      onclick={() => setAppImageShortcut(app, !app.package_id)}
                    >
                      {#if app.package_id}<X size={14} /> Remove from menu{:else}<ImagePlus size={14} /> Add to applications menu{/if}
                    </button>
                    <button
                      type="button"
                      class="menu-item text-danger"
                      onclick={() => confirmDeleteAppImage(app)}
                    >
                      <Trash2 size={14} /> Delete AppImage…
                    </button>
                  {:else if isRemovable(app)}
                    <button
                      type="button"
                      class="menu-item text-danger"
                      onclick={() => confirmUninstall(app)}
                    >
                      <Trash2 size={14} /> Uninstall application…
                    </button>
                  {:else}
                    <button type="button" class="menu-item" disabled>
                      <AlertTriangle size={14} /> System-wide launcher
                    </button>
                  {/if}
                </KebabMenu>
              </td>
            </tr>
          {/each}
        </tbody>
      </Table>
    {/if}
  </div>

<style>

.content {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }
.loading-state {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 12px;
    height: 240px;
    color: var(--color-text-muted);
    font-size: 13px;
  }
.th-sort-btn {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    width: 100%;
    padding: 0;
    border: none;
    background: transparent;
    color: inherit;
    font: inherit;
    text-align: inherit;
    cursor: pointer;
  }
.th-sort-btn:hover {
    color: var(--color-text-primary);
  }
.sort-mark {
    color: var(--color-accent);
    font-size: 11px;
  }
.col-name {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 220px;
  }
.row-icon {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 30px;
    height: 30px;
    flex-shrink: 0;
    border-radius: 8px;
    background: var(--color-module-icon-bg, var(--color-bg-raised));
    border: 1px solid var(--color-module-icon-border, var(--color-border));
    color: var(--color-accent);
  }
.row-icon-image {
    width: 26px;
    height: 26px;
    object-fit: contain;
  }
.row-text {
    display: flex;
    flex-direction: column;
    min-width: 0;
    gap: 1px;
  }
.row-title {
    font-weight: 600;
    color: var(--color-text-primary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
.row-flag {
    margin-left: 6px;
    padding: 1px 5px;
    border-radius: 4px;
    font-size: 9.5px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: var(--color-text-muted);
    background: var(--color-bg-raised);
    border: 1px solid var(--color-border);
    vertical-align: middle;
  }
.row-subtitle {
    font-family: var(--font-mono);
    font-size: 10.5px;
    color: var(--color-text-muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 360px;
  }
:global(.app-row) {
    cursor: pointer;
  }
:global(.app-row:focus-visible) {
    outline: 2px solid var(--color-accent);
    outline-offset: -2px;
  }
.col-date {
    white-space: nowrap;
    color: var(--color-text-secondary);
  }
.col-actions {
    width: 48px;
    text-align: right;
  }
.menu-divider {
    height: 1px;
    margin: 4px 2px;
    background: var(--color-border);
  }
.visually-hidden {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
.mono-col {
    font-family: var(--font-mono);
    font-size: 11.5px;
    color: var(--color-text-secondary);
    white-space: nowrap;
  }
.duplicate-list {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding-bottom: 8px;
  }
.duplicate-recommendation {
    margin: 0 0 10px;
    font-size: 12px;
    color: var(--color-text-muted);
  }
.duplicate-options {
    display: flex;
    gap: 12px;
    flex-wrap: wrap;
  }
.duplicate-option {
    flex: 1;
    min-width: 260px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 10px 12px;
    border: 1px solid var(--color-border);
    border-radius: 8px;
    background: var(--color-bg-raised);
  }
.duplicate-option-info {
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 0;
  }
.muted-small {
    font-size: 11px;
    color: var(--color-text-muted);
  }
.mono {
    font-family: var(--font-mono);
    font-size: 11.5px;
    word-break: break-all;
  }
@keyframes fade-in {
    from { opacity: 0; }
    to { opacity: 1; }
  }
@keyframes slide-in {
    from { transform: translateX(100%); }
    to { transform: translateX(0); }
  }
@keyframes drawer-in {
    from { opacity: 0; transform: translateY(12px); }
    to { opacity: 1; transform: translateY(0); }
  }

:global(.row-icon.has-image) { background: transparent; border-color: transparent; padding: 0; overflow: hidden; }
</style>
