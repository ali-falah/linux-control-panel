<script lang="ts">
  import Table from '../../components/ui/Table.svelte';
  import Button from '../../components/ui/Button.svelte';
  import { tableFeatures } from '../../actions/tableFeatures';
  import { ariaSort, sortIndicator } from './tableSort';
  import type { AutostartEntry } from './types';
  import { Edit3, RefreshCw, Trash2 } from '@lucide/svelte';

  let {
    loading,
    entries,
    filteredCount,
    currentPage = $bindable(1),
    totalPages,
    sortKey,
    sortAsc,
    togglingId,
    onsort,
    ontoggle,
    onedit,
    ondelete,
  }: {
    loading: boolean;
    entries: AutostartEntry[];
    filteredCount: number;
    currentPage?: number;
    totalPages: number;
    sortKey: 'name' | 'exec' | 'comment' | 'enabled';
    sortAsc: boolean;
    togglingId: string | null;
    onsort: (key: 'name' | 'exec' | 'comment' | 'enabled') => void;
    ontoggle: (entry: AutostartEntry) => void;
    onedit: (entry: AutostartEntry) => void;
    ondelete: (entry: AutostartEntry) => void;
  } = $props();
</script>

<div class="card" style="padding:0; display:flex; flex-direction:column; flex:1; min-height:0;">
  <div style="flex:1; overflow-y:auto; min-height:0;">
    {#if loading}
      <div class="loading-state">
        <RefreshCw size={14} class="animate-spin-slow" /> Loading…
      </div>
    {:else if filteredCount === 0}
      <div class="empty-state">No XDG autostart entries in ~/.config/autostart/</div>
    {:else}
      <Table tableAction={tableFeatures} actionParams={{ sortable: false }}>
        <thead>
          <tr>
            <th aria-sort={ariaSort('name', sortKey, sortAsc)}><button type="button" class="th-sort-btn" onclick={() => onsort('name')}>Application {sortIndicator('name', sortKey, sortAsc)}</button></th>
            <th aria-sort={ariaSort('exec', sortKey, sortAsc)}><button type="button" class="th-sort-btn" onclick={() => onsort('exec')}>Command {sortIndicator('exec', sortKey, sortAsc)}</button></th>
            <th aria-sort={ariaSort('comment', sortKey, sortAsc)}><button type="button" class="th-sort-btn" onclick={() => onsort('comment')}>Comment {sortIndicator('comment', sortKey, sortAsc)}</button></th>
            <th style="text-align:center" aria-sort={ariaSort('enabled', sortKey, sortAsc)}><button type="button" class="th-sort-btn" style="text-align:center" onclick={() => onsort('enabled')}>Enabled {sortIndicator('enabled', sortKey, sortAsc)}</button></th>
            <th style="text-align:right">Actions</th>
          </tr>
        </thead>
        <tbody>
          {#each entries as entry (entry.file_path)}
            <tr>
              <td>
                <div class="col-name">{entry.name}</div>
                <div class="col-subtext">{entry.file_path.split('/').pop()}</div>
              </td>
              <td><code class="col-code">{entry.exec}</code></td>
              <td class="col-muted">{entry.comment || '—'}</td>
              <td style="text-align:center">
                <button
                  class="ui-toggle"
                  class:on={entry.enabled}
                  onclick={() => ontoggle(entry)}
                  disabled={togglingId === entry.file_path}
                  title="{entry.enabled ? 'Disable' : 'Enable'} autostart"
                  aria-checked={entry.enabled}
                  role="switch"
                >
                  <span class="ui-toggle-thumb"></span>
                </button>
              </td>
              <td style="text-align:right">
                <div style="display:flex; justify-content:flex-end; gap:4px; align-items:center;">
                  <Button
                    variant="ghost"
                    size="sm"
                    onclick={() => onedit(entry)}
                    title="Edit autostart entry"
                    style="padding:4px 6px;"
                  >
                    <Edit3 size={13} />
                  </Button>
                  <Button
                    variant="ghost"
                    size="sm"
                    onclick={() => ondelete(entry)}
                    title="Delete autostart entry"
                    style="padding:4px 6px; color:var(--color-error, #f43f5e);"
                  >
                    <Trash2 size={13} />
                  </Button>
                </div>
              </td>
            </tr>
          {/each}
        </tbody>
      </Table>
    {/if}
  </div>
  {#if !loading && filteredCount > 0 && totalPages > 1}
    <div style="display:flex; justify-content:center; align-items:center; gap:16px; padding:12px; border-top:1px solid var(--color-border); flex-shrink:0;">
      <Button variant="outline" style="padding:4px 10px; font-size:12px;" disabled={currentPage === 1} onclick={() => currentPage--}>Previous</Button>
      <span style="font-size:12px; color:var(--color-text-secondary);">Page {currentPage} of {totalPages}</span>
      <Button variant="outline" style="padding:4px 10px; font-size:12px;" disabled={currentPage === totalPages} onclick={() => currentPage++}>Next</Button>
    </div>
  {/if}
</div>

<style>
  .empty-state {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    text-align: center;
    color: var(--color-text-muted);
    font-size: 12px;
  }
  .loading-state {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    color: var(--color-text-muted);
    font-size: 13px;
  }
  .col-name {
    font-family: var(--font-mono);
    font-size: 12px;
    color: var(--color-text-primary);
    font-weight: 500;
  }
  .col-muted {
    color: var(--color-text-muted);
    font-size: 12px;
  }
  .col-subtext {
    font-size: 11px;
    color: var(--color-text-muted);
    margin-top: 2px;
  }
  .col-code {
    font-size: 11px;
    color: var(--color-text-secondary);
    font-family: var(--font-mono);
  }
  .ui-toggle {
    position: relative;
    display: inline-flex;
    align-items: center;
    width: 36px;
    height: 20px;
    border-radius: 10px;
    border: none;
    background: rgba(255, 255, 255, 0.12);
    cursor: pointer;
    transition: background 0.2s ease;
    padding: 0;
    flex-shrink: 0;
  }
  .ui-toggle.on { background: var(--color-accent); }
  .ui-toggle:disabled { opacity: 0.35; cursor: not-allowed; }
  .ui-toggle-thumb {
    position: absolute;
    left: 3px;
    width: 14px;
    height: 14px;
    border-radius: 50%;
    background: #fff;
    transition: transform 0.2s ease;
    pointer-events: none;
  }
  .ui-toggle.on .ui-toggle-thumb { transform: translateX(16px); }
</style>
