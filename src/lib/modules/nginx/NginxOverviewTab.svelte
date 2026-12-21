<script lang="ts">
  import SearchBar from '../../components/ui/SearchBar.svelte';
  import FilterChips from '../../components/ui/FilterChips.svelte';
  import Select from '../../components/ui/Select.svelte';
  import TabGroup from '../../components/ui/TabGroup.svelte';
  import { untrack } from 'svelte';
  import { tableFeatures } from '../../actions/tableFeatures';
  import Button from '../../components/ui/Button.svelte';
  import Input from '../../components/ui/Input.svelte';
  import Card from '../../components/ui/Card.svelte';
  import Badge from '../../components/ui/Badge.svelte';
  import Table from '../../components/ui/Table.svelte';
  import Toggle from '../../components/ui/Toggle.svelte';
  import DatePicker from '../../components/ui/DatePicker.svelte';
  import ContextMenu from '../../components/ui/ContextMenu.svelte';
  import EmptyState from '../../components/ui/EmptyState.svelte';

  import { invoke } from '@tauri-apps/api/core';
  import { open as openDialog } from '@tauri-apps/plugin-dialog';
  import { 
    Server, Activity, Globe, FileCode, FolderOpen, FileText, Shield, 
    Play, Square, RotateCcw, RefreshCw, CheckCircle, XCircle, AlertTriangle, ShieldAlert,
    Plus, Trash2, Eye, EyeOff, Upload, FolderPlus, Edit3, Download, Copy, ListFilter, 
    ChevronRight, ChevronDown, Lock, Clock, ArchiveRestore, Save, BarChart2, 
    TerminalSquare, Filter, Search, Sparkles, Bot, Zap, TrendingUp, Radio, HardDrive, Compass, Layers, PieChart, ArrowUpRight, WrapText
  } from '@lucide/svelte';
  import type { LucideIcon } from '@lucide/svelte';
  import { uiStore } from '../../stores/ui.svelte.ts';
  import { statusStore } from '../../stores/status.svelte.ts';
  import { aiStore } from '../../stores/aiStore.svelte.ts';
  import PageHeader from '../../components/PageHeader.svelte';
  import SideDrawer from '../../components/SideDrawer.svelte';
  import KebabMenu from '../../components/KebabMenu.svelte';
  import ConfigDiffModal from '../../components/ConfigDiffModal.svelte';
  import { portal } from '../../actions/portal.ts';

  

  let { activeTab = $bindable(), detectedOverviewPorts, firstTestError, hasCertbot, installInfo, loadServiceStatus, loadSites, loadStats, loadTestResult, newSite = $bindable(), nginxServiceActions, requestServiceAction, runTest, serviceLoading, serviceStatus, showNewSiteForm = $bindable(), sites, sitesLoading, sslCerts, stats, statsLoading, testAndReload, testLoading, testResult, totalProxiesCount }: any = $props();
</script>

        <div class="tab-section overview-section" style="display:flex; flex-direction:column; gap:14px;">
          <!-- Top Action Ribbon -->
          <div class="ov-action-ribbon">
            <div class="ov-ribbon-left">
              <div class="ov-service-pill {serviceStatus?.active ? 'active' : 'inactive'}">
                <span class="status-dot {serviceStatus?.active ? 'dot-active' : 'dot-inactive'}"></span>
                <span style="font-weight:600; font-size:12.5px;">
                  {serviceStatus?.active ? 'Nginx Active & Serving Traffic' : 'Nginx Service Stopped'}
                </span>
                {#if serviceStatus?.since}
                  <span class="ov-uptime-tag">Started: {serviceStatus.since}</span>
                {/if}
              </div>
            </div>

            <div class="ov-ribbon-right">
              <Button 
                variant="primary" 
                class="btn-sm" 
                onclick={testAndReload} 
                disabled={testLoading || serviceLoading} 
                title="Test configuration syntax with nginx -t and safely reload service"
              >
                {#if testLoading}
                  <div class="spinner-sm"></div>
                {:else}
                  <Zap size={13} />
                {/if}
                <span>Test &amp; Reload Safe</span>
              </Button>

              <Button 
                variant="outline" 
                class="btn-sm" 
                onclick={() => { activeTab = 'sites'; showNewSiteForm = true; }}
                title="Create a new virtual host"
              >
                <Plus size={13} />
                <span>New Site</span>
              </Button>

              <Button 
                variant="outline" 
                class="btn-sm" 
                onclick={() => { newSite.is_proxy = true; activeTab = 'sites'; showNewSiteForm = true; }}
                title="Create a reverse proxy config"
              >
                <ArrowUpRight size={13} />
                <span>New Proxy</span>
              </Button>

              <Button 
                variant="outline" 
                class="btn-sm" 
                onclick={() => Promise.all([loadServiceStatus(), loadTestResult(), loadStats(), loadSites()])}
                title="Refresh all overview statistics"
                disabled={serviceLoading || testLoading || sitesLoading || statsLoading}
              >
                <RefreshCw size={13} class={serviceLoading || testLoading || sitesLoading || statsLoading ? 'animate-spin-slow' : ''} />
                <span>Refresh</span>
              </Button>
            </div>
          </div>

          <!-- Hero 2-Column Grid -->
          <div class="overview-grid">
            <!-- Card 1: Service Lifecycle -->
            <div class="card ov-card">
              <div class="ov-card-header">
                <div class="ov-card-title">
                  <Activity size={16} class="text-accent" />
                  <span>Service Control</span>
                </div>
                <span class="badge {serviceStatus?.active ? 'badge-success' : 'badge-error'}">
                  {serviceStatus ? `${serviceStatus.status} (${serviceStatus.sub_state})` : 'Checking…'}
                </span>
              </div>

              <div class="service-control-body">
                <p class="ov-since" style="margin-bottom: 12px;">
                  systemd service: <code>nginx.service</code>
                  {#if serviceStatus?.since}
                    • Uptime: <strong>{serviceStatus.since}</strong>
                  {/if}
                </p>

                <div class="service-btns">
                  {#each nginxServiceActions as { action, label, danger, icon: Icon }}
                    {@const wrongState =
                      (action === 'start' && serviceStatus?.active) ||
                      (action === 'stop' && !serviceStatus?.active) ||
                      (action === 'reload' && !serviceStatus?.active)}
                    <Button
                      variant={danger ? 'danger' : 'outline'}
                      class="btn-sm"
                      onclick={() => requestServiceAction(action)}
                      disabled={serviceLoading || wrongState}
                      title={action === 'start' && serviceStatus?.active
                        ? 'nginx is already running'
                        : action === 'stop' && !serviceStatus?.active
                          ? 'nginx is already stopped'
                          : action === 'reload' && !serviceStatus?.active
                            ? 'Start nginx before reloading it'
                            : `${label} nginx`}
                      id={`nginx-svc-${action}`}
                    >
                      {#if serviceLoading}
                        <div class="spinner-sm"></div>
                      {:else}
                        <Icon size={12} />
                      {/if}
                      <span>{label}</span>
                    </Button>
                  {/each}
                </div>
              </div>
            </div>

            <!-- Card 2: Configuration Syntax Test (nginx -t) -->
            <div class="card ov-card">
              <div class="ov-card-header">
                <div class="ov-card-title">
                  <TerminalSquare size={16} class="text-accent" />
                  <span>Config Test (nginx -t)</span>
                </div>
                <Button 
                  variant="outline" 
                  class="btn-sm" 
                  onclick={runTest} 
                  disabled={testLoading} 
                  id="nginx-run-test"
                  title="Run nginx -t syntax validation without dialog"
                >
                  {#if testLoading}
                    <div class="spinner-sm"></div>
                  {:else}
                    <RefreshCw size={12} />
                  {/if}
                  <span>Run Test</span>
                </Button>
              </div>

              {#if testResult}
                {@const needsAdmin = !testResult.passed && testResult.needs_admin}
                {@const firstError = !testResult.passed && !needsAdmin ? firstTestError(testResult.output) : ''}
                <div class="test-result {testResult.passed ? 'test-pass' : needsAdmin ? 'test-warn' : 'test-fail'}">
                  {#if testResult.passed}
                    <CheckCircle size={17} /> <span>Configuration Syntax OK</span>
                  {:else if needsAdmin}
                    <ShieldAlert size={17} /> <span>Test needs administrator mode</span>
                  {:else}
                    <XCircle size={17} /> <span>Configuration Syntax Error</span>
                  {/if}
                  <span style="margin-left:auto; font-size:11px; opacity:0.8; font-weight:normal;">{testResult.timestamp}</span>
                </div>

                {#if firstError}
                  <div class="test-result test-fail test-first-error">
                    <AlertTriangle size={15} style="flex-shrink:0;" />
                    <span>{firstError}</span>
                  </div>
                {/if}

                {#if testResult.output && testResult.output.trim()}
                  <div class="test-output-wrap">
                    <div class="inspect-toolbar test-output-bar">
                      <span class="inspect-label">Raw output</span>
                      <button 
                        type="button" 
                        class="inspect-copy-icon-btn" 
                        onclick={() => { navigator.clipboard.writeText(testResult!.output); uiStore.addToast('Copied test output', 'info'); }}
                        title="Copy test output"
                      >
                        <Copy size={12} />
                      </button>
                    </div>
                    <pre class="test-output">{testResult.output}</pre>
                  </div>
                {/if}
              {:else}
                <p class="ov-since">Click "Run Test" to validate configuration syntax.</p>
              {/if}
            </div>
          </div>

          <!-- Middle 3-Column Metrics Grid -->
          <div class="overview-tri-grid">
            <!-- Tri 1: Virtual Hosts & Routing -->
            <div class="card ov-card">
              <div class="ov-card-header">
                <div class="ov-card-title">
                  <Globe size={15} class="text-accent" />
                  <span>Virtual Hosts</span>
                </div>
                <button type="button" class="ov-link-btn" onclick={() => activeTab = 'sites'}>
                  <span>Manage</span>
                  <ArrowUpRight size={12} />
                </button>
              </div>

              <div class="stats-grid">
                <div class="stat-item">
                  <span class="stat-value">{stats?.sites_available ?? sites.length}</span>
                  <span class="stat-label">Total</span>
                </div>
                <div class="stat-item stat-enabled">
                  <span class="stat-value">{stats?.sites_enabled ?? sites.filter((s: any) => s.enabled).length}</span>
                  <span class="stat-label">Active</span>
                </div>
                <div class="stat-item stat-disabled">
                  <span class="stat-value">{stats?.sites_disabled ?? sites.filter((s: any) => !s.enabled).length}</span>
                  <span class="stat-label">Disabled</span>
                </div>
              </div>

              <div style="display:flex; align-items:center; gap:6px; flex-wrap:wrap; margin-top:4px;">
                <span style="font-size:11px; color:var(--color-text-muted); font-weight:600;">Ports:</span>
                {#each detectedOverviewPorts as p}
                  <span class="port-badge {p === '443' ? 'ssl' : 'plain'}">{p}</span>
                {/each}
                {#if totalProxiesCount > 0}
                  <span class="site-meta-pill proxy" style="margin-left:auto;">
                    <ArrowUpRight size={10} /> {totalProxiesCount} Prox{totalProxiesCount > 1 ? 'ies' : 'y'}
                  </span>
                {/if}
              </div>
            </div>

            <!-- Tri 2: SSL & Encryption -->
            <div class="card ov-card">
              <div class="ov-card-header">
                <div class="ov-card-title">
                  <Lock size={15} class="text-accent" />
                  <span>SSL &amp; Security</span>
                </div>
                <button type="button" class="ov-link-btn" onclick={() => activeTab = 'ssl'}>
                  <span>View Certs</span>
                  <ArrowUpRight size={12} />
                </button>
              </div>

              <div style="display:flex; flex-direction:column; gap:8px;">
                <div style="display:flex; align-items:center; justify-content:space-between;">
                  <span style="font-size:12px; color:var(--color-text-secondary);">Certbot Engine</span>
                  <span class="badge {hasCertbot ? 'badge-success' : 'badge-warning'}">
                    {hasCertbot ? '✓ Ready' : '⚠ Not Installed'}
                  </span>
                </div>

                <div style="display:flex; align-items:center; justify-content:space-between;">
                  <span style="font-size:12px; color:var(--color-text-secondary);">Managed Certificates</span>
                  <span style="font-weight:600; font-size:12.5px; color:var(--color-text-primary);">{sslCerts.length} active</span>
                </div>

                {#if !hasCertbot}
                  <div style="display:flex; align-items:center; justify-content:space-between; background:var(--color-bg-base); border:1px solid var(--color-border); border-radius:6px; padding:6px 10px; margin-top:2px;">
                    <code style="font-family:var(--font-mono); font-size:10.5px; color:var(--color-accent); overflow:hidden; text-overflow:ellipsis; white-space:nowrap;">sudo dnf install certbot python3-certbot-nginx</code>
                    <button 
                      type="button" 
                      class="inspect-copy-icon-btn" 
                      onclick={() => { navigator.clipboard.writeText('sudo dnf install certbot python3-certbot-nginx'); uiStore.addToast('Copied installation command', 'info'); }}
                      title="Copy install command"
                    >
                      <Copy size={12} />
                    </button>
                  </div>
                {:else}
                  <div class="ov-ssl-ok-note">
                    <CheckCircle size={13} class="text-success" />
                    <span>Automatic HTTPS &amp; renewal engine ready</span>
                  </div>
                {/if}
              </div>
            </div>

            <!-- Tri 3: Engine & System Paths -->
            <div class="card ov-card">
              <div class="ov-card-header">
                <div class="ov-card-title">
                  <Server size={15} class="text-accent" />
                  <span>Environment Paths</span>
                </div>
                {#if installInfo.version}
                  <span class="version-display" style="padding:2px 8px; font-size:11px;">{installInfo.version}</span>
                {/if}
              </div>

              <div class="ov-env-list">
                <div class="ov-env-item">
                  <span class="ov-env-label">Main Config:</span>
                  <button type="button" class="ov-env-btn" onclick={() => activeTab = 'editor'}>
                    <FileCode size={11} />
                    <code>/etc/nginx/nginx.conf</code>
                  </button>
                </div>

                <div class="ov-env-item">
                  <span class="ov-env-label">Web Root:</span>
                  <button type="button" class="ov-env-btn" onclick={() => activeTab = 'www'}>
                    <FolderOpen size={11} />
                    <code>/var/www</code>
                  </button>
                </div>

                <div class="ov-env-item">
                  <span class="ov-env-label">Log Stream:</span>
                  <button type="button" class="ov-env-btn" onclick={() => activeTab = 'logs'}>
                    <FileText size={11} />
                    <code>/var/log/nginx/</code>
                  </button>
                </div>
              </div>
            </div>
          </div>

        </div>

      <!-- ══ SITES ══════════════════════════════════════════════════════════ -->

<style>
.tab-section { padding: 0; display: flex; flex-direction: column; gap: 16px; }
.spinner-sm {
    width: 14px; height: 14px;
    border: 2px solid var(--color-border);
    border-top-color: var(--color-accent);
    border-radius: 50%;
    animation: spin 0.8s linear infinite;
    flex-shrink: 0;
  }
.ov-action-ribbon {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    padding: 12px 18px;
    background: var(--color-bg-surface);
    border: 1px solid var(--color-border);
    border-radius: 12px;
    box-shadow: 0 1px 3px rgba(0, 0, 0, 0.05);
    flex-wrap: wrap;
  }
.ov-ribbon-left {
    display: flex;
    align-items: center;
    gap: 12px;
    flex: 1;
    min-width: 260px;
  }
.ov-service-pill {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 6px 14px;
    border-radius: 20px;
    font-size: 12px;
  }
.ov-service-pill.active {
    background: rgba(16, 185, 129, 0.1);
    color: var(--color-success);
    border: 1px solid rgba(16, 185, 129, 0.25);
  }
.ov-service-pill.inactive {
    background: rgba(244, 63, 94, 0.1);
    color: var(--color-error);
    border: 1px solid rgba(244, 63, 94, 0.25);
  }
.ov-uptime-tag {
    font-size: 11px;
    color: var(--color-text-muted);
    font-weight: 500;
    margin-left: 4px;
  }
.ov-ribbon-right {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }
.overview-grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 16px;
    padding: 0;
  }
.overview-tri-grid {
    display: grid;
    grid-template-columns: 1fr 1fr 1fr;
    gap: 16px;
    padding: 0;
  }
@media (max-width: 900px) {
.overview-grid, .overview-tri-grid {
      grid-template-columns: 1fr;
    }
}
.ov-card {
    display: flex;
    flex-direction: column;
    gap: 12px;
    background: var(--color-bg-surface);
    border: 1px solid var(--color-border);
    border-radius: 12px;
    padding: 16px;
  }
.ov-card-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
.ov-card-title {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 13px;
    font-weight: 600;
    color: var(--color-text-primary);
    text-transform: uppercase;
    letter-spacing: 0.05em;
  }
.ov-link-btn {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    background: transparent;
    border: none;
    color: var(--color-accent);
    font-size: 11.5px;
    font-weight: 600;
    cursor: pointer;
    padding: 2px 6px;
    border-radius: 4px;
    transition: all 0.15s ease;
  }
.ov-link-btn:hover {
    background: rgba(99, 102, 241, 0.1);
    color: var(--color-accent-soft);
  }
.status-dot {
    width: 9px;
    height: 9px;
    border-radius: 50%;
    box-shadow: 0 0 8px currentColor;
    flex-shrink: 0;
  }
.dot-active {
    background: var(--color-success);
    color: var(--color-success);
    animation: pulse 2s infinite;
  }
.dot-inactive {
    background: var(--color-error);
    color: var(--color-error);
  }
.service-control-body {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
.service-btns {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-top: 4px;
  }
.ov-since {
    font-size: 11.5px;
    color: var(--color-text-secondary);
    margin: 0;
  }
.test-result {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 12px;
    border-radius: 8px;
    font-weight: 600;
    font-size: 12.5px;
  }
.test-pass {
    background: rgba(16, 185, 129, 0.1);
    color: var(--color-success);
    border: 1px solid rgba(16, 185, 129, 0.25);
  }
.test-fail {
    background: var(--color-error-muted);
    color: var(--color-error);
    border: 1px solid rgba(239, 68, 68, 0.25);
  }
.test-warn {
    background: var(--color-warning-muted);
    color: var(--color-warning);
    border: 1px solid rgba(245, 158, 11, 0.3);
  }
.test-first-error {
    align-items: flex-start;
    font-family: var(--font-mono);
    font-size: 12px;
    font-weight: 500;
    line-height: 1.45;
    overflow-wrap: anywhere;
  }
.test-output-wrap {
    position: relative;
    background: var(--color-bg-base);
    border: 1px solid var(--color-border);
    border-radius: 8px;
    overflow: hidden;
  }
.test-output-bar {
    padding: 4px 8px 4px 12px;
    border-bottom: 1px solid var(--color-border);
  }
.test-output {
    max-height: 85px;
    overflow: auto;
    font-size: 11px;
    font-family: var(--font-mono);
    line-height: 1.4;
    padding: 8px 12px;
    margin: 0;
    color: var(--color-text-secondary);
  }
.stats-grid {
    display: flex;
    gap: 10px;
    align-items: stretch;
    flex-wrap: wrap;
  }
.stat-item {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 4px;
    padding: 10px 12px;
    background: var(--color-bg-base);
    border: 1px solid var(--color-border);
    border-radius: 8px;
  }
.stat-value {
    font-size: 17px;
    font-weight: 700;
    color: var(--color-text-primary);
    line-height: 1;
  }
.stat-label {
    font-size: 10.5px;
    color: var(--color-text-muted);
    text-transform: uppercase;
    letter-spacing: 0.05em;
    font-weight: 600;
    margin: 0;
  }
.stat-enabled .stat-value { color: var(--color-success); }
.stat-disabled .stat-value { color: var(--color-error); }
.ov-ssl-ok-note {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 11.5px;
    color: var(--color-text-secondary);
    padding: 6px 10px;
    background: rgba(16, 185, 129, 0.06);
    border: 1px solid rgba(16, 185, 129, 0.2);
    border-radius: 6px;
    margin-top: 4px;
  }
.ov-env-list {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
.ov-env-item {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }
.ov-env-label {
    font-size: 11.5px;
    color: var(--color-text-muted);
    font-weight: 500;
  }
.ov-env-btn {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    background: var(--color-bg-base);
    border: 1px solid var(--color-border);
    padding: 3px 8px;
    border-radius: 6px;
    cursor: pointer;
    color: var(--color-accent);
    font-size: 11px;
    transition: all 0.15s ease;
  }
.ov-env-btn:hover {
    border-color: var(--color-accent);
    background: rgba(99, 102, 241, 0.08);
  }
.ov-env-btn code {
    font-family: var(--font-mono);
    color: var(--color-text-secondary);
  }
.version-display {
    font-family: var(--font-mono);
    font-size: 13px;
    color: var(--color-accent-soft);
    background: var(--color-bg-raised);
    border: 1px solid var(--color-border);
    padding: 6px 10px;
    border-radius: 6px;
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
.site-meta-pill.proxy {
    color: var(--color-text-secondary);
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
.inspect-label {
    font-weight: 600;
    color: var(--color-text-muted);
    min-width: 80px;
  }
.inspect-copy-icon-btn {
    background: transparent;
    border: none;
    color: var(--color-text-muted);
    cursor: pointer;
    display: flex;
    align-items: center;
    padding: 2px;
    border-radius: 4px;
    transition: color 0.15s;
  }
.inspect-copy-icon-btn:hover {
    color: var(--color-accent);
  }
.inspect-toolbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    flex-wrap: wrap;
  }
@keyframes pulse {0%, 100% { opacity: 1; transform: scale(1); }50% { opacity: 0.5; transform: scale(0.9); }
}
</style>
