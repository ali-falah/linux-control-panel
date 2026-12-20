<script lang="ts">
  import {
    Activity,
    Check,
    ChevronRight,
    Copy,
    CornerDownRight,
    FoldVertical,
    Skull,
    UnfoldVertical,
  } from '@lucide/svelte';
  import KebabMenu from '../../components/KebabMenu.svelte';
  import FilterChips, { type FilterOption } from '../../components/ui/FilterChips.svelte';
  import Table from '../../components/ui/Table.svelte';
  import { HIGH_CPU_THRESHOLD, PROCESS_PERMISSION_HINT } from './constants';
  import type {
    ProcessFilter,
    ProcessInfo,
    ProcessSortKey,
    ProcessTreeRow,
  } from './types';

  let {
    processSearch = $bindable(''),
    processFilter = $bindable('all'),
    processFilterOptions,
    visibleProcesses,
    treeVisibleCount,
    filteredProcessCount,
    loadedProcessCount,
    procSortKey,
    procSortAsc,
    procTopPadding,
    procBottomPadding,
    procRowHeight,
    currentUser,
    copiedPid,
    onsort,
    onexpandall,
    oncollapseall,
    onprocessscroll,
    ontoggletree,
    oncontextmenu,
    oninspect,
    oncopy_pid,
    canmanageprocess,
    onsignal,
  }: {
    processSearch?: string;
    processFilter?: ProcessFilter;
    processFilterOptions: FilterOption<ProcessFilter>[];
    visibleProcesses: ProcessTreeRow[];
    treeVisibleCount: number;
    filteredProcessCount: number;
    loadedProcessCount: number;
    procSortKey: ProcessSortKey;
    procSortAsc: boolean;
    procTopPadding: number;
    procBottomPadding: number;
    procRowHeight: number;
    currentUser: string;
    copiedPid: number | null;
    onsort: (key: ProcessSortKey) => void;
    onexpandall: () => void;
    oncollapseall: () => void;
    onprocessscroll: (e: Event) => void;
    ontoggletree: (pid: number, e?: MouseEvent) => void;
    oncontextmenu: (e: MouseEvent, proc: ProcessInfo) => void;
    oninspect: (proc: ProcessInfo) => void;
    oncopy_pid: (pid: number) => void;
    canmanageprocess: (proc: ProcessInfo) => boolean;
    onsignal: (pid: number, signal: number, name: string) => void;
  } = $props();
</script>

<!-- Processes Tab (Pure Tree View) -->
<div class="table-container" style="flex:1; min-height:0; display:flex; flex-direction:column;">
  <div class="table-toolbar process-toolbar">
    <div class="search-box process-search">
      <input
        type="text"
        placeholder="Search name, PID, or user…"
        aria-label="Search processes by name, PID, or user"
        bind:value={processSearch}
      />
    </div>

    <FilterChips
      options={processFilterOptions}
      bind:value={processFilter}
      label="Filter processes"
      style="flex-shrink:0;"
    />

    <div class="process-tree-actions">
      <button
        type="button"
        class="toolbar-icon-btn"
        onclick={onexpandall}
        title="Expand all branches"
        aria-label="Expand all branches"
      >
        <UnfoldVertical size={14} />
      </button>
      <button
        type="button"
        class="toolbar-icon-btn"
        onclick={oncollapseall}
        title="Collapse all branches"
        aria-label="Collapse all branches"
      >
        <FoldVertical size={14} />
      </button>
    </div>

    <div
      class="toolbar-stats"
      title={`${treeVisibleCount} visible of ${filteredProcessCount} matching (${loadedProcessCount} loaded)`}
    >
      Showing {treeVisibleCount} of {filteredProcessCount}
    </div>
  </div>

  <Table class="process-table-wrap" onscroll={onprocessscroll} style="flex:1; min-height:0; overflow-y:auto; border:none; border-radius:0;">
    <thead>
      <tr>
        <th class="col-pid sortable-th" onclick={() => onsort('pid')}>
          <div class="th-content">PID <span class="th-sort-icon">{procSortKey === 'pid' ? (procSortAsc ? '↑' : '↓') : '↕'}</span></div>
        </th>
        <th class="col-name sortable-th" onclick={() => onsort('name')}>
          <div class="th-content">Name <span class="th-sort-icon">{procSortKey === 'name' ? (procSortAsc ? '↑' : '↓') : '↕'}</span></div>
        </th>
        <th class="col-user sortable-th" onclick={() => onsort('user')}>
          <div class="th-content">User <span class="th-sort-icon">{procSortKey === 'user' ? (procSortAsc ? '↑' : '↓') : '↕'}</span></div>
        </th>
        <th class="col-cpu sortable-th" onclick={() => onsort('cpu')}>
          <div class="th-content">CPU % <span class="th-sort-icon">{procSortKey === 'cpu' ? (procSortAsc ? '↑' : '↓') : '↕'}</span></div>
        </th>
        <th class="col-mem sortable-th" onclick={() => onsort('mem')}>
          <div class="th-content">Mem % <span class="th-sort-icon">{procSortKey === 'mem' ? (procSortAsc ? '↑' : '↓') : '↕'}</span></div>
        </th>
        <th class="col-rss sortable-th" onclick={() => onsort('rss')}>
          <div class="th-content">RSS <span class="th-sort-icon">{procSortKey === 'rss' ? (procSortAsc ? '↑' : '↓') : '↕'}</span></div>
        </th>
        <th class="col-actions"></th>
      </tr>
    </thead>
    <tbody>
      {#if procTopPadding > 0}
        <tr style="height: {procTopPadding}px; border: none !important; pointer-events: none;"><td colspan="7" style="padding: 0; border: none !important; height: {procTopPadding}px;"></td></tr>
      {/if}
      {#each visibleProcesses as item (item.process.pid)}
        {@const p = item.process}
        <tr
          class="proc-row tree-row"
          class:is-root={p.user === 'root'}
          class:is-kernel={p.pid <= 100}
          class:is-parent={item.hasChildren}
          class:is-expanded-parent={item.hasChildren && item.isExpanded}
          class:is-child={item.depth > 0}
          class:depth-1={item.depth === 1}
          class:depth-2={item.depth === 2}
          class:depth-3={item.depth >= 3}
          onclick={() => item.hasChildren ? ontoggletree(p.pid) : undefined}
          oncontextmenu={(e) => oncontextmenu(e, p)}
          style="cursor: {item.hasChildren ? 'pointer' : 'default'}; height: {procRowHeight}px;"
        >
          <td class="col-pid" onclick={(e) => e.stopPropagation()}>
            <div class="pid-badge-container">
              <span class="pid-text" class:parent-pid={item.hasChildren && item.isExpanded} class:child-pid={item.depth > 0}>
                {p.pid}
              </span>
              <button
                type="button"
                class="pid-copy-btn"
                onclick={(e) => { e.stopPropagation(); oncopy_pid(p.pid); }}
                title="Copy PID {p.pid}"
              >
                {#if copiedPid === p.pid}
                  <Check size={11} class="pid-copied-icon" />
                {:else}
                  <Copy size={11} class="pid-copy-icon" />
                {/if}
              </button>
            </div>
          </td>
          <td class="col-name">
            <div class="tree-cell-wrapper" style="margin-left: {item.depth > 0 ? (item.depth * 44) : 0}px;">
              <div style="display:flex; align-items:center; gap:6px;">
                {#if item.depth > 0}
                  <!-- Multi-depth visual branch guide tracks -->
                  <div class="tree-indent-tracks">
                    {#each Array(item.depth) as _, d}
                      {#if d === item.depth - 1}
                        <span class="tree-branch-guide active-elbow" title="Sub-process of parent">
                          <CornerDownRight size={13} class="branch-elbow-icon" />
                        </span>
                      {:else}
                        <span class="tree-guide-vertical-bar"></span>
                      {/if}
                    {/each}
                  </div>
                {/if}

                {#if item.hasChildren}
                  <!-- Clickable on Arrow + Process Name + Count Badge to expand/collapse -->
                  <button
                    type="button"
                    class="tree-node-trigger"
                    class:is-expanded={item.isExpanded}
                    onclick={(e) => ontoggletree(p.pid, e)}
                    title={item.isExpanded ? 'Click to collapse sub-processes' : `Click to expand (${item.childrenCount} sub-processes)`}
                  >
                    <span class="tree-chevron-icon" class:is-expanded={item.isExpanded}>
                      <ChevronRight size={13} />
                    </span>
                    <span class="proc-name parent-proc-name" class:expanded-name={item.isExpanded}>{p.name}</span>
                    <span class="tree-child-badge" class:expanded-badge={item.isExpanded}>
                      {item.childrenCount}
                    </span>
                  </button>
                {:else}
                  <span class="proc-name" class:child-proc-name={item.depth > 0}>{p.name}</span>
                {/if}
              </div>
              <div class="proc-cmd" style="padding-left: {item.hasChildren ? 22 : (item.depth > 0 ? 24 : 0)}px;">
                {p.cmdline || p.name}
              </div>
            </div>
          </td>
          <td class="col-user">
            <span
              class="user-badge"
              style="color: {p.user === 'root' ? 'var(--color-error)' : p.user === currentUser ? 'var(--color-success)' : 'var(--color-text-secondary)'}; font-weight: 600;"
            >
              {p.user}
            </span>
          </td>
          <td
            class="col-cpu util-cell {p.cpu_percent > 50 ? 'text-danger' : p.cpu_percent > 20 ? 'text-warn' : ''}"
            style="--util-pct: {Math.min(100, Math.max(0, p.cpu_percent))}%;"
            title="CPU utilization: {p.cpu_percent.toFixed(1)}%"
          >
            {p.cpu_percent.toFixed(1)}%
          </td>
          <td
            class="col-mem util-cell {p.mem_percent > 15 ? 'text-warn' : ''}"
            style="--util-pct: {Math.min(100, Math.max(0, p.mem_percent))}%;"
            title="Memory utilization: {p.mem_percent.toFixed(1)}%"
          >
            {p.mem_percent.toFixed(1)}%
          </td>
          <td class="col-rss">{p.mem_rss_mb.toFixed(1)} MB</td>
          <td class="col-actions" onclick={(e) => e.stopPropagation()}>
            <KebabMenu align="right">
              <button class="menu-item" onclick={() => oninspect(p)}>
                <Activity size={14} style="color: var(--color-info);" />
                Inspect Details
              </button>
              {#if canmanageprocess(p)}
                <button class="menu-item danger" onclick={() => onsignal(p.pid, 15, p.name)}>
                  <Skull size={14} style="color: var(--color-error);" />
                  Soft Kill (SIGTERM)
                </button>
                <button class="menu-item danger" onclick={() => onsignal(p.pid, 9, p.name)}>
                  <Skull size={14} style="color: var(--color-error);" />
                  Force Kill (SIGKILL)
                </button>
              {:else}
                <button class="menu-item" disabled title={PROCESS_PERMISSION_HINT}>
                  <Skull size={14} style="color: var(--color-text-muted);" />
                  Signals unavailable
                </button>
              {/if}
            </KebabMenu>
          </td>
        </tr>
      {/each}
      {#if procBottomPadding > 0}
        <tr style="height: {procBottomPadding}px; border: none !important; pointer-events: none;"><td colspan="7" style="padding: 0; border: none !important; height: {procBottomPadding}px;"></td></tr>
      {/if}
      {#if treeVisibleCount === 0}
        <tr>
          <td colspan="7" style="padding:32px 16px; text-align:center; color:var(--color-text-muted); font-size:13px;">
            {#if processFilter === 'high-cpu'}
              No processes are using at least {HIGH_CPU_THRESHOLD}% CPU right now. Clear the filter or try again on the next refresh.
            {:else}
              No processes match the search criteria.
            {/if}
          </td>
        </tr>
      {/if}
    </tbody>
  </Table>
</div>

<style>
  .sortable-th {
    cursor: pointer;
    user-select: none;
    transition: background 0.15s ease, color 0.15s ease;
  }
  .sortable-th:hover {
    color: var(--color-accent) !important;
  }
  :global(html.light-mode) .sortable-th:hover {
    color: #2563EB !important;
  }
  .th-content {
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }
  .th-sort-icon {
    font-size: 11px;
    opacity: 0.6;
    color: var(--color-accent);
  }
  :global(html.light-mode) .th-sort-icon {
    color: #2563EB;
  }
  /* PROCESSES TAB */
  .table-container {
    display: flex;
    flex-direction: column;
    flex: 1;
    background: var(--color-bg-card);
    border: 1px solid var(--color-border);
    border-radius: 12px;
    overflow: hidden;
    min-height: 0;
  }
  .table-toolbar {
    padding: 6px 10px;
    border-bottom: 1px solid var(--color-border);
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
    background: var(--color-surface-elevated, rgba(0,0,0,0.1));
  }
  .process-search {
    flex: 1 1 220px;
    min-width: 180px;
    max-width: 340px;
    position: relative;
  }
  .search-box input {
    background: var(--color-surface, rgba(255, 255, 255, 0.05));
    border: 1px solid var(--color-border);
    color: var(--color-text-primary);
    padding: 5px 10px;
    border-radius: 6px;
    font-size: 12px;
    width: 100%;
    outline: none;
    transition: all 0.2s;
  }
  .search-box input:focus {
    border-color: var(--color-accent);
  }
  .process-tree-actions {
    display: flex;
    align-items: center;
    gap: 4px;
    flex-shrink: 0;
  }
  .toolbar-icon-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 28px;
    height: 28px;
    padding: 0;
    background: rgba(255, 255, 255, 0.05);
    border: 1px solid var(--color-border);
    border-radius: 6px;
    color: var(--color-text-secondary);
    cursor: pointer;
    transition: all 0.15s ease;
  }
  .toolbar-icon-btn:hover {
    background: rgba(59, 130, 246, 0.12);
    color: var(--color-accent);
    border-color: rgba(59, 130, 246, 0.4);
  }
  :global(html.light-mode) .toolbar-icon-btn {
    background: #FFFFFF;
    border-color: #CBD5E1;
    color: #475569;
  }
  :global(html.light-mode) .toolbar-icon-btn:hover {
    background: #EFF6FF;
    border-color: #93C5FD;
    color: #2563EB;
  }
  .toolbar-stats {
    margin-left: auto;
    flex-shrink: 0;
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--color-text-muted);
    white-space: nowrap;
  }
  /* ── Process Tree Hierarchy Styles ─────────────────────────────────── */
  .tree-row {
    transition: background 0.15s ease, border-color 0.15s ease;
    position: relative;
  }
  .tree-row.is-expanded-parent {
    background: rgba(0, 218, 243, 0.05) !important;
    border-left: 3px solid var(--color-accent) !important;
  }
  :global(html.light-mode) .tree-row.is-expanded-parent {
    background: rgba(37, 99, 235, 0.06) !important;
    border-left: 3px solid #2563EB !important;
  }
  .tree-row.is-expanded-parent .parent-proc-name.expanded-name {
    color: var(--color-accent);
    font-weight: 700;
  }
  :global(html.light-mode) .tree-row.is-expanded-parent .parent-proc-name.expanded-name {
    color: #2563EB;
  }
  .tree-child-badge.expanded-badge {
    background: rgba(0, 218, 243, 0.15);
    border-color: rgba(0, 218, 243, 0.4);
    color: var(--color-accent);
    font-weight: 700;
  }
  :global(html.light-mode) .tree-child-badge.expanded-badge {
    background: rgba(37, 99, 235, 0.12);
    border-color: rgba(37, 99, 235, 0.35);
    color: #1D4ED8;
  }
  /* Child Process Rows with Rich Gradient and Left Border Accent */
  .tree-row.is-child {
    position: relative;
    border-left: 2px dashed rgba(255, 255, 255, 0.12);
  }
  :global(html.light-mode) .tree-row.is-child {
    border-left: 2px dashed rgba(0, 0, 0, 0.15);
  }
  /* Depth 1 Gradient (Direct Sub-processes) */
  .tree-row.is-child.depth-1 {
    background: linear-gradient(90deg, rgba(0, 218, 243, 0.06) 0%, rgba(0, 218, 243, 0.015) 30%, transparent 80%) !important;
    border-left-color: rgba(0, 218, 243, 0.35);
  }
  :global(html.light-mode) .tree-row.is-child.depth-1 {
    background: linear-gradient(90deg, rgba(37, 99, 235, 0.06) 0%, rgba(37, 99, 235, 0.015) 35%, transparent 85%) !important;
    border-left-color: rgba(37, 99, 235, 0.4);
  }
  /* Depth 2 Gradient (Sub-sub-processes) */
  .tree-row.is-child.depth-2 {
    background: linear-gradient(90deg, rgba(168, 85, 247, 0.06) 0%, rgba(168, 85, 247, 0.015) 35%, transparent 80%) !important;
    border-left-color: rgba(168, 85, 247, 0.35);
  }
  :global(html.light-mode) .tree-row.is-child.depth-2 {
    background: linear-gradient(90deg, rgba(147, 51, 234, 0.06) 0%, rgba(147, 51, 234, 0.015) 40%, transparent 85%) !important;
    border-left-color: rgba(147, 51, 234, 0.4);
  }
  /* Depth 3+ Gradient */
  .tree-row.is-child.depth-3 {
    background: linear-gradient(90deg, rgba(236, 72, 153, 0.06) 0%, rgba(236, 72, 153, 0.015) 40%, transparent 80%) !important;
    border-left-color: rgba(236, 72, 153, 0.35);
  }
  :global(html.light-mode) .tree-row.is-child.depth-3 {
    background: linear-gradient(90deg, rgba(219, 39, 119, 0.06) 0%, rgba(219, 39, 119, 0.015) 45%, transparent 85%) !important;
    border-left-color: rgba(219, 39, 119, 0.4);
  }
  /* Hover states for tree rows */
  .tree-row:hover {
    background: rgba(255, 255, 255, 0.04) !important;
  }
  :global(html.light-mode) .tree-row:hover {
    background: #F1F5F9 !important;
  }
  .tree-row.is-child:hover {
    background: linear-gradient(90deg, rgba(0, 218, 243, 0.1) 0%, rgba(255, 255, 255, 0.04) 40%, transparent 95%) !important;
  }
  :global(html.light-mode) .tree-row.is-child:hover {
    background: linear-gradient(90deg, rgba(37, 99, 235, 0.1) 0%, rgba(241, 245, 249, 0.8) 45%, transparent 95%) !important;
  }
  /* Tree Branch Elbow Connector & Guide Tracks */
  .tree-cell-wrapper {
    display: flex;
    flex-direction: column;
    transition: margin-left 0.15s ease;
  }
  .tree-indent-tracks {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    margin-right: 2px;
    flex-shrink: 0;
  }
  .tree-guide-vertical-bar {
    width: 2px;
    height: 16px;
    background: rgba(255, 255, 255, 0.18);
    border-radius: 1px;
    display: inline-block;
  }
  :global(html.light-mode) .tree-guide-vertical-bar {
    background: rgba(0, 0, 0, 0.2);
  }
  .tree-branch-guide {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    color: var(--color-accent);
    flex-shrink: 0;
  }
  .tree-branch-guide.active-elbow {
    background: rgba(0, 218, 243, 0.14);
    border-radius: 4px;
    padding: 2px 4px;
    border: 1px solid rgba(0, 218, 243, 0.3);
  }
  .depth-2 .tree-branch-guide.active-elbow {
    background: rgba(168, 85, 247, 0.14);
    border-color: rgba(168, 85, 247, 0.3);
    color: #C084FC;
  }
  .depth-3 .tree-branch-guide.active-elbow {
    background: rgba(236, 72, 153, 0.14);
    border-color: rgba(236, 72, 153, 0.3);
    color: #F472B6;
  }
  :global(html.light-mode) .tree-branch-guide.active-elbow {
    background: rgba(37, 99, 235, 0.1);
    border-color: rgba(37, 99, 235, 0.25);
    color: #2563EB;
  }
  :global(html.light-mode) .depth-2 .tree-branch-guide.active-elbow {
    background: rgba(147, 51, 234, 0.1);
    border-color: rgba(147, 51, 234, 0.25);
    color: #9333EA;
  }
  :global(html.light-mode) .depth-3 .tree-branch-guide.active-elbow {
    background: rgba(219, 39, 119, 0.1);
    border-color: rgba(219, 39, 119, 0.25);
    color: #DB2777;
  }
  :global(.branch-elbow-icon) {
    transform: translateY(-1px);
  }
  .child-proc-name {
    font-weight: 500;
    color: var(--color-text-primary);
  }
  .pid-text.parent-pid {
    font-weight: 700;
    color: var(--color-accent);
  }
  :global(html.light-mode) .pid-text.parent-pid {
    color: #2563EB;
  }
  .pid-text.child-pid {
    opacity: 0.75;
  }
  .tree-node-trigger {
    background: transparent;
    border: none;
    color: inherit;
    cursor: pointer;
    padding: 2px 6px 2px 2px;
    border-radius: 6px;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    transition: all 0.15s ease;
    text-align: left;
    outline: none;
  }
  .tree-node-trigger:hover {
    background: rgba(59, 130, 246, 0.12);
  }
  :global(html.light-mode) .tree-node-trigger:hover {
    background: rgba(37, 99, 235, 0.08);
  }
  .tree-node-trigger:hover .parent-proc-name {
    color: var(--color-accent);
    text-decoration: underline;
    text-underline-offset: 2px;
  }
  .tree-chevron-icon {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    color: var(--color-text-muted);
    transition: transform 0.2s cubic-bezier(0.16, 1, 0.3, 1), color 0.15s ease;
  }
  .tree-node-trigger:hover .tree-chevron-icon {
    color: var(--color-accent);
  }
  .tree-chevron-icon.is-expanded {
    transform: rotate(90deg);
  }
  .tree-child-badge {
    font-size: 10px;
    font-weight: 700;
    padding: 1px 6px;
    border-radius: 10px;
    background: rgba(255, 255, 255, 0.08);
    border: 1px solid var(--color-border);
    color: var(--color-text-muted);
    font-family: var(--font-mono);
  }
  .tree-node-trigger:hover .tree-child-badge {
    background: rgba(59, 130, 246, 0.2);
    border-color: rgba(59, 130, 246, 0.4);
    color: var(--color-accent);
  }
  :global(html.light-mode) .tree-child-badge {
    background: #E2E8F0;
    color: #475569;
    border-color: #CBD5E1;
  }
  .proc-row:hover {
    background: rgba(255, 255, 255, 0.04) !important;
  }
  :global(html.light-mode) .proc-row:hover {
    background: #F1F5F9 !important;
  }
  :global(html.light-mode) .table-toolbar {
    background: #F1F5F9;
    border-bottom: 1px solid #E2E8F0;
  }
  :global(html.light-mode) .search-box input {
    background: #FFFFFF;
    border: 1px solid #CBD5E1;
    color: #1E293B;
  }
  :global(html.light-mode) .search-box input::placeholder {
    color: #94A3B8;
  }
  :global(.process-table-wrap) {
    flex: 1;
    min-height: 0;
    overflow-y: auto !important;
  }
  :global(.process-table-wrap table thead) {
    position: sticky;
    top: 0;
    z-index: 20;
  }
  :global(.process-table-wrap table thead th) {
    position: sticky !important;
    top: 0 !important;
    z-index: 20 !important;
    background: var(--color-bg-card, #0B1726) !important;
  }
  :global(html.light-mode .process-table-wrap table thead th) {
    background: #EEF0F4 !important;
    color: #334155 !important;
    border-bottom: 1px solid #CBD5E1 !important;
  }
  .is-root td {
    opacity: 0.8;
  }
  .is-kernel td {
    opacity: 0.5;
  }
  .col-pid {
    width: 95px;
    font-family: var(--font-mono);
    color: var(--color-text-muted);
    user-select: text;
  }
  .pid-badge-container {
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }
  .pid-copy-btn {
    background: transparent;
    border: none;
    padding: 2px 4px;
    border-radius: 4px;
    cursor: pointer;
    color: var(--color-text-muted);
    opacity: 0;
    transition: opacity 0.15s ease, background 0.15s ease, color 0.15s ease;
    display: inline-flex;
    align-items: center;
    justify-content: center;
  }
  .proc-row:hover .pid-copy-btn,
  .pid-copy-btn:focus-visible {
    opacity: 0.7;
  }
  .pid-copy-btn:hover {
    opacity: 1 !important;
    background: rgba(0, 218, 243, 0.15);
    color: var(--color-accent);
  }
  :global(html.light-mode) .pid-copy-btn:hover {
    background: #EFF6FF;
    color: #2563EB;
  }
  :global(.pid-copied-icon) {
    color: var(--color-success) !important;
    opacity: 1 !important;
  }
  .col-name {
    min-width: 280px;
    max-width: 480px;
  }
  .col-user {
    width: 120px;
  }
  .col-cpu,
  .col-mem,
  .col-rss {
    width: 90px;
    font-family: var(--font-mono);
  }
  .col-actions {
    width: 60px;
    text-align: right;
  }
  .proc-name {
    font-weight: 600;
    color: var(--color-text-primary);
    margin-bottom: 2px;
  }
  .proc-cmd {
    font-size: 10px;
    color: var(--color-text-muted);
    font-family: var(--font-mono);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .user-badge {
    background: var(--color-bg-hover);
    padding: 2px 6px;
    border-radius: 4px;
    font-size: 11px;
  }
  .text-warn {
    color: var(--color-warning) !important;
    font-weight: 600;
  }
  .text-danger {
    color: var(--color-error) !important;
    font-weight: 600;
  }
  /* Subtle utilization tint behind the live numbers; zero stays neutral. */
  .col-cpu.util-cell {
    --util-tint: var(--color-info-muted);
  }
  .col-mem.util-cell {
    --util-tint: var(--color-warning-muted);
  }
  .util-cell {
    background-image: linear-gradient(to right, var(--util-tint, transparent) 0 var(--util-pct, 0%), transparent var(--util-pct, 0%));
    background-repeat: no-repeat;
  }
</style>
