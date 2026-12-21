<script lang="ts">
  import SearchBar from '../components/ui/SearchBar.svelte';
  import Button from '../components/ui/Button.svelte';
  import Input from '../components/ui/Input.svelte';
  import Card from '../components/ui/Card.svelte';
  import Badge from '../components/ui/Badge.svelte';
  import Table from '../components/ui/Table.svelte';
  import Toggle from '../components/ui/Toggle.svelte';

  import { invoke } from '@tauri-apps/api/core';
  import { LayoutGrid, Search, Plus, Minus, Package, ExternalLink, RefreshCw, CheckCircle2 } from '@lucide/svelte';
  import { open } from '@tauri-apps/plugin-shell';
  import { uiStore } from '../stores/ui.svelte.ts';
  import { statusStore } from '../stores/status.svelte.ts';
  import PageHeader from '../components/PageHeader.svelte';
  import EmptyState from '../components/ui/EmptyState.svelte';
  import CoprInstalledTab from './copr-browser/CoprInstalledTab.svelte';
  import CoprSearchTab from './copr-browser/CoprSearchTab.svelte';

  interface CoprProject {
    full_name: string;
    description: string;
    chroot_repos: string[];
    contact: string | null;
    homepage: string | null;
    instructions: string | null;
    packages_count: number;
  }

  interface SystemCoprRepo {
    copr_name: string;
    repo_id: string;
    name: string;
    enabled: boolean;
    file_path: string;
    baseurl: string;
  }

  let query = $state('');
  let results = $state<CoprProject[]>([]);
  let loading = $state(false);
  let enablingRepo = $state<string | null>(null);
  let hasSearched = $state(false);

  // System COPR tracking state
  let systemCoprs = $state<SystemCoprRepo[]>([]);
  let loadingSystemCoprs = $state(false);
  let activeSubTab = $state<'search' | 'installed'>('search');

  const installedMap = $derived(
    new Map(systemCoprs.map(c => [c.copr_name.toLowerCase(), c]))
  );

  async function loadSystemCoprs() {
    loadingSystemCoprs = true;
    try {
      systemCoprs = await invoke<SystemCoprRepo[]>('list_system_coprs');
    } catch (e) {
      console.error("Failed to list system COPRs", e);
    } finally {
      loadingSystemCoprs = false;
    }
  }

  $effect(() => {
    loadSystemCoprs();
  });

  async function search() {
    if (!query.trim()) return;
    loading = true;
    hasSearched = true;
    statusStore.setBusy(`Searching Copr for "${query}"…`);
    try {
      results = await invoke<CoprProject[]>('search_copr', { query: query.trim() });
      statusStore.setLastCommand(`copr search ${query}`, 0, true);
    } catch (e) {
      uiStore.addToast(`Copr search failed: ${e}`, 'error');
      statusStore.setLastCommand(`copr search ${query}`, 1, false);
    } finally {
      loading = false;
      statusStore.clearBusy();
    }
  }

  async function enableRepo(repoName: string) {
    enablingRepo = repoName;
    uiStore.confirm(
      'Enable Copr Repository',
      `Enable "${repoName}"?\n\nThis adds a third-party package repository using dnf (Copr) or add-apt-repository (PPA). A polkit authentication prompt will appear.\n\nWARNING: The repository's maintainers can distribute software that executes with root privileges when you install or update packages. Only enable sources you trust.`,
      async () => {
        statusStore.setBusy(`Enabling ${repoName}…`);
        try {
          await invoke('enable_copr', { repo: repoName });
          uiStore.addToast(`Copr repo "${repoName}" enabled`, 'success');
          statusStore.setLastCommand(`copr enable ${repoName}`, 0, true);
          await loadSystemCoprs();
        } catch (e) {
          uiStore.addToast(`Failed to enable repo: ${e}`, 'error');
          statusStore.setLastCommand(`copr enable ${repoName}`, 1, false);
        } finally {
          enablingRepo = null;
          statusStore.clearBusy();
        }
      }
    );
    enablingRepo = null;
  }

  async function disableRepo(repoName: string) {
    uiStore.confirm(
      'Disable Copr Repository',
      `Disable "${repoName}"?\n\nThis removes or disables the repository using dnf (Copr) or add-apt-repository (PPA). A polkit authentication prompt will appear.`,
      async () => {
        statusStore.setBusy(`Disabling ${repoName}…`);
        try {
          await invoke('disable_copr', { repo: repoName });
          uiStore.addToast(`Copr repo "${repoName}" disabled`, 'info');
          statusStore.setLastCommand(`copr disable ${repoName}`, 0, true);
          await loadSystemCoprs();
        } catch (e) {
          uiStore.addToast(`Failed to disable repo: ${e}`, 'error');
          statusStore.setLastCommand(`copr disable ${repoName}`, 1, false);
        } finally {
          statusStore.clearBusy();
        }
      },
      true
    );
  }

  interface Props {
    embedded?: boolean;
  }
  let { embedded = true }: Props = $props();

  function quickSearch(tag: string) {
    query = tag;
    search();
  }
</script>

<div class={embedded ? 'copr-tab-content' : 'module-page'} style={embedded ? '' : 'overflow-y: auto; padding-bottom: 24px;'}>
  {#if !embedded}
    <PageHeader title="Copr Browser" subtitle="Search and manage Fedora Copr repositories" />
  {/if}

  <!-- Sub-Tabs Navigation -->
  <div style="display:flex; align-items:center; justify-content:space-between; flex-shrink:0; border-bottom:1px solid var(--color-border); padding-bottom:8px; margin-bottom:4px;">
    <div style="display:flex; gap:8px;">
      <button 
        type="button" 
        class="copr-subtab-btn" 
        class:active={activeSubTab === 'search'} 
        onclick={() => activeSubTab = 'search'}
      >
        <Search size={13} /> Search COPR Repos
      </button>
      <button 
        type="button" 
        class="copr-subtab-btn" 
        class:active={activeSubTab === 'installed'} 
        onclick={() => activeSubTab = 'installed'}
      >
        <Package size={13} /> Installed on System ({systemCoprs.length})
      </button>
    </div>

    {#if activeSubTab === 'installed'}
      <button class="header-refresh-btn" onclick={loadSystemCoprs} disabled={loadingSystemCoprs}>
        <RefreshCw size={13} class={loadingSystemCoprs ? 'animate-spin-slow' : ''} /> Refresh
      </button>
    {/if}
  </div>

    {#if activeSubTab === 'installed'}
    <CoprInstalledTab
      bind:activeSubTab
      {disableRepo}
      {enableRepo}
      {enablingRepo}
      {loadSystemCoprs}
      {loadingSystemCoprs}
      {results}
      {search}
      {systemCoprs}
    />
  {:else}
    <CoprSearchTab
      {disableRepo}
      {enableRepo}
      {enablingRepo}
      bind:hasSearched
      {installedMap}
      {loading}
      bind:query
      {quickSearch}
      bind:results
      {search}
    />
  {/if}
</div>

<style>
.copr-tab-content {
    display: flex;
    flex-direction: column;
    gap: 12px;
    margin-top: 4px;
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    overflow-x: hidden;
    padding-right: 4px;
    padding-bottom: 24px;
  }
.copr-subtab-btn {
    padding: 6px 14px;
    background: transparent;
    border: none;
    border-radius: 6px;
    color: var(--color-text-muted);
    font-size: 12.5px;
    font-weight: 600;
    cursor: pointer;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    transition: all 0.2s;
  }
.copr-subtab-btn:hover {
    color: var(--color-text-primary);
    background: rgba(255, 255, 255, 0.05);
  }
.copr-subtab-btn.active {
    color: var(--color-accent);
    background: rgba(59, 130, 246, 0.12);
  }
</style>
