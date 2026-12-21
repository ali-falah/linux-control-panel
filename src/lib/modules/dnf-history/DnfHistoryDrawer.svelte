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

  let { actionBadge, actionLabel, confirmUndo, formatToLocalDate, history, historyDetail, historyDetailOpen = $bindable(), historyPackages, historyPackagesLoading, undoingId }: any = $props();
</script>

<SideDrawer
  bind:isOpen={historyDetailOpen}
  title={historyDetail ? `Transaction #${historyDetail.id}` : 'Transaction'}
  subtitle="dnf history entry"
  width="480px"
>
  {#if historyDetail}
    <div class="history-detail">
      <div class="history-detail-row">
        <span>Command</span>
        <span style="display:flex; align-items:center; gap:6px; min-width:0;">
          <code>{historyDetail.command || '—'}</code>
          {#if historyDetail.command}
            <button
              type="button"
              class="dnf-log-copy"
              style="opacity:1;"
              title="Copy the transaction command"
              onclick={() => { navigator.clipboard.writeText(historyDetail!.command); uiStore.addToast('Command copied', 'info', 2000); }}
            >
              <Copy size={11} />
            </button>
          {/if}
        </span>
      </div>
      <div class="history-detail-row">
        <span>Date</span>
        <strong>{formatToLocalDate(historyDetail.date)}</strong>
      </div>
      <div class="history-detail-row">
        <span>Action</span>
        <span class="badge {actionBadge(historyDetail.action)}" title={historyDetail.action}>
          {actionLabel(historyDetail.action)}
        </span>
      </div>
      <div class="history-detail-row">
        <span>Packages altered</span>
        <strong>{historyDetail.altered}</strong>
      </div>
      <div class="history-detail-packages">
        <div class="history-detail-subhead">Packages altered</div>
        {#if historyPackagesLoading}
          <div class="history-detail-hint">Reading the transaction…</div>
        {:else if historyPackages.length === 0}
          <div class="history-detail-hint">dnf did not list packages for this transaction.</div>
        {:else}
          {#each historyPackages as pkg}
            <div class="history-package-row">
              <span class="badge {actionBadge(pkg.action)}">{pkg.action}</span>
              <code title={pkg.nevra}>{pkg.nevra}</code>
              <span class="history-package-repo">{pkg.repo}</span>
            </div>
          {/each}
        {/if}
      </div>

      <p class="history-detail-hint">
        A rollback reverts this transaction with `dnf history undo` — review the confirmation before applying it.
      </p>
      <Button
        variant="danger"
        size="sm"
        onclick={() => { historyDetailOpen = false; confirmUndo(historyDetail!); }}
        disabled={undoingId === historyDetail.id}
      >
        <Undo2 size={13} /> Roll back this transaction
      </Button>
    </div>
  {/if}
</SideDrawer>

<style>

.history-detail {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
.history-detail-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    font-size: 12.5px;
    color: var(--color-text-muted);
  }
.history-detail-row code {
    max-width: 300px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--color-text-secondary);
  }
.history-detail-hint {
    margin: 4px 0 0;
    font-size: 11.5px;
    color: var(--color-text-muted);
  }
.history-detail-packages {
    display: flex;
    flex-direction: column;
    gap: 8px;
    border-top: 1px solid var(--color-border);
    padding-top: 12px;
  }
.history-detail-subhead {
    font-size: 10.5px;
    font-weight: 700;
    letter-spacing: 0.05em;
    text-transform: uppercase;
    color: var(--color-text-muted);
  }
.history-package-row {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 11.5px;
  }
.history-package-row code {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--color-text-secondary);
  }
.history-package-repo {
    color: var(--color-text-muted);
    font-size: 10.5px;
    max-width: 120px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
.dnf-log-copy {
    flex-shrink: 0;
    background: transparent;
    border: none;
    color: var(--color-text-muted);
    cursor: pointer;
    opacity: 0;
    padding: 0 2px;
  }
</style>
