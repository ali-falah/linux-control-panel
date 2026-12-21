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

  let { PERMISSIONS, activeDetailTab = $bindable(), appDetails, appIcon, appimageShortcutEnabled, chooseAppImageIcon, closeDetails, confirmDeleteAppImage, confirmUninstall, deletingAppImage, dependencies, dependencyGroups, flatpakPermissions, flatpakPermissionsOwner, formatBytes, formatDate, isRemovable, isUninstalling, launchApp, loading, loadingDependencies, loadingDetails, loadingPermissions, readAppImageIcon, readingIcon, registeringShortcut, revealFile, selectedAppForDetails, setAppImageShortcut, showMoreFiles = $bindable(), sourceLabel, sourceVariant, toggleFlatpakPermission }: any = $props();
</script>

<!-- Side panel -->
{#if selectedAppForDetails}
  {@const PanelIcon = appIcon(selectedAppForDetails)}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="panel-backdrop" onclick={closeDetails}></div>
  <aside class="side-panel" aria-label={`${selectedAppForDetails.name} details`}>
    <header class="panel-header">
      <div class="panel-heading">
        <span class="panel-app-icon" class:has-image={selectedAppForDetails.icon}>
          {#if selectedAppForDetails.icon}
            <img src={selectedAppForDetails.icon} alt="" aria-hidden="true" />
          {:else}
            <PanelIcon size={16} />
          {/if}
        </span>
        <span class="panel-title" title={selectedAppForDetails.name}>{selectedAppForDetails.name}</span>
        <Badge variant={sourceVariant(selectedAppForDetails.source)}>{sourceLabel(selectedAppForDetails.source)}</Badge>
      </div>
      <button type="button" class="panel-close-btn" onclick={closeDetails} aria-label="Close details">
        <X size={18} />
      </button>
    </header>

    <div class="panel-tabs">
      <button
        type="button"
        class="panel-tab-btn"
        class:active={activeDetailTab === 'details'}
        onclick={() => (activeDetailTab = 'details')}
      >
        Details
      </button>
      {#if selectedAppForDetails.source === 'Flatpak'}
        <button
          type="button"
          class="panel-tab-btn"
          class:active={activeDetailTab === 'permissions'}
          onclick={() => (activeDetailTab = 'permissions')}
        >
          Permissions
        </button>
      {/if}
      {#if selectedAppForDetails.source === 'RPM' || selectedAppForDetails.source === 'Flatpak'}
        <button
          type="button"
          class="panel-tab-btn"
          class:active={activeDetailTab === 'dependencies'}
          onclick={() => (activeDetailTab = 'dependencies')}
        >
          Dependencies
        </button>
      {/if}
    </div>

    <div class="panel-content">
      {#if selectedAppForDetails.hidden}
        <p class="panel-note">
          This entry is marked <code>NoDisplay</code>/<code>Hidden</code>: it does not appear in the
          application menu, but the package is installed.
        </p>
      {/if}
      {#if activeDetailTab === 'details'}
        <div class="detail-grid">
          <div class="detail-item">
            <span class="detail-label">{selectedAppForDetails.source === 'AppImage' ? 'File' : 'Package ID'}</span>
            <span class="detail-value mono break">
              {selectedAppForDetails.source === 'AppImage'
                ? selectedAppForDetails.file_path
                : selectedAppForDetails.package_id || selectedAppForDetails.file_path}
            </span>
          </div>
          <div class="detail-item">
            <span class="detail-label">Version</span>
            <span class="detail-value">{appDetails?.version || selectedAppForDetails.version || '—'}</span>
          </div>
          <div class="detail-item">
            <span class="detail-label">Disk size</span>
            <span class="detail-value">{formatBytes(selectedAppForDetails.sizeBytes)}</span>
          </div>
          <div class="detail-item">
            <span class="detail-label">Installed</span>
            <span class="detail-value">{formatDate(selectedAppForDetails.installDate)}</span>
          </div>
        </div>

        {#if selectedAppForDetails.source === 'AppImage'}
          <section class="panel-section appimage-card">
            <h3 class="section-title">AppImage</h3>
            <p class="section-hint">
              AppImages are single files. Adding one to the applications menu makes it searchable in
              the GNOME app grid; deleting it removes the file from disk. The icon comes from an
              existing launcher, a cached copy, or the AppImage itself — reading it from the file runs
              it once. If none is found, the generic icon is used and you can pick one here.
            </p>
            <div class="switch-row">
              <div>
                <span class="switch-label">Applications menu entry</span>
                <span class="switch-hint">{appimageShortcutEnabled ? 'Visible in the app grid' : 'Not in the app grid'}</span>
              </div>
              <Toggle
                checked={appimageShortcutEnabled}
                disabled={registeringShortcut || readingIcon || deletingAppImage}
                onchange={(checked: boolean) =>
                  setAppImageShortcut(selectedAppForDetails!, checked)}
              />
            </div>
            <div class="button-grid">
              <Button variant="outline" size="sm" onclick={() => launchApp(selectedAppForDetails!)}>
                <Play size={13} /> Launch
              </Button>
              <Button variant="outline" size="sm" onclick={() => revealFile(selectedAppForDetails!)}>
                <FolderOpen size={13} /> Show file
              </Button>
              <Button
                variant="outline"
                size="sm"
                disabled={registeringShortcut || readingIcon}
                onclick={() => chooseAppImageIcon(selectedAppForDetails!)}
              >
                <ImagePlus size={13} /> Choose icon…
              </Button>
              <Button
                variant="outline"
                size="sm"
                disabled={readingIcon || registeringShortcut}
                title="Run the AppImage once to read its icon"
                onclick={() => readAppImageIcon(selectedAppForDetails!)}
              >
                <RefreshCw size={13} /> {selectedAppForDetails.icon ? 'Refresh icon' : 'Read icon'}
              </Button>
              <Button
                variant="danger"
                size="sm"
                disabled={deletingAppImage || readingIcon || isUninstalling}
                onclick={() => confirmDeleteAppImage(selectedAppForDetails!)}
              >
                <Trash2 size={13} /> Delete AppImage…
              </Button>
            </div>
          </section>
        {/if}

        {#if loadingDetails}
          <div class="loading-inline"><RefreshCw size={20} class="animate-spin-slow" /></div>
        {:else if appDetails && selectedAppForDetails.source !== 'AppImage'}
          <section class="panel-section">
            <h3 class="section-title">Description</h3>
            <p class="detail-description">{appDetails.description || 'No description available.'}</p>
          </section>

          {#if appDetails.files?.length}
            <section class="panel-section">
              <h3 class="section-title">Owned files <span class="count">{appDetails.files.length}</span></h3>
              <div class="code-list">
                {#each (showMoreFiles ? appDetails.files : appDetails.files.slice(0, 25)) as file (file)}
                  <div class="code-line">{file}</div>
                {/each}
              </div>
              {#if appDetails.files.length > 25}
                <Button variant="ghost" size="sm" style="width:100%; justify-content:center;" onclick={() => (showMoreFiles = !showMoreFiles)}>
                  {showMoreFiles ? 'Show less' : `Show all ${appDetails.files.length} files`}
                </Button>
              {/if}
            </section>
          {/if}
        {/if}
      {:else if activeDetailTab === 'permissions'}
        {#if loadingPermissions}
          <div class="loading-inline"><RefreshCw size={20} class="animate-spin-slow" /></div>
        {:else if flatpakPermissions && flatpakPermissionsOwner === selectedAppForDetails?.package_id}
          <p class="section-hint">
            Sandbox overrides are saved for your user only. Changing one here changes what the
            application can reach.
          </p>
          <div class="permission-list">
            {#each PERMISSIONS as permission (permission.key)}
              <div class="permission-row">
                <div>
                  <span class="switch-label">{permission.label}</span>
                  <span class="switch-hint">{permission.hint}</span>
                </div>
                <Toggle
                  checked={flatpakPermissions[permission.key]}
                  onchange={(checked: boolean) =>
                    toggleFlatpakPermission(permission.key, checked)}
                />
              </div>
            {/each}
          </div>
        {:else}
          <p class="section-hint">No permission data is available for this application.</p>
        {/if}
      {:else if activeDetailTab === 'dependencies'}
        {#if loadingDependencies}
          <div class="loading-inline"><RefreshCw size={20} class="animate-spin-slow" /></div>
        {:else if dependencies.length === 0}
          <p class="section-hint">No dependencies were reported for this application.</p>
        {:else}
          {#if dependencyGroups.packages.length > 0}
            <section class="panel-section">
              <h3 class="section-title">Packages <span class="count">{dependencyGroups.packages.length}</span></h3>
              <div class="code-list">
                {#each dependencyGroups.packages as dependency (dependency)}
                  <div class="code-line">{dependency}</div>
                {/each}
              </div>
            </section>
          {/if}
          {#if dependencyGroups.system.length > 0}
            <section class="panel-section">
              <h3 class="section-title">System libraries <span class="count">{dependencyGroups.system.length}</span></h3>
              <div class="code-list">
                {#each dependencyGroups.system as dependency (dependency)}
                  <div class="code-line">{dependency}</div>
                {/each}
              </div>
            </section>
          {/if}
        {/if}
      {/if}
    </div>

    <footer class="panel-footer">
      {#if selectedAppForDetails.source === 'AppImage'}
        <Button
          variant="danger"
          style="width:100%; justify-content:center;"
          disabled={deletingAppImage || isUninstalling}
          onclick={() => confirmDeleteAppImage(selectedAppForDetails!)}
        >
          <Trash2 size={15} /> Delete AppImage
        </Button>
      {:else if !isRemovable(selectedAppForDetails)}
        <p class="footer-hint">
          This launcher is installed system-wide and no package owns it. Removing it needs an
          administrator.
        </p>
      {:else}
        <Button
          variant="danger"
          style="width:100%; justify-content:center;"
          disabled={isUninstalling || !selectedAppForDetails.package_id}
          onclick={() => confirmUninstall(selectedAppForDetails!)}
        >
          <Trash2 size={15} /> Uninstall application
        </Button>
      {/if}
    </footer>
  </aside>
{/if}

<style>

.loading-inline {
    display: flex;
    justify-content: center;
    padding: 32px 0;
    color: var(--color-text-muted);
  }
.panel-app-icon {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 26px;
    height: 26px;
    flex-shrink: 0;
    border-radius: 6px;
    background: var(--color-module-icon-bg, var(--color-bg-raised));
    border: 1px solid var(--color-module-icon-border, var(--color-border));
    color: var(--color-accent);
  }
.panel-app-icon img {
    width: 22px;
    height: 22px;
    object-fit: contain;
  }
.panel-note {
    margin: 0 0 16px;
    padding: 9px 12px;
    border: 1px solid rgba(245, 158, 11, 0.25);
    border-radius: 8px;
    background: rgba(245, 158, 11, 0.06);
    font-size: 11.5px;
    line-height: 1.5;
    color: var(--color-text-secondary);
  }
.panel-note code {
    font-family: var(--font-mono);
    font-size: 10.5px;
    color: var(--color-text-primary);
  }
.footer-hint {
    margin: 0;
    font-size: 11.5px;
    line-height: 1.45;
    color: var(--color-text-muted);
    text-align: center;
  }
.mono {
    font-family: var(--font-mono);
    font-size: 11.5px;
    word-break: break-all;
  }
.panel-backdrop {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.45);
    z-index: 9998;
    animation: fade-in 0.18s ease-out both;
  }
.side-panel {
    position: fixed;
    top: 0;
    right: 0;
    bottom: 0;
    width: 460px;
    max-width: 92vw;
    background: var(--color-bg-card);
    border-left: 1px solid var(--color-border);
    z-index: 9999;
    display: flex;
    flex-direction: column;
    box-shadow: -12px 0 36px rgba(0, 0, 0, 0.4);
    animation: slide-in 0.22s cubic-bezier(0.16, 1, 0.3, 1) both;
  }
.panel-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 14px 18px;
    border-bottom: 1px solid var(--color-border);
    background: var(--color-bg-raised);
  }
.panel-heading {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }
.panel-title {
    font-size: 15px;
    font-weight: 700;
    color: var(--color-text-primary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
.panel-close-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    padding: 4px;
    border: none;
    border-radius: 5px;
    background: transparent;
    color: var(--color-text-muted);
    cursor: pointer;
  }
.panel-close-btn:hover {
    color: var(--color-text-primary);
    background: var(--color-bg-hover, rgba(255, 255, 255, 0.06));
  }
.panel-tabs {
    display: flex;
    padding: 0 14px;
    border-bottom: 1px solid var(--color-border);
    background: var(--color-bg-card);
  }
.panel-tab-btn {
    padding: 11px 12px;
    border: none;
    border-bottom: 2px solid transparent;
    background: transparent;
    color: var(--color-text-muted);
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
  }
.panel-tab-btn:hover {
    color: var(--color-text-primary);
  }
.panel-tab-btn.active {
    color: var(--color-accent);
    border-bottom-color: var(--color-accent);
  }
.panel-content {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 18px;
  }
.panel-footer {
    padding: 12px 18px;
    border-top: 1px solid var(--color-border);
    background: var(--color-bg-raised);
  }
.detail-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 14px;
    margin-bottom: 18px;
  }
.detail-item {
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 0;
  }
.detail-item:first-child {
    grid-column: 1 / -1;
  }
.detail-label {
    font-size: 10px;
    font-weight: 700;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--color-text-muted);
  }
.detail-value {
    font-size: 12.5px;
    color: var(--color-text-primary);
  }
.break {
    word-break: break-all;
  }
.panel-section {
    margin-bottom: 18px;
  }
.section-title {
    display: flex;
    align-items: center;
    gap: 6px;
    margin: 0 0 8px;
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--color-text-muted);
  }
.count {
    font-family: var(--font-mono);
    font-size: 10px;
    padding: 1px 6px;
    border-radius: 999px;
    background: var(--color-bg-raised);
    color: var(--color-text-muted);
  }
.section-hint {
    margin: 0 0 12px;
    font-size: 12px;
    line-height: 1.5;
    color: var(--color-text-muted);
  }
.detail-description {
    margin: 0;
    font-size: 12.5px;
    line-height: 1.55;
    color: var(--color-text-secondary);
    white-space: pre-wrap;
    word-break: break-word;
  }
.code-list {
    border: 1px solid var(--color-border);
    border-radius: 8px;
    background: var(--color-bg-surface);
    max-height: 240px;
    overflow-y: auto;
    padding: 6px 0;
  }
.code-line {
    padding: 3px 12px;
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--color-text-secondary);
    word-break: break-all;
  }
.code-line:hover {
    background: rgba(255, 255, 255, 0.03);
    color: var(--color-text-primary);
  }
.appimage-card {
    padding: 14px;
    border: 1px solid var(--color-border);
    border-radius: 10px;
    background: var(--color-bg-raised);
  }
.switch-row,
  .permission-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    padding: 10px 0;
  }
.switch-row {
    border-top: 1px solid var(--color-border);
    border-bottom: 1px solid var(--color-border);
    margin-bottom: 12px;
  }
.switch-label {
    display: block;
    font-size: 12.5px;
    font-weight: 600;
    color: var(--color-text-primary);
  }
.switch-hint {
    display: block;
    margin-top: 2px;
    font-size: 11px;
    color: var(--color-text-muted);
  }
.permission-list :global(.permission-row + .permission-row) {
    border-top: 1px solid var(--color-border);
  }
.button-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 8px;
  }
:global(html.light-mode) .code-list {
    background: #f1f5f9;
  }
:global(html.light-mode) .code-line {
    color: #334155;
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

:global(.panel-app-icon.has-image) { background: transparent; border-color: transparent; padding: 0; overflow: hidden; }

:global(html.light-mode) .side-panel { background: #ffffff; }
:global(html.light-mode) .panel-header, :global(html.light-mode) .panel-footer { background: #f8fafc; }
</style>
