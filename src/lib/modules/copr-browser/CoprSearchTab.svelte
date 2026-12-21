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

  let { disableRepo, enableRepo, enablingRepo, hasSearched = $bindable(), installedMap, loading, query = $bindable(), quickSearch, results = $bindable(), search }: any = $props();
</script>

    <!-- SEARCH COPRS VIEW -->
    <form class="copr-search-form" onsubmit={(e) => { e.preventDefault(); search(); }}>
      <SearchBar 
        bind:value={query} 
        placeholder="Search Copr projects (e.g. 'vscode', 'neovim', 'gaming', 'hyprland')…" 
        style="flex: 1;" 
      />
      <Button variant="primary" type="submit" disabled={loading || !query.trim()} style="height: 32px; padding: 0 16px;">
        {#if loading}
          <RefreshCw size={13} class="animate-spin-slow" /> <span>Searching…</span>
        {:else}
          <Search size={13} /> <span>Search</span>
        {/if}
      </Button>
    </form>

    {#if loading}
      <div style="padding:48px 32px;display:flex;flex-direction:column;align-items:center;justify-content:center;gap:16px;color:var(--color-text-muted)">
        <div style="position:relative; width:48px; height:48px; display:flex; align-items:center; justify-content:center; border-radius:50%; background:var(--color-bg-raised);">
          <RefreshCw size={24} class="animate-spin-slow" style="color:var(--color-accent)" />
        </div>
        <span style="font-weight:500">Searching Copr API…</span>
      </div>
    {:else if hasSearched && results.length === 0}
      <EmptyState 
        icon={LayoutGrid}
        title="No COPR Projects Found"
        description={`No Copr repositories matched "${query}". Try searching with alternate package names or broader terms.`}
        actionLabel="Clear Search"
        onAction={() => { query = ''; results = []; hasSearched = false; }}
      />
    {:else if results.length > 0}
      <div style="display:flex; align-items:center; justify-content:space-between; flex-shrink:0; margin-bottom:4px">
        <span style="font-size:13px; color:var(--color-text-muted); font-weight:500;">{results.length} project{results.length !== 1 ? 's' : ''} found</span>
      </div>
      <div class="copr-results-scroll">
        {#each results as project (project.full_name)}
          {@const sysRepo = installedMap.get(project.full_name.toLowerCase())}
          <div class="card animate-fade-slide copr-card">
            <div class="copr-header">
              <div class="copr-meta">
                <h3 class="copr-name">{project.full_name}</h3>
                {#if project.packages_count > 0}
                  <span class="badge badge-info">
                    <Package size={10} /> {project.packages_count} pkg{project.packages_count !== 1 ? 's' : ''}
                  </span>
                {/if}

                {#if sysRepo}
                  {#if sysRepo.enabled}
                    <span class="copr-active-badge">
                      <CheckCircle2 size={12} /> Active on System
                    </span>
                  {:else}
                    <span class="badge badge-muted" style="font-size:11px;">
                      ⚪ Disabled
                    </span>
                  {/if}
                {/if}
              </div>

              <!-- Context-Sensitive Single Action Button -->
              <div class="copr-actions">
                <button
                  type="button"
                  class="copr-btn copr-btn-link"
                  title="View on Copr project page"
                  onclick={() => open(`https://copr.fedorainfracloud.org/coprs/${project.full_name}/`)}
                >
                  <ExternalLink size={13} />
                </button>

                {#if sysRepo && sysRepo.enabled}
                  <!-- IF ENABLED ON SYSTEM: SHOW ONLY DISABLE BUTTON -->
                  <button
                    type="button"
                    class="copr-btn copr-btn-disable"
                    onclick={() => disableRepo(project.full_name)}
                    disabled={enablingRepo === project.full_name}
                  >
                    <Minus size={13} /> Disable
                  </button>
                {:else}
                  <!-- IF NOT ENABLED ON SYSTEM: SHOW ONLY ENABLE BUTTON -->
                  <button
                    type="button"
                    class="copr-btn copr-btn-enable"
                    onclick={() => enableRepo(project.full_name)}
                    disabled={enablingRepo === project.full_name}
                  >
                    <Plus size={13} /> Enable
                  </button>
                {/if}
              </div>
            </div>

            {#if project.description}
              <p class="copr-desc">{project.description}</p>
            {/if}

            {#if project.chroot_repos.length > 0}
              <div class="copr-chroots">
                {#each project.chroot_repos.slice(0, 6) as chroot}
                  <span class="badge badge-muted">{chroot}</span>
                {/each}
                {#if project.chroot_repos.length > 6}
                  <span class="badge badge-muted">+{project.chroot_repos.length - 6} more</span>
                {/if}
              </div>
            {/if}
          </div>
        {/each}
      </div>
    {:else}
      <div class="copr-initial-state">
        <EmptyState
          icon={Search}
          title="Search Copr Repositories"
          description="Find community-maintained RPM packages for tools, drivers, and development builds."
        />
        
        <div class="copr-suggestion-box">
          <span class="suggestion-label">Popular Searches:</span>
          <div class="suggestion-chips">
            {#each ['vscode', 'neovim', 'gaming', 'wine', 'docker', 'rust', 'mesa', 'hyprland'] as tag}
              <button type="button" class="copr-chip" onclick={() => quickSearch(tag)}>
                + {tag}
              </button>
            {/each}
          </div>
        </div>
      </div>
    {/if}

<style>

.copr-search-form {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    flex-shrink: 0;
  }
.copr-initial-state {
    display: flex;
    flex-direction: column;
    gap: 16px;
    align-items: center;
    width: 100%;
    margin-top: 12px;
  }
.copr-suggestion-box {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    background: var(--color-bg-card);
    border: 1px solid var(--color-border);
    padding: 12px 18px;
    border-radius: 10px;
    width: 100%;
    max-width: 540px;
    box-sizing: border-box;
  }
:global(html.light-mode) .copr-suggestion-box {
    background: #F8FAFC;
    border-color: #E2E8F0;
  }
.suggestion-label {
    font-size: 11px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--color-text-muted);
  }
.suggestion-chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    justify-content: center;
  }
.copr-chip {
    background: rgba(0, 218, 243, 0.08);
    border: 1px solid rgba(0, 218, 243, 0.2);
    color: var(--color-accent);
    padding: 4px 10px;
    border-radius: 6px;
    font-size: 11.5px;
    font-weight: 600;
    font-family: var(--font-mono);
    cursor: pointer;
    transition: all 0.15s ease;
  }
:global(html.light-mode) .copr-chip {
    background: #EFF6FF;
    border-color: #BFDBFE;
    color: #2563EB;
  }
.copr-chip:hover {
    background: var(--color-accent);
    color: #000000;
    transform: translateY(-1px);
  }
:global(html.light-mode) .copr-chip:hover {
    background: #2563EB;
    color: #FFFFFF;
  }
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
.copr-desc {
    font-size: 13px;
    color: var(--color-text-secondary);
    margin: 0 0 10px;
    line-height: 1.5;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
.copr-chroots {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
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
