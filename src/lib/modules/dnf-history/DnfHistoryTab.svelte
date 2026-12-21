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

  let { actionBadge, actionLabel, confirmUndo, formatToLocalDate, history, historyActionFilter, historyBounds, historyGroups, historySearch, loadingHistory, openHistoryContextMenu, openHistoryDetails, undoingId }: any = $props();
</script>

    <div class="card" style="padding:0; display:flex; flex-direction:column; flex:1; min-height:0; overflow:hidden;">
      {#if loadingHistory && history.length === 0}
        <div style="padding:48px 32px; display:flex; flex-direction:column; align-items:center; justify-content:center; gap:16px; color:var(--color-text-muted);">
          <RefreshCw size={24} class="animate-spin-slow" style="color:var(--color-accent)" />
          <span style="font-weight:500">Loading DNF history…</span>
        </div>
      {:else if historyGroups.length === 0}
        <div class="empty-state" style="padding: 64px 32px;">
          <History size={32} class="empty-state-icon" style="margin:0 auto 16px;" />
          <span style="font-size:16px; font-weight:600; color:var(--color-text-primary)">No History Found</span>
          <span style="color:var(--color-text-muted); margin-top:8px;">
            {#if Number.isFinite(historyBounds.start) || Number.isFinite(historyBounds.end)}
              No transactions in the selected date range.
            {:else if historyActionFilter !== 'all'}
              No transactions match this action filter.
            {:else if historySearch}
              No history matches your search.
            {:else}
              No DNF history found.
            {/if}
          </span>
        </div>
      {:else}
        <Table tableAction={tableFeatures} style="border:none; border-radius:0;">
          <thead>
            <tr>
              <th style="width:60px">ID</th>
              <th>Command</th>
              <th>Date &amp; Time</th>
              <th>Action</th>
              <th style="text-align:right">Altered</th>
              <th style="text-align:right">Actions</th>
            </tr>
          </thead>
          <tbody>
            {#each historyGroups as [day, dayEntries] (day)}
              <tr class="history-day-row">
                <td colspan="6">{day}</td>
              </tr>
              {#each dayEntries as entry (entry.id)}
              <tr oncontextmenu={(e) => openHistoryContextMenu(e, entry)}>
                <td><code style="font-size:11px; color:var(--color-text-accent)">#{entry.id}</code></td>
                <td><div style="font-weight:500; font-family:var(--font-mono); font-size:12px;">{entry.command || '—'}</div></td>
                <td>
                  <div style="display:flex; align-items:center; gap:6px; font-size:12px; color:var(--color-text-secondary);">
                    <Calendar size={12} /> {formatToLocalDate(entry.date)}
                  </div>
                </td>
                <td><span class="badge {actionBadge(entry.action)}" title={entry.action}>{actionLabel(entry.action)}</span></td>
                <td style="text-align:right; font-weight:500;">{entry.altered}</td>
                <td style="text-align:right">
                  <KebabMenu>
                    <button
                      class="menu-item"
                      onclick={(e) => { e.stopPropagation(); openHistoryDetails(entry); }}
                    >
                      <Info size={14} /> Transaction details
                    </button>
                    <button class="menu-item danger"
                      onclick={(e) => { e.stopPropagation(); confirmUndo(entry); }}
                      disabled={undoingId === entry.id}
                    >
                      {#if undoingId === entry.id}
                        <RefreshCw size={14} class="animate-spin-slow" /> Rolling back…
                      {:else}
                        <Undo2 size={14} /> Undo Transaction
                      {/if}
                    </button>
                  </KebabMenu>
                </td>
              </tr>
              {/each}
            {/each}
          </tbody>
        </Table>
      {/if}
    </div>

  <!-- ── Find Packages Tab ──────────────────────────────────────────────────── -->

<style>

.empty-state {
    display: flex;
    flex-direction: column;
    align-items: center;
    text-align: center;
    gap: 8px;
    color: var(--color-text-muted);
  }
.history-day-row td {
    padding: 8px 12px;
    font-size: 10.5px;
    font-weight: 700;
    letter-spacing: 0.05em;
    color: var(--color-text-muted);
    background: var(--color-bg-raised);
    border-top: 1px solid var(--color-border);
  }
</style>
