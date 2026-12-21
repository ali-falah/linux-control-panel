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

  

  let { activeSiteContext = $bindable(), analyticsData, analyticsFull = $bindable(), analyticsLoading, analyticsLogFile = $bindable(), analyticsUpdatedAt, exportAnalytics, formatBytes, loadAnalytics, logFiles, newestAccessArchive }: any = $props();
</script>

        <div class="tab-section analytics-section" style="display:flex; flex-direction:column; gap:20px;">
          <!-- Analytics Top Header / Filter Bar -->
          <div class="analytics-header-bar">
            <div class="analytics-header-left">
              <div class="analytics-title-wrap">
                <BarChart2 size={16} class="text-accent" />
                <span class="analytics-title">Nginx Traffic &amp; Request Telemetry</span>
              </div>
              <span class="analytics-log-source-tag">
                <FileText size={12} /> {analyticsLogFile}
              </span>
            </div>

            <div class="analytics-header-right">
              <div style="display:flex; align-items:center; gap:8px;">
                <span style="font-size:11px; color:var(--color-text-muted); font-weight:600;">Log Source:</span>
                <Select bind:value={analyticsLogFile} onchange={() => loadAnalytics(true)} size="sm" style="width:260px;" ariaLabel="Analytics log file">
                  {#if analyticsLogFile && !logFiles.includes(analyticsLogFile)}
                    <option value={analyticsLogFile}>{analyticsLogFile.split('/').pop()} • Custom</option>
                  {/if}
                  {#if logFiles.length > 0}
                    {#each logFiles as lf}
                      {@const name = lf.split('/').pop() || lf}
                      {@const isRotated = name.includes('-') || name.endsWith('.gz') || name.includes('.1')}
                      <option value={lf}>{name} {isRotated ? '• Archive' : '• Active'}</option>
                    {/each}
                  {:else}
                    <option value="/var/log/nginx/access.log">access.log • Active</option>
                    <option value="/var/log/nginx/error.log">error.log • Active</option>
                  {/if}
                </Select>
              </div>

              <span class="analytics-sample-badge">
                <Radio size={11} class="text-accent pulsing" />
                <span>
                  {#if analyticsData}
                    {analyticsData.sample_lines.toLocaleString()} lines
                    {#if analyticsData.first_entry}
                      · {analyticsData.first_entry} → {analyticsData.last_entry}
                    {/if}
                  {:else}
                    newest 15,000 lines
                  {/if}
                </span>
              </span>

              <Button
                variant={analyticsFull ? 'primary' : 'outline'}
                size="sm"
                onclick={() => { analyticsFull = !analyticsFull; loadAnalytics(true); }}
                disabled={analyticsLoading}
                title={analyticsFull
                  ? 'Analysing the full file (up to 200,000 lines) — click for the newest 15,000'
                  : 'Analysing the newest 15,000 lines — click to scan the full file (up to 200,000)'}
              >
                {analyticsFull ? 'Full file' : 'Sample'}
              </Button>
              <Button variant="outline" size="sm" onclick={exportAnalytics} disabled={!analyticsData}>
                <Download size={12} /> Export CSV
              </Button>
              <span class="analytics-updated">{analyticsUpdatedAt ? `Updated ${analyticsUpdatedAt}` : ''}</span>
              <button class="header-refresh-btn" onclick={() => loadAnalytics(true)} disabled={analyticsLoading} title="Refresh analytics data" aria-label="Refresh analytics data">
                <RefreshCw size={12} class={analyticsLoading ? 'animate-spin-slow' : ''} />
              </button>
            </div>
          </div>

          {#if activeSiteContext}
            <div class="site-context-banner">
              <div class="context-banner-left">
                <Globe size={14} class="text-accent" />
                <span class="context-banner-text">
                  Site Context: <strong>{activeSiteContext.name}</strong>
                </span>
                {#if activeSiteContext.access_log}
                  <span class="site-context-pill dedicated">
                    <FileText size={12} class="context-success-icon" />
                    <span>Dedicated Log: <code>{activeSiteContext.access_log}</code></span>
                  </span>
                {:else}
                  <span class="site-context-pill shared" title="No custom access_log directive defined inside {activeSiteContext.name}; Nginx directs all traffic to the default global access.log">
                    <AlertTriangle size={12} class="context-warn-icon" />
                    <span>Shared Global Log (No custom access_log in config)</span>
                  </span>
                {/if}
              </div>
              <button type="button" class="btn-clear-context" onclick={() => activeSiteContext = null} title="Clear site context">
                <span>Clear Site Context</span>
                <XCircle size={13} />
              </button>
            </div>
          {/if}

          {#if analyticsLoading}
            <div class="center-state" style="padding:60px 0;"><div class="spinner"></div></div>
          {:else if analyticsData}
            {#if analyticsData.total_requests === 0}
              <!-- One message, one block: the trust note would only repeat it. -->
              <div class="analytics-empty" role="status">
                <AlertTriangle size={16} />
                <div>
                  <strong>No access-log entries in this sample</strong>
                  <p>
                    {analyticsFull
                      ? 'This file contains no combined-format access entries.'
                      : 'The newest 15,000 lines of this file contain no combined-format access entries.'}
                    Check that nginx uses the combined log format, or choose another file.
                  </p>
                  {#if !analyticsLogFile.includes('-') && newestAccessArchive}
                    <Button
                      variant="outline"
                      size="sm"
                      style="margin-top:8px;"
                      onclick={() => { analyticsLogFile = newestAccessArchive; loadAnalytics(true); }}
                    >
                      Analyse {newestAccessArchive.split('/').pop()}
                    </Button>
                  {/if}
                </div>
              </div>
            {:else}
              <p class="analytics-trust-note">
                Totals cover the sampled window above, not the full log history.
                {#if analyticsLogFile.includes('error')}
                  This is an error log: the cards count events by severity, not HTTP requests.
                {/if}
              </p>
            {/if}
            <!-- ─── 5 Large Hero KPI Cards ──────────────────────────────── -->
            <div class="analytics-kpi-grid">
              <!-- KPI 1: Total Requests / Error Events -->
              <div class="analytics-kpi-card card">
                <div class="analytics-kpi-header">
                  <span class="analytics-kpi-label">{analyticsLogFile.includes('error') ? 'Total Error Events' : 'Total Requests'}</span>
                  <div class="analytics-kpi-icon-wrap cyan">
                    <Activity size={18} />
                  </div>
                </div>
                <div class="analytics-kpi-value cyan">{analyticsData.total_requests.toLocaleString()}</div>
                <div class="analytics-kpi-footer">
                  <span class="analytics-kpi-subtext">{analyticsLogFile.includes('error') ? 'Error entries in log stream' : 'Requests in analyzed log stream'}</span>
                  <span class="analytics-kpi-tag cyan">{analyticsLogFile.includes('error') ? 'Errors' : 'Live'}</span>
                </div>
              </div>

              <!-- KPI 2: Unique Visitors / Affected IPs -->
              <div class="analytics-kpi-card card">
                <div class="analytics-kpi-header">
                  <span class="analytics-kpi-label">{analyticsLogFile.includes('error') ? 'Affected Client IPs' : 'Unique Client IPs'}</span>
                  <div class="analytics-kpi-icon-wrap purple">
                    <Globe size={18} />
                  </div>
                </div>
                <div class="analytics-kpi-value purple">{analyticsData.unique_ips.toLocaleString()}</div>
                <div class="analytics-kpi-footer">
                  <span class="analytics-kpi-subtext">
                    {((analyticsData.unique_ips / (analyticsData.total_requests || 1)) * 100).toFixed(1)}% unique visitor ratio
                  </span>
                  <span class="analytics-kpi-tag purple">Clients</span>
                </div>
              </div>

              <!-- KPI 3: Bandwidth Sent -->
              <div class="analytics-kpi-card card">
                <div class="analytics-kpi-header">
                  <span class="analytics-kpi-label">Data Transferred</span>
                  <div class="analytics-kpi-icon-wrap blue">
                    <Download size={18} />
                  </div>
                </div>
                <div class="analytics-kpi-value blue">{analyticsLogFile.includes('error') ? 'Diagnostic Log' : formatBytes(analyticsData.total_bytes_sent)}</div>
                <div class="analytics-kpi-footer">
                  <span class="analytics-kpi-subtext">{analyticsLogFile.includes('error') ? 'Error diagnostic stream' : 'Total outbound response payload'}</span>
                  <span class="analytics-kpi-tag blue">{analyticsLogFile.includes('error') ? 'Diagnostics' : 'Bandwidth'}</span>
                </div>
              </div>

              <!-- KPI 4: Success Rate (2xx/3xx) -->
              <div class="analytics-kpi-card card">
                <div class="analytics-kpi-header">
                  <span class="analytics-kpi-label">{analyticsLogFile.includes('error') ? 'Clean Events' : 'Success Rate'}</span>
                  <div class="analytics-kpi-icon-wrap green">
                    <CheckCircle size={18} />
                  </div>
                </div>
                <div class="analytics-kpi-value green">{analyticsData.success_rate.toFixed(1)}%</div>
                <div class="analytics-kpi-footer">
                  <span class="analytics-kpi-subtext">{(analyticsData.status_2xx + analyticsData.status_3xx).toLocaleString()} successful hits</span>
                  <span class="analytics-kpi-tag green">Healthy</span>
                </div>
              </div>

              <!-- KPI 5: Error Rate (4xx/5xx) -->
              <div class="analytics-kpi-card card">
                <div class="analytics-kpi-header">
                  <span class="analytics-kpi-label">{analyticsLogFile.includes('error') ? 'Warn / Error Events' : 'Error Rate'}</span>
                  <div class="analytics-kpi-icon-wrap amber">
                    <AlertTriangle size={18} />
                  </div>
                </div>
                <div class="analytics-kpi-value {analyticsData.error_rate > 5 ? 'red' : 'amber'}">{analyticsData.error_rate.toFixed(1)}%</div>
                <div class="analytics-kpi-footer">
                  <span class="analytics-kpi-subtext">
                    <span class="text-warn">{analyticsData.status_4xx.toLocaleString()} 4xx</span>
                    ·
                    <span class="text-error">{analyticsData.status_5xx.toLocaleString()} 5xx</span>
                  </span>
                  <span class="analytics-kpi-tag {analyticsData.error_rate > 5 ? 'red' : 'amber'}">
                    {analyticsData.error_rate > 5 ? 'Elevated' : 'Normal'}
                  </span>
                </div>
              </div>
            </div>

            <!-- ─── HTTP Status Code Breakdown ──────────────────────────── -->
            <div class="card analytics-status-card">
              <div class="analytics-card-header">
                <div>
                  <h3 class="analytics-card-title">HTTP Response Code Health</h3>
                  <p class="analytics-card-subtitle">Distribution of HTTP status codes across all processed server transactions</p>
                </div>
                <div class="analytics-status-counts-summary">
                  <span class="status-summary-item green">● 2xx: {analyticsData.status_2xx.toLocaleString()}</span>
                  <span class="status-summary-item blue">● 3xx: {analyticsData.status_3xx.toLocaleString()}</span>
                  <span class="status-summary-item amber">● 4xx: {analyticsData.status_4xx.toLocaleString()}</span>
                  <span class="status-summary-item red">● 5xx: {analyticsData.status_5xx.toLocaleString()}</span>
                </div>
              </div>

              <!-- Multi-color Segmented Status Bar -->
              <div class="analytics-status-bar">
                {#if analyticsData.total_requests > 0}
                  <div class="status-seg seg-2xx" style="width:{(analyticsData.status_2xx / analyticsData.total_requests) * 100}%;" title="2xx Success: {analyticsData.status_2xx}"></div>
                  <div class="status-seg seg-3xx" style="width:{(analyticsData.status_3xx / analyticsData.total_requests) * 100}%;" title="3xx Redirect: {analyticsData.status_3xx}"></div>
                  <div class="status-seg seg-4xx" style="width:{(analyticsData.status_4xx / analyticsData.total_requests) * 100}%;" title="4xx Client Error: {analyticsData.status_4xx}"></div>
                  <div class="status-seg seg-5xx" style="width:{(analyticsData.status_5xx / analyticsData.total_requests) * 100}%;" title="5xx Server Error: {analyticsData.status_5xx}"></div>
                {:else}
                  <div class="status-seg-empty">No status data recorded</div>
                {/if}
              </div>

              <!-- Status Pills Grid -->
              <div class="analytics-status-pills-grid">
                <div class="status-pill-card green">
                  <div class="status-pill-top">
                    <span class="status-pill-dot green"></span>
                    <span class="status-pill-name">2xx Success</span>
                    <span class="status-pill-pct">{(analyticsData.status_2xx / (analyticsData.total_requests || 1) * 100).toFixed(1)}%</span>
                  </div>
                  <div class="status-pill-count">{analyticsData.status_2xx.toLocaleString()} requests</div>
                </div>

                <div class="status-pill-card blue">
                  <div class="status-pill-top">
                    <span class="status-pill-dot blue"></span>
                    <span class="status-pill-name">3xx Redirection</span>
                    <span class="status-pill-pct">{(analyticsData.status_3xx / (analyticsData.total_requests || 1) * 100).toFixed(1)}%</span>
                  </div>
                  <div class="status-pill-count">{analyticsData.status_3xx.toLocaleString()} requests</div>
                </div>

                <div class="status-pill-card amber">
                  <div class="status-pill-top">
                    <span class="status-pill-dot amber"></span>
                    <span class="status-pill-name">4xx Client Error</span>
                    <span class="status-pill-pct">{(analyticsData.status_4xx / (analyticsData.total_requests || 1) * 100).toFixed(1)}%</span>
                  </div>
                  <div class="status-pill-count">{analyticsData.status_4xx.toLocaleString()} requests</div>
                </div>

                <div class="status-pill-card red">
                  <div class="status-pill-top">
                    <span class="status-pill-dot red"></span>
                    <span class="status-pill-name">5xx Server Error</span>
                    <span class="status-pill-pct">{(analyticsData.status_5xx / (analyticsData.total_requests || 1) * 100).toFixed(1)}%</span>
                  </div>
                  <div class="status-pill-count">{analyticsData.status_5xx.toLocaleString()} requests</div>
                </div>
              </div>
            </div>

            <!-- ─── 24-Hour Traffic Activity Histogram ───────────────────── -->
            <div class="card analytics-hourly-card">
              <div class="analytics-card-header">
                <div>
                  <h3 class="analytics-card-title">24-Hour Request Activity Timeline</h3>
                  <p class="analytics-card-subtitle">Hourly traffic volume distribution across the parsed sample window</p>
                </div>
                <div class="analytics-hourly-peak-badge">
                  <TrendingUp size={13} class="text-accent" />
                  <span>24-Hour Profile</span>
                </div>
              </div>

              {#if analyticsData.hourly_traffic && analyticsData.hourly_traffic.length > 0}
                {@const maxHourly = Math.max(...analyticsData.hourly_traffic.map((h: any) => h[1]), 1)}
                <div class="analytics-hourly-chart">
                  {#each analyticsData.hourly_traffic as [hour, count]}
                    {@const heightPct = Math.max((count / maxHourly) * 100, 4)}
                    {@const pctShare = ((count / (analyticsData.total_requests || 1)) * 100).toFixed(1)}
                    <div class="analytics-hourly-col">
                      <div class="analytics-hourly-bar-wrap">
                        <div class="analytics-hourly-bar" style="height: {heightPct}%;">
                          <div class="hourly-bar-tooltip">
                            <span class="tooltip-time">{hour}</span>
                            <span class="tooltip-val">{count.toLocaleString()} reqs</span>
                            <span class="tooltip-pct">({pctShare}%)</span>
                          </div>
                        </div>
                      </div>
                      <span class="analytics-hourly-label">{hour.substring(0, 2)}h</span>
                    </div>
                  {/each}
                </div>
              {:else}
                <div class="empty-state">No hourly traffic data available</div>
              {/if}
            </div>

            <!-- ─── 2x2 Rich Sysadmin Telemetry Grid ─────────────────────── -->
            <div class="analytics-details-grid">
              <!-- Table 1: Top Client IPs -->
              <div class="card analytics-table-card">
                <div class="analytics-card-header">
                  <div>
                    <h3 class="analytics-card-title">Top Client IP Addresses</h3>
                    <p class="analytics-card-subtitle">Highest volume origin addresses and client endpoints</p>
                  </div>
                  <span class="badge badge-outline">{analyticsData.top_ips.length} IPs</span>
                </div>

                <div class="analytics-table-wrap">
                  <table class="table analytics-table">
                    <thead>
                      <tr>
                        <th style="width:36px;">#</th>
                        <th>Client IP</th>
                        <th style="width:130px;">Traffic Share</th>
                        <th style="text-align:right; width:70px;">Hits</th>
                        <th style="width:36px;"></th>
                      </tr>
                    </thead>
                    <tbody>
                      {#each analyticsData.top_ips as [ip, count], idx}
                        {@const pct = (count / (analyticsData.total_requests || 1)) * 100}
                        <tr>
                          <td class="analytics-rank">{idx + 1}</td>
                          <td>
                            <div class="analytics-ip-cell">
                              <span class="analytics-ip-addr">{ip}</span>
                              {#if ip.startsWith('192.168.') || ip.startsWith('10.') || ip.startsWith('172.16.') || ip === '127.0.0.1'}
                                <span class="analytics-sub-badge">LAN</span>
                              {:else}
                                <span class="analytics-sub-badge public">WAN</span>
                              {/if}
                            </div>
                          </td>
                          <td>
                            <div class="analytics-prog-wrap">
                              <div class="analytics-prog-bar cyan" style="width: {pct}%;"></div>
                              <span class="analytics-prog-pct">{pct.toFixed(1)}%</span>
                            </div>
                          </td>
                          <td style="text-align:right; font-family:var(--font-mono); font-weight:600;">{count.toLocaleString()}</td>
                          <td>
                            <button 
                              class="analytics-copy-btn" 
                              onclick={() => { navigator.clipboard.writeText(ip); uiStore.addToast(`Copied ${ip}`, 'info'); }} 
                              title="Copy IP Address"
                            >
                              <Copy size={11} />
                            </button>
                          </td>
                        </tr>
                      {:else}
                        <tr><td colspan="5" class="empty-state">No IP data recorded</td></tr>
                      {/each}
                    </tbody>
                  </table>
                </div>
              </div>

              <!-- Table 2: Top Requested URL Endpoints -->
              <div class="card analytics-table-card">
                <div class="analytics-card-header">
                  <div>
                    <h3 class="analytics-card-title">Top Requested Endpoints</h3>
                    <p class="analytics-card-subtitle">Most frequently hit URIs and application routes</p>
                  </div>
                  <span class="badge badge-outline">{analyticsData.top_paths.length} Routes</span>
                </div>

                <div class="analytics-table-wrap">
                  <table class="table analytics-table">
                    <thead>
                      <tr>
                        <th style="width:36px;">#</th>
                        <th>Path URI</th>
                        <th style="width:130px;">Traffic Share</th>
                        <th style="text-align:right; width:70px;">Hits</th>
                      </tr>
                    </thead>
                    <tbody>
                      {#each analyticsData.top_paths as [path, count], idx}
                        {@const pct = (count / (analyticsData.total_requests || 1)) * 100}
                        <tr>
                          <td class="analytics-rank">{idx + 1}</td>
                          <td>
                            <span class="analytics-path-text" title={path}>{path}</span>
                          </td>
                          <td>
                            <div class="analytics-prog-wrap">
                              <div class="analytics-prog-bar purple" style="width: {pct}%;"></div>
                              <span class="analytics-prog-pct">{pct.toFixed(1)}%</span>
                            </div>
                          </td>
                          <td style="text-align:right; font-family:var(--font-mono); font-weight:600;">{count.toLocaleString()}</td>
                        </tr>
                      {:else}
                        <tr><td colspan="4" class="empty-state">No path data recorded</td></tr>
                      {/each}
                    </tbody>
                  </table>
                </div>
              </div>

              <!-- Card 3: HTTP Methods & User Agents -->
              <div class="card analytics-table-card">
                <div class="analytics-card-header">
                  <div>
                    <h3 class="analytics-card-title">HTTP Methods &amp; Protocol</h3>
                    <p class="analytics-card-subtitle">Distribution of HTTP verbs in client requests</p>
                  </div>
                </div>

                <div class="analytics-methods-container">
                  {#each analyticsData.top_methods as [method, count]}
                    {@const pct = (count / (analyticsData.total_requests || 1)) * 100}
                    <div class="analytics-method-row">
                      <div class="analytics-method-badge-wrap">
                        <span class="analytics-method-tag method-{method.toLowerCase()}">{method}</span>
                        <span class="analytics-method-count">{count.toLocaleString()} requests</span>
                      </div>
                      <div class="analytics-prog-wrap" style="flex:1;">
                        <div class="analytics-prog-bar green" style="width: {pct}%;"></div>
                        <span class="analytics-prog-pct">{pct.toFixed(1)}%</span>
                      </div>
                    </div>
                  {/each}
                </div>

                <div class="analytics-card-header" style="margin-top:20px; padding-top:16px; border-top:1px solid var(--color-border);">
                  <div>
                    <h3 class="analytics-card-title">Traffic Sources / Referrers</h3>
                    <p class="analytics-card-subtitle">Incoming referrer domains</p>
                  </div>
                </div>
                <div class="analytics-referrers-list">
                  {#each analyticsData.top_referrers as [ref, count]}
                    <div class="analytics-ref-row">
                      <span class="analytics-ref-name" title={ref}>{ref}</span>
                      <span class="analytics-ref-count">{count.toLocaleString()} hits</span>
                    </div>
                  {/each}
                </div>
              </div>

              <!-- Card 4: User Agents & Clients / Bots -->
              <div class="card analytics-table-card">
                <div class="analytics-card-header">
                  <div>
                    <h3 class="analytics-card-title">User Agents &amp; Client Software</h3>
                    <p class="analytics-card-subtitle">Browsers, automated scripts, CLI tools, and web crawlers</p>
                  </div>
                </div>

                <div class="analytics-ua-list">
                  {#each analyticsData.top_user_agents as [ua, count]}
                    {@const pct = (count / (analyticsData.total_requests || 1)) * 100}
                    <div class="analytics-ua-row">
                      <div class="analytics-ua-info">
                        <span class="analytics-ua-name">{ua}</span>
                        <span class="analytics-ua-count">{count.toLocaleString()} hits</span>
                      </div>
                      <div class="analytics-prog-wrap">
                        <div class="analytics-prog-bar blue" style="width: {pct}%;"></div>
                        <span class="analytics-prog-pct">{pct.toFixed(1)}%</span>
                      </div>
                    </div>
                  {:else}
                    <div class="empty-state">No User Agent data available</div>
                  {/each}
                </div>
              </div>
            </div>
          {/if}
        </div>

      <!-- ══ SSL ════════════════════════════════════════════════════════════ -->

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
.empty-state {
    padding: 32px;
    text-align: center;
    color: var(--color-text-muted);
    font-size: 13px;
  }
.site-context-banner {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 10px 16px;
    background: rgba(0, 218, 243, 0.05);
    border: 1px solid rgba(0, 218, 243, 0.2);
    border-radius: 8px;
    flex-wrap: wrap;
  }
.context-banner-left {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
  }
.context-banner-text {
    font-size: 12.5px;
    color: var(--color-text-primary);
  }
.site-context-pill {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 3px 10px;
    border-radius: 6px;
    font-size: 11.5px;
    font-weight: 500;
  }
.site-context-pill.dedicated {
    background: rgba(16, 185, 129, 0.12);
    color: var(--color-text-primary);
    border: 1px solid rgba(16, 185, 129, 0.35);
  }
.site-context-pill.shared {
    background: rgba(245, 158, 11, 0.12);
    color: var(--color-text-primary);
    border: 1px solid rgba(245, 158, 11, 0.38);
  }
.site-context-pill code {
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--color-accent-soft);
    background: rgba(0, 0, 0, 0.2);
    padding: 1px 4px;
    border-radius: 3px;
  }
.context-success-icon {
    color: #10b981;
    flex-shrink: 0;
  }
.context-warn-icon {
    color: #f59e0b;
    flex-shrink: 0;
  }
.btn-clear-context {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    background: transparent;
    border: 1px solid var(--color-border);
    color: var(--color-text-muted);
    font-size: 11.5px;
    padding: 3px 8px;
    border-radius: 6px;
    cursor: pointer;
    transition: all 0.15s ease;
  }
.btn-clear-context:hover {
    color: var(--color-text-primary);
    border-color: var(--color-accent);
    background: rgba(0, 218, 243, 0.08);
  }
.analytics-section {
    padding: 4px 0 24px 0;
  }
.analytics-header-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 12px 18px;
    background: var(--color-bg-card);
    border: 1px solid var(--color-border);
    border-radius: 10px;
    gap: 16px;
    flex-wrap: wrap;
  }
.analytics-header-left {
    display: flex;
    align-items: center;
    gap: 14px;
    flex-wrap: wrap;
  }
.analytics-title-wrap {
    display: flex;
    align-items: center;
    gap: 8px;
  }
.analytics-title {
    font-size: 14px;
    font-weight: 700;
    color: var(--color-text-primary);
  }
.analytics-log-source-tag {
    display: flex;
    align-items: center;
    gap: 5px;
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--color-text-muted);
    background: var(--color-bg-raised);
    padding: 3px 8px;
    border-radius: 5px;
  }
.analytics-header-right {
    display: flex;
    align-items: center;
    gap: 14px;
    flex-wrap: wrap;
  }
.analytics-sample-badge {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 11px;
    font-weight: 600;
    color: var(--color-text-secondary);
    background: rgba(0, 218, 243, 0.08);
    border: 1px solid rgba(0, 218, 243, 0.25);
    padding: 4px 10px;
    border-radius: 6px;
  }
.analytics-kpi-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(210px, 1fr));
    gap: 14px;
  }
.analytics-kpi-card {
    display: flex;
    flex-direction: column;
    padding: 16px 18px;
    border-radius: 10px;
    border: 1px solid var(--color-border);
    background: var(--color-bg-card);
    transition: transform 0.15s ease, border-color 0.15s ease;
  }
.analytics-kpi-card:hover {
    transform: translateY(-2px);
    border-color: rgba(0, 218, 243, 0.35);
  }
.analytics-kpi-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 10px;
  }
.analytics-kpi-label {
    font-size: 11.5px;
    font-weight: 600;
    color: var(--color-text-secondary);
    text-transform: uppercase;
    letter-spacing: 0.5px;
  }
.analytics-kpi-icon-wrap {
    width: 32px;
    height: 32px;
    border-radius: 8px;
    display: flex;
    align-items: center;
    justify-content: center;
  }
.analytics-kpi-icon-wrap.cyan { background: rgba(0, 218, 243, 0.12); color: #00daf3; }
.analytics-kpi-icon-wrap.purple { background: rgba(168, 85, 247, 0.12); color: #a855f7; }
.analytics-kpi-icon-wrap.blue { background: rgba(59, 130, 246, 0.12); color: #3b82f6; }
.analytics-kpi-icon-wrap.green { background: rgba(16, 185, 129, 0.12); color: #10b981; }
.analytics-kpi-icon-wrap.amber { background: rgba(245, 158, 11, 0.12); color: #f59e0b; }
.analytics-kpi-value {
    font-size: 26px;
    font-weight: 800;
    line-height: 1.1;
    font-family: var(--font-mono);
    color: var(--color-text-primary);
    margin-bottom: 8px;
  }
.analytics-kpi-value.cyan { color: #00daf3; }
.analytics-kpi-value.purple { color: #c084fc; }
.analytics-kpi-value.blue { color: #60a5fa; }
.analytics-kpi-value.green { color: #34d399; }
.analytics-kpi-value.amber { color: #fbbf24; }
.analytics-kpi-value.red { color: #f87171; }
.analytics-kpi-footer {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    font-size: 11px;
    color: var(--color-text-muted);
  }
.analytics-kpi-subtext {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
.analytics-kpi-tag {
    font-size: 10px;
    font-weight: 700;
    padding: 1px 6px;
    border-radius: 4px;
    text-transform: uppercase;
  }
.analytics-kpi-tag.cyan { background: rgba(0, 218, 243, 0.15); color: #00daf3; }
.analytics-kpi-tag.purple { background: rgba(168, 85, 247, 0.15); color: #c084fc; }
.analytics-kpi-tag.blue { background: rgba(59, 130, 246, 0.15); color: #60a5fa; }
.analytics-kpi-tag.green { background: rgba(16, 185, 129, 0.15); color: #34d399; }
.analytics-kpi-tag.amber { background: rgba(245, 158, 11, 0.15); color: #fbbf24; }
.analytics-kpi-tag.red { background: rgba(239, 68, 68, 0.15); color: #f87171; }
.analytics-status-card {
    padding: 18px 20px;
    border-radius: 10px;
  }
.analytics-card-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    margin-bottom: 12px;
    flex-wrap: wrap;
  }
.analytics-card-title {
    margin: 0;
    font-size: 14px;
    font-weight: 700;
    color: var(--color-text-primary);
  }
.analytics-card-subtitle {
    margin: 3px 0 0;
    font-size: 11.5px;
    color: var(--color-text-muted);
  }
.analytics-status-counts-summary {
    display: flex;
    align-items: center;
    gap: 14px;
    font-size: 12px;
    font-weight: 600;
    font-family: var(--font-mono);
  }
.status-summary-item.green { color: var(--color-success); }
.status-summary-item.blue { color: #38bdf8; }
.status-summary-item.amber { color: var(--color-warning); }
.status-summary-item.red { color: var(--color-error); }
.analytics-status-bar {
    display: flex;
    height: 18px;
    border-radius: 6px;
    overflow: hidden;
    background: var(--color-bg-raised);
    margin-bottom: 14px;
    box-shadow: inset 0 2px 4px rgba(0,0,0,0.3);
  }
.status-seg { height: 100%; transition: width 0.4s ease; }
.status-seg.seg-2xx { background: linear-gradient(90deg, #059669, #10b981); }
.status-seg.seg-3xx { background: linear-gradient(90deg, #0284c7, #38bdf8); }
.status-seg.seg-4xx { background: linear-gradient(90deg, #d97706, #f59e0b); }
.status-seg.seg-5xx { background: linear-gradient(90deg, #dc2626, #f87171); }
.status-seg-empty {
    width: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--color-text-muted);
    font-size: 11px;
  }
.analytics-status-pills-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(180px, 1fr));
    gap: 10px;
  }
.status-pill-card {
    padding: 10px 14px;
    border-radius: 8px;
    background: var(--color-bg-raised);
    border: 1px solid var(--color-border);
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
.status-pill-card.green { border-left: 3px solid var(--color-success); }
.status-pill-card.blue { border-left: 3px solid #38bdf8; }
.status-pill-card.amber { border-left: 3px solid var(--color-warning); }
.status-pill-card.red { border-left: 3px solid var(--color-error); }
.status-pill-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    font-size: 11.5px;
    font-weight: 600;
  }
.status-pill-dot { width: 7px; height: 7px; border-radius: 50%; display: inline-block; margin-right: 5px; }
.status-pill-dot.green { background: var(--color-success); }
.status-pill-dot.blue { background: #38bdf8; }
.status-pill-dot.amber { background: var(--color-warning); }
.status-pill-dot.red { background: var(--color-error); }
.status-pill-name { color: var(--color-text-secondary); }
.status-pill-pct { font-family: var(--font-mono); color: var(--color-text-primary); }
.status-pill-count { font-size: 11px; color: var(--color-text-muted); font-family: var(--font-mono); }
.analytics-hourly-card {
    padding: 18px 20px;
    border-radius: 10px;
    position: relative;
    overflow: visible;
  }
.analytics-hourly-peak-badge {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 11px;
    color: var(--color-text-muted);
  }
.analytics-hourly-chart {
    display: flex;
    align-items: flex-end;
    gap: 6px;
    height: 145px;
    padding-top: 42px;
    position: relative;
    overflow: visible;
  }
.analytics-hourly-col {
    flex: 1;
    min-width: 18px;
    height: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: flex-end;
    gap: 6px;
    cursor: pointer;
    position: relative;
  }
.analytics-hourly-bar-wrap {
    width: 100%;
    height: 90px;
    display: flex;
    align-items: flex-end;
    background: var(--color-bg-raised);
    border-radius: 4px;
    overflow: visible;
    position: relative;
  }
.analytics-hourly-bar {
    width: 100%;
    background: linear-gradient(180deg, #00daf3, #0284c7);
    border-radius: 3px;
    transition: height 0.3s ease, background 0.15s ease;
    position: relative;
  }
.analytics-hourly-col:hover .analytics-hourly-bar {
    background: linear-gradient(180deg, #38bdf8, #00daf3);
    filter: brightness(1.2);
    box-shadow: 0 0 12px rgba(0, 218, 243, 0.4);
  }
.hourly-bar-tooltip {
    display: none;
    position: absolute;
    bottom: calc(100% + 8px);
    left: 50%;
    transform: translateX(-50%);
    background: var(--color-bg-card, #0f172a);
    color: var(--color-text-primary, #fff);
    font-size: 10.5px;
    font-family: var(--font-mono);
    padding: 4px 8px;
    border-radius: 6px;
    border: 1px solid var(--color-border, var(--color-border));
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.6);
    white-space: nowrap;
    z-index: 9999;
    pointer-events: none;
    align-items: center;
    gap: 5px;
  }
.hourly-bar-tooltip::after {
    content: '';
    position: absolute;
    top: 100%;
    left: 50%;
    transform: translateX(-50%);
    border-width: 4px;
    border-style: solid;
    border-color: var(--color-border, var(--color-border)) transparent transparent transparent;
  }
.hourly-bar-tooltip .tooltip-time {
    color: var(--color-accent, #00daf3);
    font-weight: 700;
  }
.hourly-bar-tooltip .tooltip-val {
    font-weight: 600;
    color: #fff;
  }
.hourly-bar-tooltip .tooltip-pct {
    color: var(--color-text-muted, #94a3b8);
    font-size: 9.5px;
  }
.analytics-hourly-col:hover .hourly-bar-tooltip {
    display: flex;
  }
.analytics-hourly-label {
    font-size: 9.5px;
    color: var(--color-text-muted);
    font-family: var(--font-mono);
  }
.analytics-details-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(420px, 1fr));
    gap: 16px;
  }
.analytics-table-card {
    padding: 16px 18px;
    border-radius: 10px;
    display: flex;
    flex-direction: column;
  }
.analytics-table-wrap {
    overflow-x: auto;
    margin-top: 8px;
  }
.analytics-table {
    width: 100%;
    border-collapse: collapse;
    font-size: 12px;
  }
.analytics-table th {
    padding: 8px 10px;
    font-size: 10.5px;
    font-weight: 700;
    text-transform: uppercase;
    color: var(--color-text-muted);
    border-bottom: 1px solid var(--color-border);
    text-align: left;
  }
.analytics-table td {
    padding: 7px 10px;
    border-bottom: 1px solid var(--color-bg-raised);
    vertical-align: middle;
  }
.analytics-rank {
    font-family: var(--font-mono);
    font-size: 10.5px;
    color: var(--color-text-muted);
  }
.analytics-ip-cell {
    display: flex;
    align-items: center;
    gap: 6px;
  }
.analytics-ip-addr {
    font-family: var(--font-mono);
    font-weight: 600;
    color: var(--color-text-primary);
  }
.analytics-sub-badge {
    font-size: 9px;
    font-weight: 700;
    padding: 1px 4px;
    border-radius: 3px;
    background: var(--color-bg-hover);
    color: var(--color-text-muted);
  }
.analytics-sub-badge.public {
    background: rgba(168, 85, 247, 0.15);
    color: #c084fc;
  }
.analytics-path-text {
    font-family: var(--font-mono);
    font-size: 11.5px;
    color: var(--color-text-primary);
    word-break: break-all;
  }
.analytics-prog-wrap {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 100px;
  }
.analytics-prog-bar {
    flex: 1;
    height: 6px;
    border-radius: 3px;
    background: var(--color-bg-hover);
    overflow: hidden;
  }
.analytics-prog-bar.cyan { background: #00daf3; }
.analytics-prog-bar.purple { background: #a855f7; }
.analytics-prog-bar.green { background: #10b981; }
.analytics-prog-bar.blue { background: #3b82f6; }
.analytics-prog-pct {
    font-size: 10.5px;
    font-family: var(--font-mono);
    color: var(--color-text-muted);
    width: 38px;
    text-align: right;
    flex-shrink: 0;
  }
.analytics-copy-btn {
    border: none;
    background: transparent;
    color: var(--color-text-muted);
    cursor: pointer;
    padding: 2px 4px;
    border-radius: 4px;
    transition: all 0.12s;
  }
.analytics-copy-btn:hover {
    background: var(--color-bg-hover);
    color: var(--color-text-primary);
  }
.analytics-methods-container {
    display: flex;
    flex-direction: column;
    gap: 8px;
    margin-top: 6px;
  }
.analytics-method-row {
    display: flex;
    align-items: center;
    gap: 12px;
  }
.analytics-method-badge-wrap {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 140px;
    flex-shrink: 0;
  }
.analytics-method-tag {
    font-family: var(--font-mono);
    font-size: 10px;
    font-weight: 700;
    padding: 2px 6px;
    border-radius: 4px;
    text-transform: uppercase;
  }
.analytics-method-tag:global(.method-get) { background: rgba(16, 185, 129, 0.18); color: #34d399; }
.analytics-method-tag:global(.method-post) { background: rgba(59, 130, 246, 0.18); color: #60a5fa; }
.analytics-method-tag:global(.method-put) { background: rgba(245, 158, 11, 0.18); color: #fbbf24; }
.analytics-method-tag:global(.method-delete) { background: rgba(239, 68, 68, 0.18); color: #f87171; }
.analytics-method-tag:global(.method-head) { background: rgba(168, 85, 247, 0.18); color: #c084fc; }
.analytics-method-tag:global(.method-options) { background: var(--color-bg-hover); color: var(--color-text-secondary); }

.analytics-method-count {
    font-size: 10.5px;
    font-family: var(--font-mono);
    color: var(--color-text-muted);
  }
.analytics-referrers-list {
    display: flex;
    flex-direction: column;
    gap: 6px;
    margin-top: 8px;
  }
.analytics-ref-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 4px 8px;
    background: var(--color-bg-raised);
    border-radius: 5px;
    font-size: 11.5px;
  }
.analytics-ref-name {
    font-family: var(--font-mono);
    color: var(--color-text-secondary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    max-width: 280px;
  }
.analytics-ref-count {
    font-family: var(--font-mono);
    font-size: 10.5px;
    color: var(--color-text-muted);
  }
.analytics-ua-list {
    display: flex;
    flex-direction: column;
    gap: 10px;
    margin-top: 8px;
  }
.analytics-ua-row {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 6px 8px;
    background: var(--color-bg-raised);
    border-radius: 6px;
  }
.analytics-ua-info {
    display: flex;
    align-items: center;
    justify-content: space-between;
    font-size: 11.5px;
  }
.analytics-ua-name {
    font-weight: 500;
    color: var(--color-text-primary);
  }
.analytics-ua-count {
    font-family: var(--font-mono);
    font-size: 10.5px;
    color: var(--color-text-muted);
  }
.analytics-trust-note {
    margin: 0 0 12px;
    font-size: 11.5px;
    color: var(--color-text-muted);
  }
.analytics-updated {
    font-size: 10.5px;
    color: var(--color-text-muted);
    white-space: nowrap;
  }
.analytics-empty {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    padding: 12px 14px;
    margin-bottom: 14px;
    border-radius: 8px;
    background: var(--color-warning-muted);
    border-left: 3px solid var(--color-warning);
    color: var(--color-text-secondary);
  }
.analytics-empty strong {
    display: block;
    color: var(--color-text-primary);
    font-size: 12.5px;
    margin-bottom: 2px;
  }
.analytics-empty p {
    margin: 0;
    font-size: 11.5px;
    line-height: 1.45;
  }
@keyframes pulse {0%, 100% { opacity: 1; transform: scale(1); }50% { opacity: 0.5; transform: scale(0.9); }
}
</style>
