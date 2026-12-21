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

  let { confirmDeleteRepo, confirmRemoveOwnerPackage, deleteBlockReason, editBaseurl = $bindable(), editGpgcheck = $bindable(), editMetalink = $bindable(), editMirrorlist = $bindable(), editName = $bindable(), editOpen = $bindable(), editPriority = $bindable(), ownerPackageActionLabel, ownerPackageRemovable, ownerPackageTip, saveRepo, saving, selectedRepo, speedResults, testSpeeds, testingSpeeds }: any = $props();
</script>

<!-- Edit Repository Drawer -->
<SideDrawer
  bind:isOpen={editOpen}
  title={selectedRepo ? `Repository — ${selectedRepo.name}` : 'Repository'}
  subtitle={selectedRepo?.id ?? ''}
  width="550px"
>
  {#snippet headerActions()}
    {#if selectedRepo}
      <Button
        variant="ghost"
        size="sm"
        style="color: var(--color-error);"
        onclick={() => selectedRepo!.deletable && confirmDeleteRepo(selectedRepo!)}
        disabled={!selectedRepo.deletable}
        title={selectedRepo.deletable ? 'Delete this repository' : deleteBlockReason(selectedRepo)}
      >
        <Trash2 size={14} /> Delete
      </Button>
      {#if selectedRepo && ownerPackageRemovable(selectedRepo)}
        <Button
          variant="ghost"
          size="sm"
          style="color: var(--color-error);"
          onclick={() => confirmRemoveOwnerPackage(selectedRepo!)}
          title={ownerPackageTip(selectedRepo.package_owner!)}
        >
          <Package size={14} /> {ownerPackageActionLabel}
        </Button>
      {/if}
      <Button variant="outline" size="sm" onclick={() => (editOpen = false)} disabled={saving}>
        Cancel
      </Button>
      <Button
        variant="primary"
        size="sm"
        onclick={saveRepo}
        disabled={saving || selectedRepo.system_owned || !editName.trim()}
      >
        {saving ? 'Saving…' : 'Save'}
      </Button>
    {/if}
  {/snippet}

  {#if selectedRepo}
    <div style="display:flex; flex-direction:column; gap:16px; flex:1;">

      <!-- Top info -->
      <div style="background:rgba(255,255,255,0.02); border:1px solid var(--color-border); border-radius:8px; padding:12px; font-size:12px;">
        <div style="display:flex; justify-content:space-between; gap:12px;">
          <span style="color:var(--color-text-muted); flex-shrink:0;">Config File</span>
          <code style="color:var(--color-text-secondary); text-overflow:ellipsis; overflow:hidden; white-space:nowrap; max-width:320px;" title={selectedRepo.file_path}>
            {selectedRepo.file_path}
          </code>
        </div>
      </div>

      <!-- Read-only notice for distribution-owned repositories -->
      {#if selectedRepo.system_owned}
        <div style="display:flex; align-items:flex-start; gap:8px; background:rgba(255,255,255,0.03); border:1px solid var(--color-border); border-radius:8px; padding:10px 12px; font-size:12px; color:var(--color-text-secondary);">
          <ShieldAlert size={15} style="color:var(--color-warning); flex-shrink:0; margin-top:1px;" />
          <span>
            This repository is provided by your distribution. Its file is read-only here, so the fields below cannot be changed. You can still enable or disable it from the repository list.
          </span>
        </div>
      {/if}

      <!-- Form Inputs -->
      <div style="display:flex; flex-direction:column; gap:12px;">
        <div>
          <label class="form-label" for="repo-name">Display Name</label>
          <input id="repo-name" class="input" type="text" bind:value={editName} disabled={selectedRepo.system_owned} />
        </div>

        <div>
          <label class="form-label" for="repo-baseurl">Base URL (Base Mirror URL)</label>
          <input id="repo-baseurl" class="input" type="text" bind:value={editBaseurl} placeholder="e.g. http://download.fedoraproject.org/pub/fedora/..." disabled={selectedRepo.system_owned} />
        </div>

        <div>
          <label class="form-label" for="repo-metalink">Metalink URL</label>
          <input id="repo-metalink" class="input" type="text" bind:value={editMetalink} placeholder="e.g. https://mirrors.fedoraproject.org/metalink?repo=..." disabled={selectedRepo.system_owned} />
        </div>

        <div>
          <label class="form-label" for="repo-mirrorlist">Mirrorlist URL</label>
          <input id="repo-mirrorlist" class="input" type="text" bind:value={editMirrorlist} placeholder="e.g. http://mirrors.fedoraproject.org/mirrorlist?repo=..." disabled={selectedRepo.system_owned} />
        </div>

        <div style="display:grid; grid-template-columns:1fr 1fr; gap:16px; align-items:center;">
          <div>
            <label class="form-label" for="repo-priority">Priority (1-99, lower is higher)</label>
            <input id="repo-priority" class="input" type="number" min="1" max="99" bind:value={editPriority} placeholder="99" disabled={selectedRepo.system_owned} />
          </div>

          <div style="display:flex; flex-direction:column; gap:4px; justify-content:center;">
            <span class="form-label">GPG Key Verification</span>
            <div style="display:flex; align-items:center; gap:8px;">
              <Toggle bind:checked={editGpgcheck} disabled={selectedRepo.system_owned} />
              <span style="font-size:13px; color:var(--color-text-secondary);">
                {editGpgcheck ? 'Enabled' : 'Disabled'}
              </span>
            </div>
          </div>
        </div>
      </div>

      <!-- Mirror Latency Speed Test Section -->
      <div class="card" style="padding:16px; display:flex; flex-direction:column; gap:12px; margin-top:8px;">
        <div style="display:flex; justify-content:space-between; align-items:center;">
          <h4 style="margin:0; font-size:14px; font-weight:600; color:var(--color-text-primary); display:flex; align-items:center; gap:6px;">
            <Activity size={16} style="color:var(--color-accent)" /> Mirror Speed Analyzer
          </h4>
          <Button variant="outline" size="sm" onclick={testSpeeds} disabled={testingSpeeds || (!editBaseurl && !editMetalink && !editMirrorlist)}>
            {#if testingSpeeds}
              <RefreshCw size={12} class="animate-spin-slow" /> Testing...
            {:else}
              Run speed test
            {/if}
          </Button>
        </div>

        {#if testingSpeeds}
          <div style="display:flex; align-items:center; justify-content:center; padding:12px; color:var(--color-text-muted); font-size:12px; gap:8px;">
            <RefreshCw size={14} class="animate-spin-slow" /> Pinging connection latency of available repository mirrors...
          </div>
        {:else if speedResults.length > 0}
          <div class="table-wrap" style="max-height:160px; overflow-y:auto; border-radius:6px;">
            <table>
              <thead>
                <tr>
                  <th>Mirror Host URL</th>
                  <th style="width:100px; text-align:center">Latency</th>
                </tr>
              </thead>
              <tbody>
                {#each speedResults as res, index}
                  <tr>
                    <td class="mono-col" style="max-width:280px; overflow:hidden; text-overflow:ellipsis; white-space:nowrap;" title={res.url}>
                      {res.url}
                    </td>
                    <td style="text-align:center">
                      {#if res.speed_ms !== null}
                        <span class="badge {index === 0 ? 'badge-success' : res.speed_ms < 150 ? 'badge-info' : 'badge-warning'}">
                          {res.speed_ms} ms
                        </span>
                      {:else}
                        <span class="badge badge-error">offline</span>
                      {/if}
                    </td>
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
        {:else}
          <div style="text-align:center; padding:8px; color:var(--color-text-muted); font-size:12px;">
            Run a speed test to evaluate mirror latencies and connection speeds.
          </div>
        {/if}
      </div>

    </div>
  {/if}
</SideDrawer>

<style>

.form-label {
    display: block;
    font-size: 12px;
    margin-bottom: 4px;
    color: var(--color-text-secondary);
    font-weight: 500;
  }
</style>
