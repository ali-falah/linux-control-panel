<script lang="ts">
  import { onMount } from 'svelte';
  import SearchBar from '../../components/ui/SearchBar.svelte';
  import Button from '../../components/ui/Button.svelte';
  import Input from '../../components/ui/Input.svelte';
  import Badge from '../../components/ui/Badge.svelte';
  import Table from '../../components/ui/Table.svelte';
  import Toggle from '../../components/ui/Toggle.svelte';
  import FilterChips from '../../components/ui/FilterChips.svelte';
  import Select from '../../components/ui/Select.svelte';
  import EmptyState from '../../components/ui/EmptyState.svelte';
  import SideDrawer from '../../components/SideDrawer.svelte';
  import ContextMenu, { type ContextMenuItem } from '../../components/ui/ContextMenu.svelte';
  import PageHeader from '../../components/PageHeader.svelte';
  import ConfigDiffModal from '../../components/ConfigDiffModal.svelte';

  import { invoke } from '@tauri-apps/api/core';
  import {
    Globe, RefreshCw, Plus, Trash2, Save, Search, Pencil, Power, Copy, Undo2,
    MoreHorizontal, AlertTriangle, CheckCircle2,
  } from '@lucide/svelte';
  import { uiStore } from '../../stores/ui.svelte.ts';
  import { statusStore } from '../../stores/status.svelte.ts';

  let { DEFAULT_CATEGORY_KEY, activeCount, categories, categoryFilter = $bindable(), disabledCount, displayCategory, entries, filter = $bindable(), filteredEntries, hostEntries, load, loadError, loading, menu, openAdd, openEdit, openRowMenu, statusFilter = $bindable(), statusOptions, toggleEntry }: any = $props();
</script>

  <div class="hosts-summary">
    <div class="summary-stat">
      <span class="summary-value">{hostEntries.length}</span>
      <span class="summary-label">entries</span>
    </div>
    <div class="summary-stat">
      <span class="summary-value success">{activeCount}</span>
      <span class="summary-label">active</span>
    </div>
    <div class="summary-stat">
      <span class="summary-value muted">{disabledCount}</span>
      <span class="summary-label">disabled</span>
    </div>
    <div class="summary-stat">
      <span class="summary-value accent">{categories.length}</span>
      <span class="summary-label">categories</span>
    </div>
  </div>

  <div class="hosts-toolbar">
    <div class="toolbar-left">
      <SearchBar
        bind:value={filter}
        placeholder="Search IP, hostname, comment, or category…"
        count={filter ? filteredEntries.length : undefined}
        style="width: 320px; max-width: 100%;"
      />
      <FilterChips
        options={statusOptions}
        bind:value={statusFilter}
        label="Filter hosts by status"
      />
      <div class="category-filter">
        <Select bind:value={categoryFilter} size="sm" ariaLabel="Filter hosts by category">
          <option value="all">All categories</option>
          {#if categories.includes('')}
            <option value={DEFAULT_CATEGORY_KEY}>Default</option>
          {/if}
          {#each categories.filter((category: any) => category) as category (category)}
            <option value={category}>{category}</option>
          {/each}
        </Select>
      </div>
    </div>
    <span class="toolbar-count">
      {filteredEntries.length === hostEntries.length
        ? `${hostEntries.length} entr${hostEntries.length === 1 ? 'y' : 'ies'}`
        : `${filteredEntries.length} of ${hostEntries.length}`}
    </span>
  </div>

  <div class="hosts-content">
    {#if loading}
      <div class="hosts-loading">
        <RefreshCw size={22} class="animate-spin-slow" />
        <span>Reading /etc/hosts…</span>
      </div>
    {:else if loadError}
      <EmptyState
        icon={AlertTriangle}
        title="Could not read /etc/hosts"
        description={loadError}
        actionLabel="Try again"
        onAction={load}
      />
    {:else if hostEntries.length === 0}
      <EmptyState
        icon={Globe}
        title="No host entries"
        description="/etc/hosts has no address mappings. Add the first one to get started."
        actionLabel="Add entry"
        onAction={openAdd}
      />
    {:else if filteredEntries.length === 0}
      <EmptyState
        icon={Search}
        title="No matching entries"
        description="No hosts match the current search, status, and category filters."
        actionLabel="Clear filters"
        onAction={() => {
          filter = '';
          statusFilter = 'all';
          categoryFilter = 'all';
        }}
      />
    {:else}
      <Table class="hosts-table" showDensityToggle={false}>
        <thead>
          <tr>
            <th style="width:18%">IP address</th>
            <th style="width:31%">Hostnames</th>
            <th style="width:22%">Comment</th>
            <th style="width:15%">Category</th>
            <th style="width:10%; text-align:center">Active</th>
            <th style="width:56px"></th>
          </tr>
        </thead>
        <tbody>
          {#each filteredEntries as entry (entry.id)}
            <tr
              class="host-row"
              class:is-disabled={!entry.enabled}
              oncontextmenu={(e) => openRowMenu(e, entry)}
            >
              <td>
                <button
                  type="button"
                  class="host-ip-btn"
                  onclick={() => openEdit(entry)}
                  title="Edit {entry.ip}"
                >
                  {entry.ip}
                </button>
              </td>
              <td>
                <span class="hostnames-cell" title={entry.hostnames.join(' ')}>
                  {entry.hostnames.join(' ')}
                </span>
              </td>
              <td>
                <span class="comment-cell" title={entry.comment}>
                  {entry.comment || '—'}
                </span>
              </td>
              <td>
                <Badge variant="muted">{displayCategory(entry.category)}</Badge>
              </td>
              <td style="text-align:center">
                <Toggle
                  checked={entry.enabled}
                  onToggle={() => toggleEntry(entry)}
                  title="{entry.enabled ? 'Disable' : 'Enable'} {entry.ip}"
                />
              </td>
              <td style="text-align:right">
                <button
                  type="button"
                  class="row-menu-btn"
                  onclick={(e) => {
                    e.stopPropagation();
                    openRowMenu(e, entry);
                  }}
                  title="Actions for {entry.ip}"
                  aria-label="Actions for {entry.ip}"
                >
                  <MoreHorizontal size={15} />
                </button>
              </td>
            </tr>
          {/each}
        </tbody>
      </Table>
    {/if}
  </div>

<style>

.hosts-summary {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    flex-shrink: 0;
  }
.summary-stat {
    display: flex;
    align-items: baseline;
    gap: 6px;
    padding: 7px 12px;
    border: 1px solid var(--color-border);
    border-radius: 8px;
    background: var(--color-bg-card);
  }
.summary-value {
    font-family: var(--font-mono);
    font-size: 15px;
    font-weight: 700;
    color: var(--color-text-primary);
  }
.summary-value.success { color: var(--color-success); }
.summary-value.muted { color: var(--color-text-muted); }
.summary-value.accent { color: var(--color-accent); }
.summary-label {
    font-size: 10.5px;
    font-weight: 600;
    letter-spacing: 0.05em;
    text-transform: uppercase;
    color: var(--color-text-muted);
  }
.hosts-toolbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    flex-wrap: wrap;
    flex-shrink: 0;
  }
.toolbar-left {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
    min-width: 0;
  }
.category-filter {
    width: 190px;
    max-width: 100%;
  }
.toolbar-count {
    font-size: 11.5px;
    color: var(--color-text-muted);
    white-space: nowrap;
  }
.hosts-content {
    display: flex;
    flex-direction: column;
    min-height: 0;
    flex: 1;
    overflow: hidden;
  }
.hosts-loading {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 10px;
    padding: 60px 24px;
    color: var(--color-text-muted);
    font-size: 13px;
    border: 1px solid var(--color-border);
    border-radius: 12px;
    background: var(--color-bg-card);
  }
:global(.hosts-table) {
    border-radius: 12px;
  }
:global(.hosts-table table) {
    min-width: 780px;
    table-layout: fixed;
  }
.host-row {
    transition: background 0.12s ease;
  }
.host-row:hover {
    background: var(--color-bg-hover);
  }
.host-row.is-disabled {
    opacity: 0.58;
  }
.host-ip-btn {
    display: inline-flex;
    align-items: center;
    padding: 2px 0;
    border: none;
    border-radius: 4px;
    background: transparent;
    color: var(--color-text-accent);
    font-family: var(--font-mono);
    font-size: 12px;
    cursor: pointer;
    text-align: left;
  }
.host-ip-btn:hover {
    text-decoration: underline;
  }
.host-ip-btn:focus-visible {
    outline: 2px solid var(--color-accent);
    outline-offset: 2px;
  }
.hostnames-cell {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-family: var(--font-mono);
    font-size: 12px;
    color: var(--color-text-primary);
  }
.comment-cell {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--color-text-muted);
    font-size: 12px;
  }
.row-menu-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 26px;
    height: 26px;
    border: none;
    border-radius: 6px;
    background: transparent;
    color: var(--color-text-muted);
    cursor: pointer;
  }
.row-menu-btn:hover {
    background: var(--color-bg-hover);
    color: var(--color-text-primary);
  }
.row-menu-btn:focus-visible {
    outline: 2px solid var(--color-accent);
    outline-offset: 1px;
  }
@media (max-width: 760px) {
.hosts-toolbar {
      align-items: stretch;
    }
.toolbar-left {
      width: 100%;
    }
.toolbar-count {
      align-self: flex-end;
    }
}
</style>
