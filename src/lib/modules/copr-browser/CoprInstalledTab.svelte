<script lang="ts">
  import SearchBar from '../../components/ui/SearchBar.svelte';
  import Button from '../../components/ui/Button.svelte';
  import Input from '../../components/ui/Input.svelte';
  import Card from '../../components/ui/Card.svelte';
  import Badge from '../../components/ui/Badge.svelte';
  import Table from '../../components/ui/Table.svelte';
  import Toggle from '../../components/ui/Toggle.svelte';

  import { invoke } from '@tauri-apps/api/core';
  import { LayoutGrid, Search, Plus, Minus, Package, ExternalLink, RefreshCw, CheckCircle2 } from '@lucide/svelte';
  import { open } from '@tauri-apps/plugin-shell';
  import { uiStore } from '../../stores/ui.svelte.ts';
  import { statusStore } from '../../stores/status.svelte.ts';
  import PageHeader from '../../components/PageHeader.svelte';
  import EmptyState from '../../components/ui/EmptyState.svelte';

  let { activeSubTab = $bindable(), disableRepo, enableRepo, enablingRepo, loadSystemCoprs, loadingSystemCoprs, results, search, systemCoprs }: any = $props();
</script>

    <!-- INSTALLED COPRS VIEW -->
    {#if loadingSystemCoprs}
      <div style="padding:48px 32px;display:flex;flex-direction:column;align-items:center;justify-content:center;gap:16px;color:var(--color-text-muted)">
        <RefreshCw size={24} class="animate-spin-slow" style="color:var(--color-accent)" />
        <span style="font-weight:500">Checking system COPR repositories…</span>
      </div>
    {:else if systemCoprs.length === 0}
      <EmptyState 
        icon={Package}
        title="No COPR Repositories Installed"
        description="You do not have any community COPR repositories enabled on your system yet."
        actionLabel="Search COPR Repositories"
        onAction={() => activeSubTab = 'search'}
      />
    {:else}
      <div class="copr-results-scroll">
        {#each systemCoprs as sysRepo (sysRepo.repo_id)}
          <div class="card animate-fade-slide copr-card">
            <div class="copr-header">
              <div class="copr-meta">
                <h3 class="copr-name">{sysRepo.copr_name}</h3>
                {#if sysRepo.enabled}
                  <span class="copr-active-badge">
                    <CheckCircle2 size={12} /> Active on System
                  </span>
                {:else}
                  <span class="badge badge-muted" style="font-size:11px;">
                    ⚪ Disabled
                  </span>
                {/if}
              </div>

              <div class="copr-actions">
                <button
                  type="button"
                  class="copr-btn copr-btn-link"
                  title="View on Copr project page"
                  onclick={() => open(`https://copr.fedorainfracloud.org/coprs/${sysRepo.copr_name}/`)}
                >
                  <ExternalLink size={13} />
                </button>

                {#if sysRepo.enabled}
                  <button
                    type="button"
                    class="copr-btn copr-btn-disable"
                    onclick={() => disableRepo(sysRepo.copr_name)}
                    disabled={enablingRepo === sysRepo.copr_name}
                  >
                    <Minus size={13} /> Disable
                  </button>
                {:else}
                  <button
                    type="button"
                    class="copr-btn copr-btn-enable"
                    onclick={() => enableRepo(sysRepo.copr_name)}
                    disabled={enablingRepo === sysRepo.copr_name}
                  >
                    <Plus size={13} /> Enable
                  </button>
                {/if}
              </div>
            </div>

            <div style="font-size:11.5px; color:var(--color-text-muted); font-family:var(--font-mono); word-break:break-all;">
              Repo ID: {sysRepo.repo_id}
            </div>
          </div>
        {/each}
      </div>
    {/if}


<style>

.copr-results-scroll {
    display: flex;
    flex-direction: column;
    gap: 12px;
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding-right: 6px;
    padding-bottom: 24px;
  }
.copr-card {
    transition: border-color 0.2s, box-shadow 0.2s, transform 0.15s;
  }
.copr-card:hover {
    border-color: var(--color-border-hover);
    transform: translateY(-1px);
    box-shadow: 0 8px 24px rgba(0,0,0,0.2);
  }
.copr-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    margin-bottom: 8px;
  }
.copr-meta {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
    min-width: 0;
  }
.copr-name {
    font-size: 14px;
    font-weight: 600;
    color: var(--color-text-accent);
    margin: 0;
    font-family: var(--font-mono);
  }
.copr-active-badge {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 3px 9px;
    border-radius: 20px;
    font-size: 11px;
    font-weight: 600;
    background: rgba(16, 185, 129, 0.12);
    color: #10b981;
    border: 1px solid rgba(16, 185, 129, 0.3);
  }
:global(html.light-mode) .copr-active-badge {
    background: #ECFDF5;
    color: #059669;
    border-color: #6EE7B7;
  }
.copr-actions {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-shrink: 0;
  }
.copr-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    font-size: 12px;
    font-weight: 600;
    line-height: 1;
    box-sizing: border-box;
    /* Text and icon-only buttons share one height: the icon-only link button
       would otherwise be a couple of pixels shorter than Enable/Disable. */
    min-height: 32px;
    padding: 6px 14px;
    border-radius: 7px;
    cursor: pointer;
    transition: all 0.2s cubic-bezier(0.16, 1, 0.3, 1);
    outline: none;
    user-select: none;
  }
.copr-btn-link {
    background: var(--color-surface, rgba(255, 255, 255, 0.05));
    border: 1px solid var(--color-border);
    color: var(--color-text-secondary);
    width: 32px;
    padding: 0;
  }
.copr-btn-link:hover {
    background: rgba(59, 130, 246, 0.12);
    border-color: rgba(59, 130, 246, 0.4);
    color: #3b82f6;
    transform: translateY(-1px);
    box-shadow: 0 4px 12px rgba(59, 130, 246, 0.2);
  }
.copr-btn-disable {
    background: rgba(239, 68, 68, 0.08);
    border: 1px solid rgba(239, 68, 68, 0.28);
    color: #ef4444;
  }
:global(html.light-mode) .copr-btn-disable {
    background: #FEF2F2;
    border-color: #FCA5A5;
    color: #DC2626;
  }
.copr-btn-disable:hover {
    background: #EF4444 !important;
    border-color: #EF4444 !important;
    color: #FFFFFF !important;
    transform: translateY(-1.5px);
    box-shadow: 0 4px 14px rgba(239, 68, 68, 0.4);
  }
.copr-btn-enable {
    background: rgba(16, 185, 129, 0.1);
    border: 1px solid rgba(16, 185, 129, 0.3);
    color: #10b981;
  }
:global(html.light-mode) .copr-btn-enable {
    background: #ECFDF5;
    border-color: #6EE7B7;
    color: #059669;
  }
.copr-btn-enable:hover {
    background: #10B981 !important;
    border-color: #10B981 !important;
    color: #FFFFFF !important;
    transform: translateY(-1.5px);
    box-shadow: 0 4px 14px rgba(16, 185, 129, 0.4);
  }
</style>
