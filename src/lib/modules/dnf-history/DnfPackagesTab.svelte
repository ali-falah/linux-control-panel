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

  let { pkgLoading, pkgMode, pkgOutput, pkgQuery = $bindable(), pkgRaw = $bindable(), pkgRows, runPkgCmd }: any = $props();
</script>

    <div class="card" style="display:flex; flex-direction:column; gap:12px; flex:1; min-height:0; overflow:hidden;">
      {#if pkgOutput.startsWith('Error:')}
        <div class="pkg-error" role="alert">
          <AlertTriangle size={15} />
          <span>{pkgOutput}</span>
        </div>
      {:else if pkgLoading}
        <div class="center-state"><div class="spinner"></div></div>
      {:else if pkgRows.length > 0 && !pkgRaw}
        <div class="pkg-results-bar">
          <span>{pkgRows.length} package{pkgRows.length === 1 ? '' : 's'}</span>
          <Button variant="ghost" size="xs" onclick={() => (pkgRaw = true)}>
            <Terminal size={12} /> Raw output
          </Button>
        </div>
        <div style="flex:1; min-height:0; overflow:auto;">
          <Table actionParams={{ sortable: false }}>
            <thead>
              <tr>
                <th style="width:26%">Package</th>
                <th style="width:10%">Arch</th>
                <th style="width:18%">Version</th>
                {#if pkgMode === 'search'}
                  <th style="width:10%">Installed</th>
                {/if}
                <th style="width:{pkgMode === 'search' ? '36%' : '38%'}">{pkgMode === 'versions' ? 'Repository' : 'Summary / Repository'}</th>
              </tr>
            </thead>
            <tbody>
              {#each pkgRows as pkg}
                <tr>
                  <td style="font-weight:600; font-family:var(--font-mono); font-size:12px;">
                    {pkg.name}
                    <button
                      type="button"
                      class="pkg-copy"
                      title="Copy package name"
                      onclick={() => { navigator.clipboard.writeText(pkg.name); uiStore.addToast(`Copied ${pkg.name}`, 'info', 2000); }}
                    >
                      <Copy size={11} />
                    </button>
                  </td>
                  <td style="color:var(--color-text-secondary);">{pkg.arch || '—'}</td>
                  <td style="font-family:var(--font-mono); font-size:11.5px;">{pkg.version || '—'}</td>
                  {#if pkgMode === 'search'}
                    <td>
                      {#if pkg.installed}
                        <span class="badge badge-success">Installed</span>
                      {:else}
                        <span class="badge badge-muted">Not installed</span>
                      {/if}
                    </td>
                  {/if}
                  <td style="color:var(--color-text-secondary);">{pkgMode === 'versions' ? (pkg.repo || '—') : (pkg.summary || pkg.repo || '—')}</td>
                </tr>
              {/each}
            </tbody>
          </Table>
        </div>
      {:else if !pkgOutput}
        <EmptyState
          icon={Search}
          title="Find a package"
          description="Type a name above and choose Search for matching packages, Info for details, or Versions for every available build."
          actionLabel="Try btop"
          onAction={() => { pkgQuery = 'btop'; runPkgCmd('search'); }}
        />
      {:else}
        {#if pkgRows.length > 0 && pkgRaw}
          <div class="pkg-results-bar">
            <span>raw dnf output</span>
            <Button variant="ghost" size="xs" onclick={() => (pkgRaw = false)}>Parsed view</Button>
          </div>
        {/if}
        <div style="display:flex; flex-direction:column; flex:1; min-height:0; border:1px solid var(--color-border); border-radius:8px; overflow:hidden;">
          <pre class="plain-text-view">{pkgOutput}</pre>
        </div>
      {/if}
    </div>

  <!-- ── Maintenance Tab ────────────────────────────────────────────────────── -->

<style>

.pkg-results-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    font-size: 11.5px;
    color: var(--color-text-muted);
  }
.pkg-error {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    padding: 10px 12px;
    border-radius: 8px;
    background: var(--color-error-muted);
    color: var(--color-error);
    font-size: 12px;
  }
.pkg-copy {
    margin-left: 6px;
    background: transparent;
    border: none;
    color: var(--color-text-muted);
    cursor: pointer;
    padding: 1px 3px;
    border-radius: 4px;
  }
.pkg-copy:hover {
    color: var(--color-accent);
    background: var(--color-bg-hover);
  }
.plain-text-view {
    flex: 1;
    min-height: 0;
    margin: 0;
    padding: 12px 14px;
    overflow: auto;
    background: var(--color-bg-base);
    color: var(--color-text-secondary);
    border: 0;
    border-radius: 0;
    font-family: var(--font-mono);
    font-size: 11.5px;
    line-height: 1.55;
    white-space: pre-wrap;
    word-break: break-word;
  }
</style>
