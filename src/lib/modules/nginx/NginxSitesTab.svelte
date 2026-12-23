<script lang="ts">
  import SearchBar from '../../components/ui/SearchBar.svelte';
  import FilterChips from '../../components/ui/FilterChips.svelte';
  import { tableFeatures } from '../../actions/tableFeatures';
  import Button from '../../components/ui/Button.svelte';
  import Table from '../../components/ui/Table.svelte';
  import Toggle from '../../components/ui/Toggle.svelte';
  import EmptyState from '../../components/ui/EmptyState.svelte';
  import {
    Server, Globe, FileCode, Trash2, Eye, EyeOff, Copy, Lock,
    BarChart2, Sparkles, ArrowUpRight
  } from '@lucide/svelte';
  import { uiStore } from '../../stores/ui.svelte.ts';
  import KebabMenu from '../../components/KebabMenu.svelte';
  import type { NginxSite, NginxSiteSortKey, Pm2ProxyItem } from './types';

  interface Props {
    confirmDeleteSite: (site: NginxSite) => void;
    filteredSites: NginxSite[];
    findPm2ForProxy?: (target: string) => Pm2ProxyItem | null;
    handleSiteContextMenu: (e: MouseEvent, site: NginxSite) => void;
    jumpToPm2Process?: (proc: Pm2ProxyItem) => void;
    jumpToSiteLogs: (site: NginxSite, mode?: 'logs' | 'analytics') => void;
    loadSites: () => void | Promise<void>;
    openCloneModal: (site: NginxSite) => void;
    openQuickSsl: (site: NginxSite) => void;
    openSiteInEditor: (site: NginxSite) => void;
    openSiteInspector: (site: NginxSite) => void;
    showNewSiteForm: boolean;
    siteAriaSort: (key: NginxSiteSortKey) => 'ascending' | 'descending' | 'none';
    siteSearchQuery: string;
    siteSortAsc: boolean;
    siteSortIndicator: (key: NginxSiteSortKey) => string;
    siteSortKey: NginxSiteSortKey;
    siteSourceCounts: Record<string, number>;
    siteSourceFilter: string;
    siteSourceFilters: ReadonlyArray<{ id: string; label: string }>;
    sites: NginxSite[];
    sitesError: string | null;
    sitesLoading: boolean;
    sortSitesBy: (key: NginxSiteSortKey) => void;
    toggleLoadingFor: string | null;
    toggleSite: (site: NginxSite) => void | Promise<void>;
    visibleSites: NginxSite[];
  }

  let { confirmDeleteSite, filteredSites, findPm2ForProxy, handleSiteContextMenu, jumpToPm2Process, jumpToSiteLogs, loadSites, openCloneModal, openQuickSsl, openSiteInEditor, openSiteInspector, showNewSiteForm = $bindable(), siteAriaSort, siteSearchQuery = $bindable(), siteSortAsc, siteSortIndicator, siteSortKey, siteSourceCounts, siteSourceFilter = $bindable(), siteSourceFilters, sites, sitesError, sitesLoading, sortSitesBy, toggleLoadingFor, toggleSite, visibleSites }: Props = $props();
</script>

        <div class="tab-section">


          {#if sitesLoading}
            <div class="center-state"><div class="spinner"></div></div>
          {:else if sitesError}
            <EmptyState
              icon={Server}
              title="Could not load site configurations"
              description={sitesError}
              actionLabel="Retry"
              onAction={loadSites}
            />
          {:else if sites.length === 0}
            <EmptyState
              icon={Globe}
              title="No site configurations found"
              description="Create a virtual host to serve a site, or add a reverse proxy for an app on this machine."
              actionLabel="New Site"
              onAction={() => (showNewSiteForm = true)}
            />
          {:else}
            <!-- Sites Toolbar -->
            <div class="sites-toolbar">
              <div class="sites-search-wrap">
                <SearchBar 
                  bind:value={siteSearchQuery} 
                  placeholder="Search sites by name, source, or path…" 
                />
              </div>
              <FilterChips
                options={siteSourceFilters.map((option: any) => ({ ...option, count: siteSourceCounts[option.id] }))}
                value={siteSourceFilter}
                onchange={(id) => (siteSourceFilter = id)}
                label="Filter sites by source"
              />
            </div>

            <Table
              tableAction={tableFeatures}
              actionParams={{ sortable: false }}
              class="sites-table"
              style="border:none; border-radius:0;"
            >
                <thead>
                  <tr>
                    <th
                      style="width:34%"
                      class:sort-asc={siteSortKey === 'name' && siteSortAsc}
                      class:sort-desc={siteSortKey === 'name' && !siteSortAsc}
                      aria-sort={siteAriaSort('name')}
                    >
                      <button type="button" class="th-sort-btn" onclick={() => sortSitesBy('name')}>
                        Site &amp; Routing <span class="sort-indicator">{siteSortIndicator('name')}</span>
                      </button>
                    </th>
                    <th
                      style="width:16%"
                      class:sort-asc={siteSortKey === 'ports' && siteSortAsc}
                      class:sort-desc={siteSortKey === 'ports' && !siteSortAsc}
                      aria-sort={siteAriaSort('ports')}
                    >
                      <button type="button" class="th-sort-btn" onclick={() => sortSitesBy('ports')}>
                        Ports &amp; SSL <span class="sort-indicator">{siteSortIndicator('ports')}</span>
                      </button>
                    </th>
                    <th style="width:10%">Source</th>
                    <th
                      style="width:12%"
                      class:sort-asc={siteSortKey === 'status' && siteSortAsc}
                      class:sort-desc={siteSortKey === 'status' && !siteSortAsc}
                      aria-sort={siteAriaSort('status')}
                    >
                      <button type="button" class="th-sort-btn" onclick={() => sortSitesBy('status')}>
                        Status <span class="sort-indicator">{siteSortIndicator('status')}</span>
                      </button>
                    </th>
                    <th style="width:18%">Configuration Path</th>
                    <!-- The table density control floats in this corner; the label stays for screen readers. -->
                    <th style="width:10%; text-align:right" aria-label="Actions"></th>
                  </tr>
                </thead>
                <tbody>
                  {#if filteredSites.length === 0}
                    <tr>
                      <td colspan="6" style="text-align:center; padding:32px; color:var(--color-text-muted);">
                        No sites matching "{siteSearchQuery}"
                      </td>
                    </tr>
                  {:else}
                    {#each visibleSites as site}
                      <tr class="site-row" oncontextmenu={(e) => handleSiteContextMenu(e, site)}>
                        <!-- Column 1: Site Name & Routing -->
                        <td class="site-name-cell-wrapper">
                          <div style="display:flex; flex-direction:column; gap:4px;">
                            <button 
                              type="button" 
                              class="site-name-btn" 
                              onclick={() => openSiteInEditor(site)} 
                              title="Open {site.name} in Config Editor"
                            >
                              <div class="site-name-icon-box">
                                <Globe size={14} class="site-name-icon" />
                              </div>
                              <div class="site-name-info">
                                <span class="site-name-title">{site.name}</span>
                              </div>
                            </button>

                            <!-- Detected Domains & Proxy Targets -->
                            {#if (site.domains && site.domains.length > 0) || (site.proxies && site.proxies.length > 0)}
                              <div class="site-routing-tags">
                                {#if site.domains}
                                  {#each site.domains as dom}
                                    <span class="site-meta-pill domain" title={`Server name: ${dom}`}>
                                      <Globe size={10} />
                                      <span>{dom}</span>
                                    </span>
                                  {/each}
                                {/if}
                                {#if site.proxies}
                                  {#each site.proxies as prx}
                                    {@const pm2Match = findPm2ForProxy ? findPm2ForProxy(prx) : null}
                                    {#if pm2Match}
                                      <button
                                        type="button"
                                        class="site-meta-pill proxy pm2-linked"
                                        title={`Open PM2 app "${pm2Match.name}" (${pm2Match.status})`}
                                        onclick={() => jumpToPm2Process?.(pm2Match)}
                                      >
                                        <span class="pm2-link-dot {pm2Match.status}"></span>
                                        <span>{prx} · {pm2Match.name}</span>
                                        <ArrowUpRight size={10} />
                                      </button>
                                    {:else}
                                      <span class="site-meta-pill proxy" title={`Proxy target: ${prx}`}>
                                        <ArrowUpRight size={10} />
                                        <span>{prx}</span>
                                      </span>
                                    {/if}
                                  {/each}
                                {/if}
                              </div>
                            {/if}
                          </div>
                        </td>

                        <!-- Column 2: Ports & SSL -->
                        <td>
                          <div class="site-ports-cell">
                            {#if site.ports && site.ports.length > 0}
                              {#each site.ports as p}
                                <span class="port-badge {p === '443' || site.has_ssl ? 'ssl' : 'plain'}">
                                  {#if p === '443' || site.has_ssl}
                                    <Lock size={10} />
                                  {/if}
                                  <span>{p}</span>
                                </span>
                              {/each}
                            {:else}
                              <span class="port-badge plain">80</span>
                            {/if}

                            {#if !site.has_ssl}
                              <Button
                                variant="outline"
                                size="xs"
                                onclick={() => openQuickSsl(site)}
                                title="Issue an automated Let's Encrypt certificate with Certbot"
                              >
                                <Lock size={11} /> SSL
                              </Button>
                            {/if}
                          </div>
                        </td>

                        <!-- Column 3: Source -->
                        <td><span class="badge badge-muted">{site.source}</span></td>

                        <!-- Column 4: Status -->
                        <td>
                          <Toggle
                            checked={site.enabled}
                            disabled={toggleLoadingFor === site.name}
                            title={`${site.enabled ? 'Disable' : 'Enable'} ${site.name}`}
                            onclick={() => toggleSite(site)}
                          />
                        </td>

                        <!-- Column 5: Path -->
                        <td>
                          <div 
                            class="site-path-wrap" 
                            title="Click to copy path" 
                            role="button"
                            tabindex="0"
                            onclick={() => { navigator.clipboard.writeText(site.path); uiStore.addToast('Copied site path', 'info'); }}
                            onkeydown={(e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); navigator.clipboard.writeText(site.path); uiStore.addToast('Copied site path', 'info'); } }}
                          >
                            <code class="path-code">{site.path}</code>
                            <Copy size={11} class="path-copy-icon" />
                          </div>
                        </td>

                        <!-- Column 6: Actions -->
                        <td style="text-align: right;">
                          <div class="row-actions" style="justify-content: flex-end;">
                            <KebabMenu align="right" title={`Actions for ${site.name}`}>
                              <button class="menu-item" onclick={() => openSiteInspector(site)}>
                                <Eye size={13} />
                                <span>Quick Inspect</span>
                              </button>

                              <button class="menu-item" onclick={() => openSiteInEditor(site)}>
                                <FileCode size={13} />
                                <span>Edit in Full Editor</span>
                              </button>

                              <button class="menu-item" onclick={() => openCloneModal(site)}>
                                <Copy size={13} />
                                <span>Clone / Duplicate Site</span>
                              </button>

                              <button class="menu-item" onclick={() => jumpToSiteLogs(site, 'analytics')}>
                                <BarChart2 size={13} />
                                <span>View Logs &amp; Analytics</span>
                              </button>

                              {#if !site.has_ssl}
                                <button class="menu-item" onclick={() => openQuickSsl(site)}>
                                  <Sparkles size={13} class="text-accent" />
                                  <span>Issue Let's Encrypt SSL</span>
                                </button>
                              {/if}

                              {#if site.source === 'sites-available' || site.source === 'conf.d'}
                                <button 
                                  class="menu-item" 
                                  onclick={() => toggleSite(site)}
                                  disabled={toggleLoadingFor === site.name}
                                >
                                  {#if site.enabled}
                                    <EyeOff size={13} />
                                    <span>Disable Site</span>
                                  {:else}
                                    <Eye size={13} />
                                    <span>Enable Site</span>
                                  {/if}
                                </button>
                              {/if}

                              <button 
                                class="menu-item" 
                                onclick={() => { navigator.clipboard.writeText(site.path); uiStore.addToast('Copied site path to clipboard', 'info'); }}
                              >
                                <Copy size={13} />
                                <span>Copy File Path</span>
                              </button>

                              <div style="height:1px; background:var(--color-border); margin:4px 0;"></div>

                              <button 
                                class="menu-item danger" 
                                onclick={() => confirmDeleteSite(site)}
                              >
                                <Trash2 size={13} />
                                <span>Delete Site</span>
                              </button>
                            </KebabMenu>
                          </div>
                        </td>
                      </tr>
                    {/each}
                  {/if}
                </tbody>
            </Table>
          {/if}
        </div>

      <!-- ══ CONFIG EDITOR ══════════════════════════════════════════════════ -->

<style>
.tab-section { padding: 0; display: flex; flex-direction: column; gap: 16px; }
.spinner {
    width: 24px; height: 24px;
    border: 2px solid var(--color-border);
    border-top-color: var(--color-accent);
    border-radius: 50%;
    animation: spin 0.8s linear infinite;
  }
.center-state {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 12px;
    padding: 48px;
    color: var(--color-text-muted);
  }
.row-actions { display: flex; gap: 6px; }
.sites-toolbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    margin-bottom: 14px;
    flex-wrap: wrap;
  }
.sites-search-wrap {
    flex: 1;
    min-width: 260px;
    max-width: 480px;
  }
.site-row {
    transition: background 0.15s ease, transform 0.1s ease;
  }
.site-row:hover {
    background: var(--color-bg-hover);
  }
.site-name-cell-wrapper {
    min-width: 180px;
  }
.site-name-btn {
    display: inline-flex;
    align-items: center;
    gap: 10px;
    background: transparent;
    border: none;
    padding: 2px 4px;
    border-radius: 6px;
    cursor: pointer;
    text-align: left;
    color: var(--color-text-primary);
    transition: all 0.15s ease;
  }
.site-name-icon-box {
    width: 28px;
    height: 28px;
    border-radius: 6px;
    background: rgba(0, 218, 243, 0.08);
    border: 1px solid rgba(0, 218, 243, 0.18);
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--color-accent);
    flex-shrink: 0;
    transition: all 0.15s ease;
  }
.site-name-title {
    font-weight: 600;
    font-size: 13px;
    color: var(--color-text-primary);
    transition: color 0.15s ease;
  }
.site-row:hover .site-name-title {
    color: var(--color-accent);
  }
.site-path-wrap {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 3px 8px;
    border-radius: 5px;
    cursor: pointer;
    transition: all 0.15s ease;
  }
.site-path-wrap:hover {
    background: rgba(0, 218, 243, 0.08);
  }
.site-path-wrap:hover .path-code {
    color: var(--color-accent);
  }
:global(.path-copy-icon) { color: var(--color-text-muted); opacity: 0; transition: opacity 0.15s ease, color 0.15s ease; }
.site-row:hover :global(.path-copy-icon) {
    opacity: 0.7;
  }
.site-path-wrap:hover :global(.path-copy-icon) {
    opacity: 1;
    color: var(--color-accent);
  }
.site-routing-tags {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    margin-top: 2px;
  }
.site-meta-pill {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    max-width: 260px;
    padding: 2px 8px;
    border-radius: 999px;
    font-size: 10.5px;
    font-family: var(--font-mono);
    line-height: 1.35;
    font-weight: 500;
    background: var(--color-bg-raised);
    border: 1px solid var(--color-border);
    color: var(--color-text-secondary);
    overflow: hidden;
  }
.site-meta-pill > span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
.site-meta-pill.domain {
    color: var(--color-text-accent);
  }
.site-meta-pill.proxy {
    color: var(--color-text-secondary);
  }
.site-meta-pill.pm2-linked {
    cursor: pointer;
    border-color: color-mix(in srgb, var(--color-accent) 35%, var(--color-border));
    color: var(--color-text-primary);
    transition: border-color 0.15s ease, background 0.15s ease;
  }
.site-meta-pill.pm2-linked:hover {
    border-color: var(--color-accent);
    background: var(--color-bg-hover);
  }
.pm2-link-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    flex-shrink: 0;
    background: var(--color-text-muted);
  }
.pm2-link-dot.online { background: var(--color-success); }
.pm2-link-dot.errored { background: var(--color-error); }
.site-ports-cell {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
  }
.port-badge {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 2px 7px;
    border-radius: 5px;
    font-size: 11px;
    font-family: var(--font-mono);
    font-weight: 600;
  }
.port-badge.plain {
    background: var(--color-bg-raised);
    color: var(--color-text-secondary);
    border: 1px solid var(--color-border);
  }
.port-badge.ssl {
    background: rgba(16, 185, 129, 0.1);
    color: var(--color-success);
    border: 1px solid rgba(16, 185, 129, 0.25);
  }
.path-code { font-size: 11px; color: var(--color-text-muted); font-family: var(--font-mono); }
@keyframes pulse {0%, 100% { opacity: 1; transform: scale(1); }50% { opacity: 0.5; transform: scale(0.9); }
}
</style>
