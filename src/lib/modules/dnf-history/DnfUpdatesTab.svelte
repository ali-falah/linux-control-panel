<script lang="ts">
  import SearchBar from '../../components/ui/SearchBar.svelte';
  import FilterChips from '../../components/ui/FilterChips.svelte';
  import { tableFeatures } from '../../actions/tableFeatures';
  import Button from '../../components/ui/Button.svelte';
  import SideDrawer from '../../components/SideDrawer.svelte';
  import EmptyState from '../../components/ui/EmptyState.svelte';
  import Badge from '../../components/ui/Badge.svelte';
  import Table from '../../components/ui/Table.svelte';
  import CodeEditor from '../../components/CodeEditor.svelte';
  import PageHeader from '../../components/PageHeader.svelte';
  import KebabMenu from '../../components/KebabMenu.svelte';
  import DnfDryRunModal from '../../components/DnfDryRunModal.svelte';

  import { tick, onDestroy } from 'svelte';
  import { SvelteSet } from 'svelte/reactivity';
  import { invoke } from '@tauri-apps/api/core';
  import { listen, type UnlistenFn } from '@tauri-apps/api/event';
  import { History, RefreshCw, Undo2, Calendar, Package, Search } from '@lucide/svelte';
  import { Trash2, Info, ListTree, CheckCircle, Database, XCircle } from '@lucide/svelte';
  import { AlertTriangle, Lock, Ban, Sparkles, ShieldAlert, Copy, Terminal, WrapText, ChevronDown } from '@lucide/svelte';
  import Select from '../../components/ui/Select.svelte';
  import DatePicker from '../../components/ui/DatePicker.svelte';
  import ContextMenu, { type ContextMenuItem } from '../../components/ui/ContextMenu.svelte';
  import { highlightSegments } from '../../utils/highlight.ts';
  import { uiStore } from '../../stores/ui.svelte.ts';
  import { statusStore } from '../../stores/status.svelte.ts';
  import { dnfStore } from '../../stores/dnfStore.svelte.ts';
  import { aiStore } from '../../stores/aiStore.svelte.ts';

  let { UPDATE_PAGE_SIZE, activeTab = $bindable(), archFilter = $bindable(), archList, checkUpdates, copiedUpgradeLog, copyUpgradeLog, handleUpgradeTerminalScroll, hiddenUpdateCount, history, jumpUpgradeTerminalToLatest, loadHistory, loadingUpdates, lockInfo, repoCounts, repoFilter = $bindable(), securityOnly = $bindable(), securityUpdateCount, selectAllUpdates, selectedUpdates, showFailedOnly = $bindable(), terminalLines, toggleSelectAll, toggleUpdateSelection, updateKey, updateSearch = $bindable(), updateTooltip, updates, upgradeLogLineCount, upgradeLogText, upgradeTerminalPinned, upgradeTerminalRef = $bindable(), visibleUpdateCount = $bindable(), visibleUpdates }: any = $props();
</script>

    <!-- Search, repository, architecture and security filter -->
    <div class="update-filters">
      <SearchBar
        bind:value={updateSearch}
        placeholder="Filter by package, version or repository…"
      />

      <Select bind:value={archFilter} size="sm" aria-label="Filter by architecture">
        <option value="all">All architectures</option>
        {#each archList as arch}
          <option value={arch}>{arch}</option>
        {/each}
      </Select>

      <button
        type="button"
        class="filter-toggle"
        class:active={securityOnly}
        onclick={() => (securityOnly = !securityOnly)}
        title="Show only updates that are covered by a security advisory"
      >
        <ShieldAlert size={13} />
        Security only
        {#if securityUpdateCount > 0}
          <span class="filter-count">{securityUpdateCount}</span>
        {/if}
      </button>

      <FilterChips
        options={[
          { id: 'all', label: 'All', count: updates.length },
          ...repoCounts.map(([repo, count]: [any, any]) => ({ id: repo, label: repo, count })),
        ]}
        bind:value={repoFilter}
        label="Filter updates by repository"
      />
    </div>

    <div class="card" style="display:flex; flex-direction:column; padding: 0; flex: 1; min-height: 0;">

      <!-- External Lock Warning Banner -->
      {#if dnfStore.lockInfo?.locked && !dnfStore.isUpgrading}
        <div style="padding: 12px 16px; background: rgba(245, 158, 11, 0.15); border-bottom: 1px solid rgba(245, 158, 11, 0.3); display:flex; align-items:center; justify-content:space-between;">
          <div style="display:flex; align-items:center; gap:8px; color:var(--color-warning); font-size:13px; font-weight:600;">
            <Lock size={15} />
            <span>DNF is locked by process '{dnfStore.lockInfo.process_name || 'unknown'}' (PID {dnfStore.lockInfo.pid}). Another transaction is in progress.</span>
          </div>
          <Button variant="outline" size="sm" onclick={() => activeTab = 'maintenance'}>
            Go to Maintenance
          </Button>
        </div>
      {/if}

      {#if dnfStore.isUpgrading || dnfStore.upgradeFinished}
        <!-- Terminal view (non-scrollable during upgrade) -->
        <div style="padding: 16px; display:flex; flex-direction:column; gap:12px; flex:1; min-height:0;">
          <div style="display:flex; align-items:center; justify-content:space-between; gap:12px;">
            <h3 style="margin:0; font-size:15px; font-weight:600; display:flex; align-items:center; gap:8px;">
              {#if dnfStore.isUpgrading}
                <RefreshCw size={15} class="animate-spin-slow" style="color:var(--color-accent)" />
                Upgrading Packages…
              {:else if dnfStore.upgradeNoChanges}
                <AlertTriangle size={15} style="color:var(--color-warning)" />
                No changes applied
              {:else if dnfStore.upgradeSuccess}
                <CheckCircle size={15} style="color:var(--color-success)" />
                Upgrade Complete
              {:else}
                <XCircle size={15} style="color:var(--color-error)" />
                Upgrade Failed
              {/if}
            </h3>
            <div style="display:flex; align-items:center; gap:8px;">
              {#if dnfStore.isUpgrading}
                <Button
                  variant="outline"
                  size="sm"
                  onclick={() => dnfStore.cancelUpgrade()}
                  title="Closing the view does not stop dnf; this asks the process to terminate, which may not reach it through the privilege layer."
                >
                  <Ban size={13} /> Stop watching
                </Button>
              {:else}
                {#if uiStore.advancedFeatures && aiStore.enabled}
                  <Button variant="outline" size="sm" onclick={() => aiStore.explainDnfConflict(terminalLines)} title="Analyze upgrade errors with AI">
                    <Sparkles size={13} style="color:var(--color-accent);" /> AI Explain Conflict
                  </Button>
                {/if}
                <Button
                  variant="outline"
                  size="sm"
                  onclick={() => { dnfStore.resetUpgradeView(); activeTab = 'history'; loadHistory(); }}
                >
                  <History size={13} /> View in History
                </Button>
                <Button variant="outline" size="sm" onclick={() => { dnfStore.resetUpgradeView(); checkUpdates(); }}>
                  Back to Package List
                </Button>
              {/if}
            </div>
          </div>

          <!-- Hang warning banner -->
          {#if dnfStore.hangWarning}
            <div class="hang-warning">
              <AlertTriangle size={14} />
              <span>No output for 60+ seconds — the upgrade may be downloading large packages or waiting on a slow mirror. You can stop watching or wait.</span>
            </div>
          {/if}

          <!-- A zero-package transaction is not a success: explain why instead
               of showing an all-zero summary grid. -->
          {#if dnfStore.upgradeFinished && dnfStore.upgradeNoChanges}
            <div class="noop-hint">
              <AlertTriangle size={14} />
              <span>
                dnf had no transaction to run, so nothing was changed. The update list is built
                from your own metadata cache, while the transaction runs as root, whose cache may
                still be older. Refresh the metadata in Maintenance, then check again.
              </span>
            </div>
          {/if}

          <!-- Summary of the finished transaction -->
          {#if dnfStore.upgradeSummary && !dnfStore.upgradeNoChanges}
            <div class="upgrade-summary">
              <div class="summary-item">
                <span class="summary-value">{dnfStore.upgradeSummary.applied}</span>
                <span class="summary-label">packages changed</span>
              </div>
              <div class="summary-item">
                <span class="summary-value">{dnfStore.upgradeSummary.upgrading}</span>
                <span class="summary-label">upgraded</span>
              </div>
              <div class="summary-item">
                <span class="summary-value">{dnfStore.upgradeSummary.skipped}</span>
                <span class="summary-label">skipped</span>
              </div>
              <div class="summary-item" class:has-errors={dnfStore.upgradeSummary.errors.length > 0}>
                <span class="summary-value">{dnfStore.upgradeSummary.errors.length}</span>
                <span class="summary-label">errors</span>
              </div>
              <div class="summary-spacer"></div>
              {#if dnfStore.upgradeSummary.errors.length > 0}
                <button
                  type="button"
                  class="summary-filter"
                  class:active={showFailedOnly}
                  onclick={() => (showFailedOnly = !showFailedOnly)}
                >
                  {showFailedOnly ? 'Show full log' : `Show failed only (${dnfStore.upgradeSummary.errors.length})`}
                </button>
              {/if}
            </div>
          {/if}

          <!-- Live output while dnf runs. Once finished, the full log below
               replaces it so the same output is never shown twice. -->
          {#if dnfStore.isUpgrading}
            <div class="upgrade-terminal-wrap">
              <div class="upgrade-terminal-head">
                <span>Live output</span>
                <span class="upgrade-terminal-hint">Full output · follows the newest line</span>
              </div>
              <div
                class="upgrade-terminal"
                bind:this={upgradeTerminalRef}
                onscroll={handleUpgradeTerminalScroll}
              >
                {dnfStore.upgradeOutput}
              </div>
              {#if !upgradeTerminalPinned}
                <button
                  type="button"
                  class="upgrade-terminal-jump"
                  onclick={jumpUpgradeTerminalToLatest}
                  title="Scroll to the newest output"
                >
                  <ChevronDown size={13} />
                  <span>Jump to latest</span>
                </button>
              {/if}
            </div>
          {/if}

          <!-- Post-upgrade: the full, scrollable log is the only output view. -->
          {#if dnfStore.upgradeFinished}
            <div class="upgrade-log-surface">
              <div class="upgrade-log-toolbar">
                <div class="upgrade-log-heading">
                  <span class="upgrade-log-title">Upgrade Log · Latest Lines</span>
                  <span class="upgrade-log-count">
                    {upgradeLogLineCount.toLocaleString()} line{upgradeLogLineCount === 1 ? '' : 's'}
                    {#if showFailedOnly && (dnfStore.upgradeSummary?.errors.length ?? 0) > 0}
                      · failed only
                    {/if}
                  </span>
                  <span class="upgrade-terminal-hint">Full transaction · DNF log / journal</span>
                </div>
                <Button
                  variant="outline"
                  size="sm"
                  onclick={copyUpgradeLog}
                  disabled={upgradeLogLineCount === 0}
                  title="Copy the visible log lines to the clipboard"
                >
                  <Copy size={12} />
                  <span>{copiedUpgradeLog ? 'Copied' : 'Copy log'}</span>
                </Button>
              </div>
              <div class="dnf-log-raw">
                <CodeEditor value={upgradeLogText} readonly={true} height="100%" />
              </div>
            </div>
          {/if}
        </div>

      {:else}
        <!-- Package list view -->
        <div style="flex: 1; min-height: 0; display: flex; flex-direction: column; overflow: hidden;">
          {#if loadingUpdates && updates.length === 0}
            <div style="padding:48px 32px; display:flex; flex-direction:column; align-items:center; gap:16px; color:var(--color-text-muted);">
              <RefreshCw size={24} class="animate-spin-slow" />
              <span>Checking for updates...</span>
            </div>
          {:else if updates.length === 0}
            <div class="empty-state" style="padding: 64px 32px;">
              <CheckCircle size={32} class="empty-state-icon" style="color:var(--color-success)" />
              <span style="font-size:16px; font-weight:600;">System is up to date</span>
            </div>
          {:else}
            <Table tableAction={tableFeatures} style="border:none; border-radius:0;">
              <thead>
                <tr>
                  <th style="width:40px; text-align:center;">
                    <input type="checkbox" checked={selectAllUpdates} onchange={toggleSelectAll} />
                  </th>
                  <th>Package</th>
                  <th>Version</th>
                  <th>Size</th>
                  <th>Arch</th>
                  <th>Repository</th>
                </tr>
              </thead>
              <tbody>
                {#each visibleUpdates as pkg}
                  <tr onclick={() => toggleUpdateSelection(updateKey(pkg))} style="cursor:pointer;" class:row-selected={selectedUpdates.has(updateKey(pkg))}>
                    <td style="text-align:center;" onclick={(e) => e.stopPropagation()}>
                      <input
                        type="checkbox"
                        checked={selectedUpdates.has(updateKey(pkg))}
                        onchange={() => toggleUpdateSelection(updateKey(pkg))}
                      />
                    </td>
                    <td style="font-weight:500;">
                      <span title={updateTooltip(pkg)}>{pkg.package}</span>
                      {#if dnfStore.advisoriesFor(pkg.package, pkg.arch, pkg.version).length > 0}
                        {@const advisory = dnfStore.advisoriesFor(pkg.package, pkg.arch, pkg.version)[0]}
                        {@const advisoryLabel = advisory.kind === 'security'
                          ? 'Security'
                          : advisory.kind === 'bugfix'
                            ? 'Bugfix'
                            : advisory.kind === 'enhancement'
                              ? 'Enhancement'
                              : ''}
                        {#if advisoryLabel}
                          <span
                            class="badge {advisory.kind === 'security' ? 'badge-error' : 'badge-muted'}"
                            title={`${advisory.id}${advisory.severity ? ` (${advisory.severity})` : ''}`}
                          >
                            <ShieldAlert size={10} />
                            {advisoryLabel}
                          </span>
                        {/if}
                      {/if}
                    </td>
                    <td style="font-family:var(--font-mono); font-size:12px; white-space:nowrap;">{pkg.version}</td>
                    <td style="font-size:12px; font-weight:500; white-space:nowrap;">{pkg.size}</td>
                    <td style="color:var(--color-text-secondary);">{pkg.arch}</td>
                    <td><span class="badge badge-muted">{pkg.repo}</span></td>
                  </tr>
                {/each}
                {#if hiddenUpdateCount > 0}
                  <tr>
                    <td colspan="6" style="text-align:center; padding: 12px;">
                      <Button variant="outline" size="sm" onclick={() => visibleUpdateCount += UPDATE_PAGE_SIZE}>
                        Show {Math.min(hiddenUpdateCount, UPDATE_PAGE_SIZE)} more ({hiddenUpdateCount} hidden)
                      </Button>
                    </td>
                  </tr>
                {/if}
              </tbody>
            </Table>
          {/if}
        </div>
      {/if}
    </div>

  <!-- ── History Tab ────────────────────────────────────────────────────────── -->

<style>

.update-filters {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
    padding: 8px 0 10px;
    flex-shrink: 0;
  }
.update-filters :global(.ui-select-container) {
    width: 170px;
    flex: 0 0 auto;
  }
.update-filters :global(.search-bar-container) {
    flex: 0 1 260px;
    min-width: 170px;
  }
.filter-toggle {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    height: 30px;
    padding: 0 10px;
    border-radius: 6px;
    border: 1px solid var(--color-border);
    background: var(--color-bg-input, rgba(255, 255, 255, 0.03));
    color: var(--color-text-secondary);
    font-size: 12px;
    font-weight: 500;
    cursor: pointer;
    transition: all 0.15s ease;
  }
.filter-toggle:hover {
    color: var(--color-text-primary);
    border-color: var(--color-accent);
  }
.filter-toggle.active {
    color: var(--color-accent);
    border-color: var(--color-accent);
    background: color-mix(in srgb, var(--color-accent) 12%, transparent);
  }
.filter-count {
    font-family: var(--font-mono);
    font-size: 10.5px;
    padding: 0 5px;
    border-radius: 999px;
    background: color-mix(in srgb, var(--color-accent) 18%, transparent);
  }
.upgrade-summary {
    display: flex;
    align-items: center;
    gap: 18px;
    padding: 10px 14px;
    border: 1px solid var(--color-border);
    border-radius: 8px;
    background: var(--color-bg-card);
    flex-shrink: 0;
  }
.summary-item {
    display: flex;
    flex-direction: column;
    gap: 1px;
  }
.summary-value {
    font-family: var(--font-mono);
    font-size: 15px;
    font-weight: 700;
    color: var(--color-text-primary);
  }
.summary-item.has-errors .summary-value {
    color: var(--color-error);
  }
.summary-label {
    font-size: 10.5px;
    color: var(--color-text-muted);
    text-transform: uppercase;
    letter-spacing: 0.05em;
  }
.summary-spacer {
    flex: 1;
  }
.summary-filter {
    height: 28px;
    padding: 0 10px;
    border-radius: 6px;
    border: 1px solid var(--color-border);
    background: transparent;
    color: var(--color-text-secondary);
    font-size: 11.5px;
    cursor: pointer;
  }
.summary-filter:hover {
    color: var(--color-text-primary);
    border-color: var(--color-accent);
  }
.summary-filter.active {
    color: var(--color-accent);
    border-color: var(--color-accent);
  }
.upgrade-terminal-wrap {
    position: relative;
    display: flex;
    flex-direction: column;
    flex: 1;
    min-height: 200px;
    border: 1px solid rgba(0, 255, 136, 0.1);
    border-radius: 8px;
    overflow: hidden;
    background: #0d0f14;
    box-shadow: inset 0 2px 12px rgba(0, 0, 0, 0.4);
  }
.upgrade-terminal-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    flex-shrink: 0;
    padding: 6px 12px;
    font-size: 10.5px;
    font-weight: 600;
    letter-spacing: 0.05em;
    text-transform: uppercase;
    color: rgba(0, 255, 136, 0.75);
    background: rgba(255, 255, 255, 0.03);
    border-bottom: 1px solid rgba(0, 255, 136, 0.12);
  }
.upgrade-terminal-hint {
    font-size: 10px;
    font-weight: 500;
    letter-spacing: 0;
    text-transform: none;
    color: rgba(255, 255, 255, 0.45);
  }
.upgrade-terminal {
    flex: 1;
    min-height: 0;
    overflow: auto;
    overscroll-behavior: contain;
    background: transparent;
    color: #00ff88;
    font-family: var(--font-mono);
    font-size: 12px;
    line-height: 1.55;
    padding: 12px 16px;
    white-space: pre-wrap;
    word-break: break-all;
  }
.upgrade-terminal-jump {
    position: absolute;
    right: 14px;
    bottom: 12px;
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 5px 10px;
    border: 1px solid rgba(0, 255, 136, 0.25);
    border-radius: 999px;
    background: #141a22;
    color: #00ff88;
    font-family: inherit;
    font-size: 10.5px;
    font-weight: 600;
    cursor: pointer;
    box-shadow: 0 3px 10px rgba(0, 0, 0, 0.35);
  }
.upgrade-terminal-jump:hover {
    border-color: #00ff88;
  }
.upgrade-log-surface {
    display: flex;
    flex-direction: column;
    flex: 1;
    min-height: 200px;
    border: 1px solid var(--color-border);
    border-radius: 10px;
    background: var(--color-bg-card);
    overflow: hidden;
  }
.upgrade-log-toolbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    flex-shrink: 0;
    padding: 8px 12px 8px 14px;
    border-bottom: 1px solid var(--color-border);
    background: var(--color-bg-surface);
  }
.upgrade-log-heading {
    display: flex;
    align-items: baseline;
    gap: 8px;
    min-width: 0;
  }
.upgrade-log-title {
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.05em;
    text-transform: uppercase;
    color: var(--color-text-muted);
  }
.upgrade-log-count {
    font-size: 10.5px;
    color: var(--color-text-muted);
    white-space: nowrap;
  }
:global(html.light-mode) .upgrade-log-surface {
    background: #FFFFFF;
    border-color: #E2E8F0;
  }
.hang-warning {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    padding: 10px 14px;
    background: rgba(253, 203, 110, 0.1);
    border: 1px solid rgba(253, 203, 110, 0.25);
    border-radius: 8px;
    color: var(--color-warning);
    font-size: 12px;
    line-height: 1.5;
    flex-shrink: 0;
  }
.empty-state {
    display: flex;
    flex-direction: column;
    align-items: center;
    text-align: center;
    gap: 8px;
    color: var(--color-text-muted);
  }
.dnf-log-raw {
    display: flex;
    flex-direction: column;
    flex: 1;
    min-height: 0;
    overflow: hidden;
  }
.noop-hint {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    padding: 10px 14px;
    font-size: 12px;
    line-height: 1.55;
    color: var(--color-warning);
    background: color-mix(in srgb, var(--color-warning) 10%, transparent);
    border: 1px solid color-mix(in srgb, var(--color-warning) 32%, transparent);
    border-radius: 8px;
    flex-shrink: 0;
  }
.noop-hint :global(svg) {
    flex-shrink: 0;
    margin-top: 2px;
  }
</style>
