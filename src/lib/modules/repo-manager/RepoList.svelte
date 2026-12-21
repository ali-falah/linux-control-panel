<script lang="ts">
  import SearchBar from '../../components/ui/SearchBar.svelte';
  import { tableFeatures } from '../../actions/tableFeatures';
  import Button from '../../components/ui/Button.svelte';
  import Input from '../../components/ui/Input.svelte';
  import Badge from '../../components/ui/Badge.svelte';
  import Table from '../../components/ui/Table.svelte';
  import Toggle from '../../components/ui/Toggle.svelte';
  import FilterChips from '../../components/ui/FilterChips.svelte';
  import EmptyState from '../../components/ui/EmptyState.svelte';

  import { invoke } from '@tauri-apps/api/core';
  import { RefreshCw, Plus, Database, Settings, Activity, ShieldAlert, AlertTriangle, CheckCircle2, Trash2, Zap, FileX, Power, Package } from '@lucide/svelte';
  import { uiStore } from '../../stores/ui.svelte.ts';
  import { statusStore } from '../../stores/status.svelte.ts';
  import PageHeader from '../../components/PageHeader.svelte';
  import SideDrawer from '../../components/SideDrawer.svelte';
  import KebabMenu from '../../components/KebabMenu.svelte';
  import ContextMenu, { type ContextMenuItem } from '../../components/ui/ContextMenu.svelte';
  import Skeleton from '../../components/Skeleton.svelte';
  import TabGroup from '../../components/ui/TabGroup.svelte';
  import CoprBrowser from '../CoprBrowser.svelte';
  import { portal } from '../../actions/portal.ts';

  let { ariaSort, cleanCacheForRepo, confirmDeleteRepo, confirmRemoveOwnerPackage, deleteBlockReason, filter, filteredRepos, getDiagnosticForRepo, loadError, loading, openEditDrawer, openRepoContextMenu, originBadge, ownerPackageActionLabel, ownerPackageRemovable, ownerPackageTip, repoSource, showAddDialog = $bindable(), sortAsc, sortBy, sortIndicator, sortKey, statusFilter, testSpeeds, toggleRepo, togglingId, visibleRepos }: any = $props();
</script>

  <!-- Repo List -->
  <div class="card repo-table-card" style="padding:0; flex:1; min-height:0; display:flex; flex-direction:column; overflow:hidden;">
    {#if loading}
      <div style="padding: 16px; display: flex; flex-direction: column; gap: 8px;">
        <Skeleton height="54px" borderRadius="8px" />
        <Skeleton height="54px" borderRadius="8px" />
        <Skeleton height="54px" borderRadius="8px" />
        <Skeleton height="54px" borderRadius="8px" />
        <Skeleton height="54px" borderRadius="8px" />
      </div>
    {:else if loadError}
      <EmptyState
        icon={Database}
        title="Repository list unavailable"
        description={loadError}
        style="border:none; background:transparent;"
      />
    {:else if filteredRepos.length === 0}
      <EmptyState
        icon={Database}
        title={filter
          ? 'No matching repositories'
          : statusFilter === 'errors'
            ? 'No repositories need attention'
            : statusFilter === 'disabled'
              ? 'No disabled repositories'
              : statusFilter === 'enabled'
                ? 'No enabled repositories'
                : 'No repositories reported'}
        description={filter
          ? 'Try a different name, ID, host or file path.'
          : statusFilter !== 'all'
            ? 'Nothing matches this filter right now.'
            : 'dnf5 reports no repositories on this system.'}
        actionLabel={!filter && statusFilter === 'all' ? 'Add Your First Repo' : ''}
        onAction={() => (showAddDialog = true)}
        style="border:none; background:transparent;"
      />
    {:else}
      <Table
        tableAction={tableFeatures}
        actionParams={{ sortable: false }}
        style="border:none; border-radius:0;"
      >
        <thead>
          <tr>
            <th
              style="width:36%"
              class:sort-asc={sortKey === 'name' && sortAsc}
              class:sort-desc={sortKey === 'name' && !sortAsc}
              aria-sort={ariaSort('name')}
            >
              <button type="button" class="th-sort-btn" onclick={() => sortBy('name')}>
                Repository <span class="sort-indicator">{sortIndicator('name')}</span>
              </button>
            </th>
            <th
              style="width:16%"
              class:sort-asc={sortKey === 'health' && sortAsc}
              class:sort-desc={sortKey === 'health' && !sortAsc}
              aria-sort={ariaSort('health')}
              title="Latency and reachability from the last Validate run"
            >
              <button type="button" class="th-sort-btn" onclick={() => sortBy('health')}>
                Health <span class="sort-indicator">{sortIndicator('health')}</span>
              </button>
            </th>
            <th
              style="width:28%"
              class:sort-asc={sortKey === 'source' && sortAsc}
              class:sort-desc={sortKey === 'source' && !sortAsc}
              aria-sort={ariaSort('source')}
            >
              <button type="button" class="th-sort-btn" onclick={() => sortBy('source')}>
                Source <span class="sort-indicator">{sortIndicator('source')}</span>
              </button>
            </th>
            <th
              style="width:10%; text-align:center"
              class:sort-asc={sortKey === 'enabled' && sortAsc}
              class:sort-desc={sortKey === 'enabled' && !sortAsc}
              aria-sort={ariaSort('enabled')}
            >
              <button type="button" class="th-sort-btn" style="justify-content:center" onclick={() => sortBy('enabled')}>
                Enabled <span class="sort-indicator">{sortIndicator('enabled')}</span>
              </button>
            </th>
            <!-- The floating density control of the shared Table sits in this
                 corner; the header keeps its label for screen readers only. -->
            <th style="width:10%; text-align:right" aria-label="Actions"></th>
          </tr>
        </thead>
        <tbody>
          {#each visibleRepos as repo (repo.id)}
            {@const diag = getDiagnosticForRepo(repo.id, repo.file_path)}
            {@const source = repoSource(repo)}
            {@const origin = originBadge(repo)}
            <tr oncontextmenu={(event) => openRepoContextMenu(event, repo)}>
              <td>
                <div class="repo-name" class:off={!repo.enabled} title={repo.name}>
                  <span class="repo-name-text">{repo.name}</span>
                  <Badge variant={origin.variant} title={origin.title}>
                    {origin.text}
                  </Badge>
                </div>
                <div class="repo-id" title={repo.file_path}>{repo.id}</div>
              </td>
              <td>
                {#if diag?.status === 'healthy'}
                  <Badge variant="success" title={`Mirror responding in ${diag.latency_ms} ms`}>
                    <CheckCircle2 size={11} /> {diag.latency_ms} ms
                  </Badge>
                {:else if diag?.status === 'slow'}
                  <Badge variant="warning" title={`${diag.error_message || 'Sluggish mirror'} (${diag.latency_ms} ms)`}>
                    <Zap size={11} /> {diag.latency_ms} ms slow
                  </Badge>
                {:else if diag?.status === 'unreachable'}
                  <Badge variant="error" title={diag.error_message || 'Host unreachable or HTTP error'}>
                    <AlertTriangle size={11} /> {diag.http_status ? `HTTP ${diag.http_status}` : 'Unreachable'}
                  </Badge>
                {:else if diag?.status === 'empty'}
                  <Badge variant="error" title="Empty 0-byte repository file">
                    <FileX size={11} /> Empty file
                  </Badge>
                {:else if diag?.status === 'corrupted'}
                  <Badge variant="error" title={diag.error_message || 'Corrupted repository metadata'}>
                    <ShieldAlert size={11} /> Corrupted
                  </Badge>
                {:else}
                  <span class="health-na" title="Run Validate to probe this mirror">—</span>
                {/if}
              </td>
              <td>
                <span class="repo-source" title={source.full}>{source.label}</span>
              </td>
              <td style="text-align:center">
                <!-- onclick (spread onto the button) replaces Toggle's own flip, so
                     the switch shows the state the backend confirmed, not an
                     optimistic guess that may be reverted on failure. -->
                <Toggle
                  checked={repo.enabled}
                  disabled={togglingId === repo.id}
                  title={`${repo.enabled ? 'Disable' : 'Enable'} ${repo.id}`}
                  onclick={() => toggleRepo(repo)}
                />
              </td>
              <td>
                <div class="row-actions">
                  <button
                    type="button"
                    class="action-btn"
                    aria-label={`Configure ${repo.id}`}
                    title="Configure repository"
                    onclick={() => openEditDrawer(repo)}
                  >
                    <Settings size={14} />
                  </button>
                  <KebabMenu align="right">
                    <button class="menu-item" onclick={() => openEditDrawer(repo)}>
                      <Settings size={14} /> Edit Configuration
                    </button>
                    <button class="menu-item" onclick={() => cleanCacheForRepo(repo.id)}>
                      <RefreshCw size={14} /> Clean Expired Cache
                    </button>
                    <button class="menu-item" onclick={() => { openEditDrawer(repo); testSpeeds(); }}>
                      <Activity size={14} /> Test Mirror Speeds
                    </button>
                    <div style="height:1px; background:var(--color-border); margin:4px 0;"></div>
                    <button
                      class="menu-item"
                      style="color: var(--color-error);"
                      onclick={() => repo.deletable && confirmDeleteRepo(repo)}
                      disabled={!repo.deletable}
                      title={repo.deletable ? 'Delete this repository' : deleteBlockReason(repo)}
                    >
                      <Trash2 size={14} /> Delete Repository
                    </button>
                    {#if ownerPackageRemovable(repo)}
                      <button
                        class="menu-item"
                        style="color: var(--color-error);"
                        onclick={() => confirmRemoveOwnerPackage(repo)}
                        title={ownerPackageTip(repo.package_owner!)}
                      >
                        <Package size={14} /> {ownerPackageActionLabel}
                      </button>
                    {/if}
                  </KebabMenu>
                </div>
              </td>
            </tr>
          {/each}
        </tbody>
      </Table>
      {/if}
  </div>

<style>

.repo-name {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    font-weight: 600;
    color: var(--color-text-primary);
  }
.repo-name.off {
    color: var(--color-text-muted);
  }
.repo-name-text {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
.repo-id {
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--color-text-muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
.repo-source {
    display: block;
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--color-text-secondary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
.row-actions {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 2px;
  }
.health-na {
    color: var(--color-text-muted);
  }
:global(.repo-table-card table) {
    table-layout: fixed;
    width: 100%;
  }
</style>
