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

  let { filteredLogLines, logCurrentPage = $bindable(), logFollow, logLevel = $bindable(), logLines, logPageSize = $bindable(), logPageSizeValue = $bindable(), logQuery = $bindable(), logRawView = $bindable(), logWrap = $bindable(), paginatedLogContent, setLogPage, toggleLogFollow, totalLogPages, visibleLogRows }: any = $props();
</script>

    <div class="dnf-logs-tab">
      <div class="dnf-log-controls">
        <SearchBar
          bind:value={logQuery}
          count={filteredLogLines.length}
          total={logLines.length}
          placeholder="Filter log lines…"
          style="margin:0; flex:1 1 280px; max-width:460px;"
        />
        <FilterChips
          options={[
            { id: 'all', label: 'All', count: logLines.filter((line: any) => line.trim()).length },
            { id: 'error', label: 'Errors' },
            { id: 'warn', label: 'Warnings' },
            { id: 'info', label: 'Info' },
          ]}
          bind:value={logLevel}
          label="Filter log lines by severity"
        />
        <div class="dnf-log-actions">
          <Button variant={logRawView ? 'primary' : 'outline'} size="sm" onclick={() => (logRawView = !logRawView)}>
            {logRawView ? 'Raw' : 'Rows'}
          </Button>
          {#if !logRawView}
            <button
              type="button"
              class="dnf-log-icon-btn"
              class:active={logWrap}
              onclick={() => (logWrap = !logWrap)}
              title={logWrap ? 'Wrap long lines (on)' : 'Wrap long lines (off)'}
              aria-label="Toggle line wrapping"
              aria-pressed={logWrap}
            >
              <WrapText size={14} />
            </button>
          {/if}
          <button
            type="button"
            class="dnf-log-icon-btn"
            onclick={() => { logCurrentPage = totalLogPages; }}
            title="Jump to the latest page"
            aria-label="Jump to the latest page"
            disabled={logCurrentPage === totalLogPages}
          >
            <ChevronDown size={14} />
          </button>
          <Button variant={logFollow ? 'primary' : 'outline'} size="sm" onclick={toggleLogFollow}>
            {logFollow ? 'Following' : 'Follow live'}
          </Button>
        </div>
      </div>

      <div class="dnf-log-surface">
        {#if logRawView}
          <div class="dnf-log-raw">
            <CodeEditor value={paginatedLogContent()} readonly={true} height="100%" />
          </div>
        {:else if filteredLogLines.length === 0}
          <div class="dnf-log-empty">
            <Terminal size={22} />
            <span>
              {logLines.length === 0
                ? 'No log content — /var/log/dnf.log is empty or missing.'
                : 'No log lines match the current search or severity filter.'}
            </span>
            {#if logLines.length > 0}
              <Button
                variant="outline"
                size="sm"
                onclick={() => { logQuery = ''; logLevel = 'all'; }}
              >
                Clear filters
              </Button>
            {/if}
          </div>
        {:else}
          <div class="dnf-log-view" class:wrap={logWrap}>
            {#each visibleLogRows as row, index}
              <div class="dnf-log-row level-{row.level}">
                <span class="dnf-log-no" aria-hidden="true">{(logCurrentPage - 1) * logPageSize + index + 1}</span>
                <span class="dnf-log-time" title={row.stamp}>{row.stamp || '—'}</span>
                <span class="dnf-log-level">
                  {#if row.level === 'error'}Error{:else if row.level === 'warn'}Warn{:else}Info{/if}
                </span>
                <span class="dnf-log-msg">
                  {#each highlightSegments(row.message, logQuery.trim()) as part}
                    {#if part.hit}<mark class="dnf-log-hit">{part.text}</mark>{:else}{part.text}{/if}
                  {/each}
                </span>
                <button
                  type="button"
                  class="dnf-log-copy"
                  title="Copy this line"
                  onclick={() => { navigator.clipboard.writeText(row.message); uiStore.addToast('Line copied', 'info', 2000); }}
                >
                  <Copy size={11} />
                </button>
              </div>
            {/each}
          </div>
        {/if}

        <!-- Pagination Toolbar (inside the log surface) -->
        {#if filteredLogLines.length > 0}
          <div class="pagination-bar dnf-log-pager">
            <div class="pagination-info">
              Showing {(logCurrentPage - 1) * logPageSize + 1}–{Math.min(logCurrentPage * logPageSize, filteredLogLines.length)} of {filteredLogLines.length.toLocaleString()} log lines
            </div>

            <div class="pagination-controls">
              <Button variant="outline" size="sm" onclick={() => setLogPage(1)} disabled={logCurrentPage === 1}>
                &laquo; First
              </Button>
              <Button variant="outline" size="sm" onclick={() => setLogPage(logCurrentPage - 1)} disabled={logCurrentPage === 1}>
                &lsaquo; Prev
              </Button>

              <span class="pagination-page-indicator">
                Page <strong>{logCurrentPage}</strong> of <strong>{totalLogPages}</strong>
              </span>

              <Button variant="outline" size="sm" onclick={() => setLogPage(logCurrentPage + 1)} disabled={logCurrentPage === totalLogPages}>
                Next &rsaquo;
              </Button>
              <Button variant="outline" size="sm" onclick={() => setLogPage(totalLogPages)} disabled={logCurrentPage === totalLogPages}>
                Last &raquo;
              </Button>

              <span class="pagination-size">
                <Select
                  size="sm"
                  ariaLabel="Log lines per page"
                  bind:value={logPageSizeValue}
                  onchange={() => {
                    logPageSize = parseInt(logPageSizeValue, 10);
                    logCurrentPage = 1;
                  }}
                >
                  <option value="50">50 / page</option>
                  <option value="100">100 / page</option>
                  <option value="200">200 / page</option>
                  <option value="500">500 / page</option>
                </Select>
              </span>
            </div>
          </div>
        {/if}
      </div>
    </div>

<style>

.pagination-bar {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 8px 14px;
    border: 1px solid var(--color-border);
    border-radius: 8px;
    background: var(--color-bg-card);
    flex-shrink: 0;
  }
:global(html.light-mode) .pagination-bar {
    background: #FFFFFF;
    border-color: #E2E8F0;
  }
.pagination-info {
    font-size: 12px;
    color: var(--color-text-muted);
  }
.pagination-controls {
    display: flex;
    align-items: center;
    gap: 6px;
  }
.pagination-page-indicator {
    font-size: 12px;
    padding: 0 6px;
    color: var(--color-text-primary);
  }
.pagination-size {
    display: inline-flex;
    width: 116px;
    flex-shrink: 0;
  }
.dnf-log-controls {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
    /* Its own surface, clearly apart from the log table below. */
    padding: 8px 10px;
    border: 1px solid var(--color-border);
    border-radius: 10px;
    background: var(--color-bg-card);
    margin-bottom: 12px;
  }
.dnf-log-actions {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-left: auto;
  }
.dnf-log-icon-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 28px;
    height: 28px;
    border-radius: 6px;
    border: 1px solid var(--color-border);
    background: transparent;
    color: var(--color-text-secondary);
    cursor: pointer;
  }
.dnf-log-icon-btn:hover {
    background: var(--color-bg-hover);
    color: var(--color-text-primary);
  }
.dnf-log-icon-btn.active {
    color: var(--color-accent);
    border-color: var(--color-accent);
    background: var(--color-accent-muted);
  }
.dnf-log-surface {
    display: flex;
    flex-direction: column;
    flex: 1;
    min-height: 0;
    border: 1px solid var(--color-border);
    border-radius: 10px;
    background: var(--color-bg-card);
    overflow: hidden;
  }
:global(html.light-mode) .dnf-log-surface {
    background: #FFFFFF;
    border-color: #E2E8F0;
  }
.dnf-log-raw {
    display: flex;
    flex-direction: column;
    flex: 1;
    min-height: 0;
    overflow: hidden;
  }
.dnf-log-view {
    flex: 1;
    min-height: 0;
    overflow: auto;
    border: 0;
    border-radius: 0;
    background: transparent;
    margin-top: 0;
    font-family: var(--font-mono);
    font-size: 11.5px;
  }
.dnf-log-pager {
    flex-shrink: 0;
    border: 0;
    border-top: 1px solid var(--color-border);
    border-radius: 0;
    background: transparent;
  }
.dnf-log-row {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    padding: 4px 12px;
    border-bottom: 1px solid var(--color-border-subtle);
    border-left: 2px solid transparent;
  }
.dnf-log-row:last-child {
    border-bottom: none;
  }
.dnf-log-no {
    flex: 0 0 48px;
    text-align: right;
    color: var(--color-text-muted);
    opacity: 0.6;
    user-select: none;
  }
.dnf-log-time {
    flex: 0 0 172px;
    color: var(--color-text-muted);
    white-space: nowrap;
  }
.dnf-log-level {
    flex: 0 0 42px;
    font-size: 9.5px;
    font-weight: 700;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: var(--color-text-muted);
    padding-top: 1px;
  }
.dnf-log-msg {
    flex: 1;
    min-width: 0;
    color: var(--color-text-secondary);
    white-space: pre;
    overflow: hidden;
    text-overflow: ellipsis;
  }
.dnf-log-view.wrap .dnf-log-msg {
    white-space: pre-wrap;
    word-break: break-word;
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
.dnf-log-row:hover .dnf-log-copy {
    opacity: 1;
  }
.dnf-logs-tab {
    display: flex;
    flex-direction: column;
    flex: 1;
    min-height: 0;
    gap: 12px;
    background: transparent;
    border: 0;
    padding: 0;
  }
.dnf-log-hit {
    background: var(--color-accent-muted);
    color: var(--color-text-primary);
    border-radius: 2px;
    padding: 0 1px;
  }
.dnf-log-icon-btn:disabled {
    opacity: 0.4;
    cursor: default;
  }
.dnf-log-empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 10px;
    flex: 1;
    min-height: 0;
    padding: 32px;
    text-align: center;
    font-size: 12.5px;
    color: var(--color-text-muted);
  }
.dnf-log-empty :global(svg) {
    color: var(--color-text-muted);
    opacity: 0.7;
  }



  :global(.dnf-log-row.level-error) {
    border-left-color: var(--color-error);
    background: var(--color-error-muted);
  }


  :global(.dnf-log-row.level-error) .dnf-log-level { color: var(--color-error); }


  :global(.dnf-log-row.level-warn) {
    border-left-color: var(--color-warning);
    background: var(--color-warning-muted);
  }

  :global(.dnf-log-row.level-warn) .dnf-log-level { color: var(--color-warning); }
</style>
