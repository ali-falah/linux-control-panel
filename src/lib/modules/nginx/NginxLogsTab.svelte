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

  

  let { activeSiteContext = $bindable(), copyLogLine, expandedLogIndex = $bindable(), filteredLogEntries, loadLog, logError, logFilter = $bindable(), logLevelClass, logLoading, logStats, logStatusFilter = $bindable(), logViewMode = $bindable(), rawLineSeverity, rawLines, rawLogContent, rawWrap = $bindable(), selectedLog }: any = $props();
</script>

        <div class="tab-section log-tab-container">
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
                    <span>Dedicated Log File</span>
                  </span>
                {:else}
                  <span class="site-context-pill shared" title="Filtered lines in global log">
                    <AlertTriangle size={12} class="context-warn-icon" />
                    <span>Shared Global Log (Filtered by Site)</span>
                  </span>
                {/if}
              </div>
              <button type="button" class="btn-clear-context" onclick={() => { activeSiteContext = null; logFilter = ''; }} title="Clear site context filter">
                <span>Clear Site Context</span>
                <XCircle size={13} />
              </button>
            </div>
          {/if}

          <!-- Log Filter Bar & View Toggle -->
          <div class="log-control-ribbon">
            <div class="log-status-pills">
              <button 
                class="log-pill-btn" 
                class:active={logStatusFilter === 'all'} 
                onclick={() => logStatusFilter = 'all'}
              >
                All <span class="pill-badge">{logStats.total}</span>
              </button>
              {#if logStats.count2xx > 0}
                <button 
                  class="log-pill-btn status-2xx-pill" 
                  class:active={logStatusFilter === '2xx'} 
                  onclick={() => logStatusFilter = '2xx'}
                >
                  <span class="pill-dot green"></span> 2xx OK <span class="pill-badge">{logStats.count2xx}</span>
                </button>
              {/if}
              {#if logStats.count3xx > 0}
                <button 
                  class="log-pill-btn status-3xx-pill" 
                  class:active={logStatusFilter === '3xx'} 
                  onclick={() => logStatusFilter = '3xx'}
                >
                  <span class="pill-dot blue"></span> 3xx Redirect <span class="pill-badge">{logStats.count3xx}</span>
                </button>
              {/if}
              {#if logStats.count4xx > 0}
                <button 
                  class="log-pill-btn status-4xx-pill" 
                  class:active={logStatusFilter === '4xx'} 
                  onclick={() => logStatusFilter = '4xx'}
                >
                  <span class="pill-dot amber"></span> 4xx Client Err <span class="pill-badge">{logStats.count4xx}</span>
                </button>
              {/if}
              {#if logStats.count5xx > 0}
                <button 
                  class="log-pill-btn status-5xx-pill" 
                  class:active={logStatusFilter === '5xx'} 
                  onclick={() => logStatusFilter = '5xx'}
                >
                  <span class="pill-dot red"></span> 5xx Server Err <span class="pill-badge">{logStats.count5xx}</span>
                </button>
              {/if}
            </div>

            <div class="log-view-toggle">
              <button 
                class="view-mode-btn" 
                class:active={logViewMode === 'structured'} 
                onclick={() => logViewMode = 'structured'}
                title="Structured Human-Readable Stream"
              >
                <ListFilter size={13} /> Structured
              </button>
              <button 
                class="view-mode-btn" 
                class:active={logViewMode === 'raw'} 
                onclick={() => logViewMode = 'raw'}
                title="Raw Monospace Console"
              >
                <TerminalSquare size={13} /> Raw
              </button>
            </div>
          </div>

          {#if logLoading}
            <div class="center-state"><div class="spinner"></div></div>
          {:else if logError}
            <EmptyState
              icon={FileText}
              title="Could not read this log"
              description={logError}
              actionLabel="Retry"
              onAction={() => loadLog()}
            />
          {:else if filteredLogEntries.length === 0}
            <div class="editor-empty" style="min-height: 280px;">
              <FileText size={36} style="color: var(--color-text-muted);" />
              <p style="font-size: 14px; font-weight: 600; margin-top: 8px;">No log entries found</p>
              <p class="ov-since">Try changing your search query or status filter.</p>
            </div>
          {:else if logViewMode === 'structured'}
            <div class="structured-log-stream">
              {#each filteredLogEntries as entry, idx}
                {@const dayKey = entry.formattedTime?.slice(0, 10) ?? ''}
                {@const prevDayKey = idx > 0 ? (filteredLogEntries[idx - 1].formattedTime?.slice(0, 10) ?? '') : ''}
                {#if dayKey && dayKey !== prevDayKey}
                  <div class="log-day-separator"><span>{dayKey}</span></div>
                {/if}
                {#if entry.type === 'access'}
                  <div 
                    class="log-row-card access-card"
                    class:expanded={expandedLogIndex === idx}
                    onclick={() => expandedLogIndex = expandedLogIndex === idx ? null : idx}
                    role="button"
                    tabindex="0"
                    onkeydown={(e) => { if (e.key === 'Enter') expandedLogIndex = expandedLogIndex === idx ? null : idx; }}
                  >
                    <div class="log-row-main">
                      <!-- Status Code Badge -->
                      <span class="status-code-badge status-{entry.statusCategory}">
                        {entry.status} {entry.statusText}
                      </span>

                      <!-- HTTP Method -->
                      <span class="method-badge method-{entry.method?.toLowerCase()}">
                        {entry.method}
                      </span>

                      <!-- Path -->
                      <span class="log-path" title={entry.path}>
                        {entry.path}
                      </span>

                      <!-- IP & Client -->
                      <div class="log-client-group">
                        <span class="log-ip">{entry.ip}</span>
                        {#if entry.clientBrowser}
                          <span class="client-badge">{entry.clientBrowser}</span>
                        {/if}
                      </div>

                      <!-- Size -->
                      <span class="log-size">{entry.formattedSize}</span>

                      <!-- Time -->
                      <span class="log-time" title={entry.timestamp}>{entry.formattedTime}</span>

                      <ChevronDown size={14} class="log-expand-icon" style={expandedLogIndex === idx ? 'transform: rotate(180deg);' : ''} />
                    </div>

                    <!-- Expanded Detailed View -->
                    {#if expandedLogIndex === idx}
                      <div class="log-row-expanded" role="presentation" onclick={(e) => e.stopPropagation()}>
                        <div class="expanded-grid">
                          <div class="exp-item">
                            <span class="exp-label">Request URI:</span>
                            <span class="exp-value font-mono">{entry.path}</span>
                          </div>
                          <div class="exp-item">
                            <span class="exp-label">Remote Client IP:</span>
                            <span class="exp-value font-mono">{entry.ip}</span>
                          </div>
                          {#if entry.referer}
                            <div class="exp-item full-width">
                              <span class="exp-label">Referer:</span>
                              <span class="exp-value">{entry.referer}</span>
                            </div>
                          {/if}
                          {#if entry.userAgent}
                            <div class="exp-item full-width">
                              <span class="exp-label">User-Agent:</span>
                              <span class="exp-value">{entry.userAgent}</span>
                            </div>
                          {/if}
                          <div class="exp-item full-width raw-line-box">
                            <span class="exp-label">Raw Entry:</span>
                            <div class="raw-copy-row">
                              <code>{entry.raw}</code>
                              <button class="raw-copy-btn" onclick={() => copyLogLine(entry.raw)} title="Copy raw line">
                                <Copy size={12} />
                              </button>
                            </div>
                          </div>
                        </div>
                      </div>
                    {/if}
                  </div>
                {:else if entry.type === 'error'}
                  <div 
                    class="log-row-card error-card"
                    class:expanded={expandedLogIndex === idx}
                    onclick={() => expandedLogIndex = expandedLogIndex === idx ? null : idx}
                    role="button"
                    tabindex="0"
                    onkeydown={(e) => { if (e.key === 'Enter') expandedLogIndex = expandedLogIndex === idx ? null : idx; }}
                  >
                    <div class="log-row-main">
                      <span class="status-code-badge {logLevelClass(entry.logLevel)}">
                        [{entry.logLevel?.toUpperCase()}]
                      </span>
                      <span class="log-error-msg" title={entry.errorMessage}>
                        {entry.errorMessage}
                      </span>
                      {#if entry.ip}
                        <span class="log-ip">{entry.ip}</span>
                      {/if}
                      <span class="log-time" title={entry.timestamp}>{entry.formattedTime}</span>
                      <ChevronDown size={14} class="log-expand-icon" style={expandedLogIndex === idx ? 'transform: rotate(180deg);' : ''} />
                    </div>

                    {#if expandedLogIndex === idx}
                      <div class="log-row-expanded" role="presentation" onclick={(e) => e.stopPropagation()}>
                        <div class="raw-copy-row">
                          <code>{entry.raw}</code>
                          <button class="raw-copy-btn" onclick={() => copyLogLine(entry.raw)} title="Copy raw line">
                            <Copy size={12} />
                          </button>
                        </div>
                      </div>
                    {/if}
                  </div>
                {:else}
                  <div class="log-row-card generic-card">
                    <div class="raw-copy-row">
                      <code>{entry.raw}</code>
                      <button class="raw-copy-btn" onclick={() => copyLogLine(entry.raw)} title="Copy raw line">
                        <Copy size={12} />
                      </button>
                    </div>
                  </div>
                {/if}
              {/each}
            </div>
          {:else}
            <!-- Raw Mode -->
            <div class="raw-terminal-view">
              <div class="raw-terminal-header">
                <span>
                  {selectedLog} — {rawLines.filter((line: any) => line.trim()).length} lines
                  <em class="raw-filter-note">raw file content, unmodified</em>
                  {#if logStatusFilter !== 'all'}
                    <em class="raw-filter-note">status filter applies to the structured view</em>
                  {/if}
                </span>
                <div style="display:flex; gap:6px; align-items:center;">
                  <Button
                    variant="outline"
                    size="sm"
                    onclick={() => (rawWrap = !rawWrap)}
                    title={rawWrap ? 'Wrap long lines: on' : 'Wrap long lines: off'}
                  >
                    <WrapText size={12} /> {rawWrap ? 'Wrap on' : 'Wrap off'}
                  </Button>
                  <Button variant="outline" size="sm" onclick={() => copyLogLine(rawLogContent)}>
                    <Copy size={12} /> Copy shown
                  </Button>
                </div>
              </div>

              <div class="raw-viewport" class:wrap={rawWrap}>
                {#each rawLines as line, index}
                  <div
                    class="raw-line {rawLineSeverity(line)}"
                    title={line || 'blank line'}
                  >
                    <span class="raw-gutter" aria-hidden="true">{index + 1}</span>
                    <span class="raw-text">{line || '\u00A0'}</span>
                  </div>
                {/each}
                {#if rawLines.length === 0}
                  <div class="raw-line"><span class="raw-gutter" aria-hidden="true">1</span><span class="raw-text text-muted">(empty)</span></div>
                {/if}
              </div>
            </div>
          {/if}
        </div>

      <!-- ══ ANALYTICS ══════════════════════════════════════════════════════════ -->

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
.ov-since {
    font-size: 11.5px;
    color: var(--color-text-secondary);
    margin: 0;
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
.editor-empty {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 12px;
    color: var(--color-text-muted);
  }
.log-tab-container {
    display: flex;
    flex-direction: column;
    gap: 12px;
    height: 100%;
    min-height: 0;
  }
.log-control-ribbon {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    flex-wrap: wrap;
    padding-bottom: 2px;
  }
.log-status-pills {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
  }
.log-pill-btn {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 4px 10px;
    border-radius: 6px;
    border: 1px solid var(--color-border);
    background: var(--color-bg-raised);
    color: var(--color-text-secondary);
    font-size: 11.5px;
    font-weight: 500;
    cursor: pointer;
    transition: all 0.15s ease;
  }
.log-pill-btn:hover {
    border-color: var(--color-border-hover);
    color: var(--color-text-primary);
  }
.log-pill-btn.active {
    background: var(--color-bg-card);
    border-color: var(--color-accent);
    color: var(--color-accent);
    box-shadow: 0 0 10px rgba(0, 218, 243, 0.15);
  }
.pill-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
  }
.pill-dot.green { background: var(--color-success); }
.pill-dot.blue { background: var(--color-info); }
.pill-dot.amber { background: var(--color-warning); }
.pill-dot.red { background: var(--color-error); }
.pill-badge {
    background: var(--color-bg-hover);
    padding: 1px 5px;
    border-radius: 4px;
    font-size: 10px;
    font-weight: 600;
  }
.log-view-toggle {
    display: flex;
    align-items: center;
    background: var(--color-bg-raised);
    border: 1px solid var(--color-border);
    border-radius: 6px;
    padding: 2px;
    gap: 2px;
  }
.view-mode-btn {
    display: flex;
    align-items: center;
    gap: 5px;
    padding: 4px 10px;
    border-radius: 4px;
    border: none;
    background: transparent;
    color: var(--color-text-muted);
    font-size: 11.5px;
    font-weight: 500;
    cursor: pointer;
    transition: all 0.15s ease;
  }
.view-mode-btn:hover {
    color: var(--color-text-primary);
  }
.view-mode-btn.active {
    background: var(--color-bg-card);
    color: var(--color-text-primary);
    box-shadow: 0 1px 4px rgba(0, 0, 0, 0.2);
  }
.structured-log-stream {
    display: flex;
    flex-direction: column;
    gap: 6px;
    overflow-y: auto;
    max-height: calc(100vh - 280px);
    padding-right: 4px;
    padding-bottom: 24px;
  }
.log-row-card {
    display: flex;
    flex-direction: column;
    flex-shrink: 0;
    min-height: 40px;
    background: var(--color-bg-card, #0f172a);
    border: 1px solid var(--color-border, #1e293b);
    border-radius: 8px;
    transition: border-color 0.15s ease, box-shadow 0.15s ease;
    overflow: hidden;
  }
.log-row-card:hover {
    border-color: var(--color-border-hover, #334155);
    background: var(--color-bg-hover, var(--color-bg-raised));
  }
.log-row-card.expanded {
    border-color: var(--color-accent, #00daf3);
    box-shadow: 0 4px 16px rgba(0, 0, 0, 0.25);
  }
.log-row-main {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 9px 14px;
    cursor: pointer;
    font-size: 12px;
    min-height: 40px;
    box-sizing: border-box;
    flex-shrink: 0;
  }
.status-code-badge {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    padding: 2px 8px;
    border-radius: 5px;
    font-family: var(--font-mono);
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.02em;
    min-width: 68px;
    flex-shrink: 0;
  }
.method-badge {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    padding: 1px 7px;
    border-radius: 4px;
    font-family: var(--font-mono);
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.04em;
    min-width: 46px;
    flex-shrink: 0;
    background: var(--color-bg-raised, #1e293b);
    color: var(--color-text-secondary, #94a3b8);
    border: 1px solid var(--color-border, #334155);
  }
.log-path {
    flex: 1;
    font-family: var(--font-mono);
    font-size: 12px;
    font-weight: 600;
    color: var(--color-text-primary, #f8fafc);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    min-width: 0;
  }
.log-error-msg {
    flex: 1;
    color: var(--color-text-secondary, #cbd5e1);
    font-size: 12px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    min-width: 0;
  }
.log-client-group {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-shrink: 0;
  }
.log-ip {
    font-family: var(--font-mono);
    font-size: 11.5px;
    font-weight: 500;
    color: var(--color-text-secondary, #94a3b8);
    background: var(--color-bg-raised, #1e293b);
    border: 1px solid var(--color-border, #334155);
    padding: 2px 7px;
    border-radius: 4px;
  }
.client-badge {
    font-size: 10.5px;
    font-weight: 500;
    color: var(--color-text-muted, #64748b);
    background: var(--color-bg-raised, #1e293b);
    border: 1px solid var(--color-border, #334155);
    padding: 1px 6px;
    border-radius: 4px;
  }
.log-size {
    font-family: var(--font-mono);
    font-size: 11.5px;
    font-weight: 500;
    color: var(--color-text-muted, #94a3b8);
    min-width: 55px;
    text-align: right;
    flex-shrink: 0;
  }
.log-time {
    font-family: var(--font-mono);
    font-size: 11px;
    font-weight: 500;
    color: var(--color-text-muted, #94a3b8);
    min-width: 60px;
    text-align: right;
    flex-shrink: 0;
  }
.log-expand-icon {
    color: var(--color-text-muted, #64748b);
    transition: transform 0.18s ease;
    flex-shrink: 0;
  }
.log-row-expanded {
    padding: 12px 14px;
    background: rgba(0, 0, 0, 0.25);
    border-top: 1px solid var(--color-border, #1e293b);
    animation: fadeIn 0.15s ease both;
  }
.expanded-grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
    font-size: 12px;
  }
.exp-item {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
.exp-item.full-width {
    grid-column: 1 / -1;
  }
.exp-label {
    font-size: 10.5px;
    font-weight: 600;
    color: var(--color-text-muted, #64748b);
    text-transform: uppercase;
    letter-spacing: 0.03em;
  }
.exp-value {
    color: var(--color-text-secondary, #cbd5e1);
    word-break: break-all;
  }
.raw-copy-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    background: rgba(0, 0, 0, 0.35);
    padding: 8px 12px;
    border-radius: 6px;
    border: 1px solid var(--color-border, #334155);
    margin-top: 4px;
  }
.raw-copy-row code {
    font-family: var(--font-mono);
    font-size: 11px;
    color: #94a3b8;
    word-break: break-all;
    white-space: pre-wrap;
    flex: 1;
  }
.raw-copy-btn {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 24px;
    height: 24px;
    border-radius: 4px;
    border: 1px solid var(--color-border, #334155);
    background: var(--color-bg-raised, #1e293b);
    color: var(--color-text-muted, #94a3b8);
    cursor: pointer;
    transition: all 0.15s ease;
    flex-shrink: 0;
  }
.raw-copy-btn:hover {
    color: var(--color-text-primary, #ffffff);
    border-color: var(--color-accent, #00daf3);
  }
.raw-terminal-view {
    display: flex;
    flex-direction: column;
    gap: 8px;
    height: 100%;
  }
.raw-terminal-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    font-size: 12px;
    color: var(--color-text-muted);
  }
.raw-viewport {
    flex: 1;
    min-height: 350px;
    max-height: calc(100vh - 300px);
    overflow: auto;
    padding: 8px 0;
    background: var(--color-bg-base);
    border: 1px solid var(--color-border);
    border-radius: 8px;
    font-family: var(--font-mono);
    font-size: 11.5px;
    line-height: 1.55;
  }
.raw-line {
    display: flex;
    gap: 12px;
    padding: 0 12px;
    white-space: pre;
  }
.raw-viewport.wrap .raw-line {
    white-space: pre-wrap;
    word-break: break-word;
  }
.raw-viewport.wrap .raw-text {
    white-space: pre-wrap;
    word-break: break-word;
  }
.raw-gutter {
    position: sticky;
    left: 0;
    flex: 0 0 52px;
    text-align: right;
    color: var(--color-text-muted);
    opacity: 0.55;
    user-select: none;
    background: var(--color-bg-base);
  }
.raw-text {
    color: var(--color-text-secondary);
  }
:global(html.light-mode) .log-row-card, :global([data-theme="light"]) .log-row-card {
    background: #FFFFFF !important;
    border: 1px solid #CBD5E1 !important;
    box-shadow: 0 1px 3px rgba(0, 0, 0, 0.05) !important;
  }
:global(html.light-mode) .log-row-card:hover, :global([data-theme="light"]) .log-row-card:hover {
    background: #F8FAFC !important;
    border-color: #94A3B8 !important;
  }
:global(html.light-mode) .log-path, :global([data-theme="light"]) .log-path {
    color: #0F172A !important;
  }
:global(html.light-mode) .log-error-msg, :global([data-theme="light"]) .log-error-msg {
    color: #991B1B !important;
  }
:global(html.light-mode) .log-ip, :global([data-theme="light"]) .log-ip {
    background: #F1F5F9 !important;
    color: #0F172A !important;
    border: 1px solid #CBD5E1 !important;
  }
:global(html.light-mode) .client-badge, :global([data-theme="light"]) .client-badge {
    background: #F1F5F9 !important;
    color: #334155 !important;
    border: 1px solid #CBD5E1 !important;
  }
:global(html.light-mode) .log-size, :global([data-theme="light"]) .log-size {
    color: #334155 !important;
  }
:global(html.light-mode) .log-time, :global([data-theme="light"]) .log-time {
    color: #475569 !important;
  }
:global(html.light-mode) .log-expand-icon, :global([data-theme="light"]) .log-expand-icon {
    color: #64748B !important;
  }
:global(html.light-mode) .method-badge, :global([data-theme="light"]) .method-badge {
    background: #F8FAFC !important;
    border: 1px solid #CBD5E1 !important;
  }
:global(html.light-mode) .log-pill-btn, :global([data-theme="light"]) .log-pill-btn {
    background: #FFFFFF !important;
    border: 1px solid #CBD5E1 !important;
    color: #334155 !important;
  }
:global(html.light-mode) .log-pill-btn:hover, :global([data-theme="light"]) .log-pill-btn:hover {
    background: #F8FAFC !important;
    color: #0F172A !important;
    border-color: #94A3B8 !important;
  }
:global(html.light-mode) .log-pill-btn.active, :global([data-theme="light"]) .log-pill-btn.active {
    background: #EFF6FF !important;
    border-color: #2563EB !important;
    color: #1D4ED8 !important;
  }
:global(html.light-mode) .pill-badge, :global([data-theme="light"]) .pill-badge {
    background: #F1F5F9 !important;
    color: #0F172A !important;
  }
:global(html.light-mode) .log-view-toggle, :global([data-theme="light"]) .log-view-toggle {
    background: #F1F5F9 !important;
    border: 1px solid #CBD5E1 !important;
  }
:global(html.light-mode) .view-mode-btn, :global([data-theme="light"]) .view-mode-btn {
    color: #475569 !important;
  }
:global(html.light-mode) .view-mode-btn.active, :global([data-theme="light"]) .view-mode-btn.active {
    background: #FFFFFF !important;
    color: #0F172A !important;
    box-shadow: 0 1px 3px rgba(0, 0, 0, 0.1) !important;
  }
:global(html.light-mode) .log-row-expanded, :global([data-theme="light"]) .log-row-expanded {
    background: #F8FAFC !important;
    border-top: 1px solid #CBD5E1 !important;
  }
:global(html.light-mode) .exp-label, :global([data-theme="light"]) .exp-label {
    color: #64748B !important;
  }
:global(html.light-mode) .exp-value, :global([data-theme="light"]) .exp-value {
    color: #0F172A !important;
  }
:global(html.light-mode) .raw-copy-row, :global([data-theme="light"]) .raw-copy-row {
    background: #F1F5F9 !important;
    border: 1px solid #CBD5E1 !important;
  }
:global(html.light-mode) .raw-copy-row code, :global([data-theme="light"]) .raw-copy-row code {
    color: #0F172A !important;
  }
:global(html.light-mode) .raw-copy-btn, :global([data-theme="light"]) .raw-copy-btn {
    background: #FFFFFF !important;
    border: 1px solid #CBD5E1 !important;
    color: #475569 !important;
  }
:global(html.light-mode) .raw-copy-btn:hover, :global([data-theme="light"]) .raw-copy-btn:hover {
    border-color: #2563EB !important;
    color: #1D4ED8 !important;
  }
.log-day-separator {
    display: flex;
    align-items: center;
    gap: 10px;
    margin: 10px 0 6px;
    font-size: 10.5px;
    font-weight: 700;
    letter-spacing: 0.05em;
    color: var(--color-text-muted);
  }
.log-day-separator::after {
    content: '';
    flex: 1;
    height: 1px;
    background: var(--color-border);
  }
@keyframes pulse {0%, 100% { opacity: 1; transform: scale(1); }50% { opacity: 0.5; transform: scale(0.9); }
}
.status-code-badge.status-2xx {
    background: rgba(34, 197, 94, 0.14);
    color: #4ade80;
    border: 1px solid rgba(34, 197, 94, 0.35);
  }
.status-code-badge.status-3xx {
    background: rgba(14, 165, 233, 0.14);
    color: #38bdf8;
    border: 1px solid rgba(14, 165, 233, 0.35);
  }
.status-code-badge.status-4xx {
    background: rgba(245, 158, 11, 0.14);
    color: #fbbf24;
    border: 1px solid rgba(245, 158, 11, 0.35);
  }
.status-code-badge.status-5xx {
    background: rgba(239, 68, 68, 0.14);
    color: #f87171;
    border: 1px solid rgba(239, 68, 68, 0.35);
  }
.status-code-badge.status-other {
    background: rgba(148, 163, 184, 0.14);
    color: #cbd5e1;
    border: 1px solid rgba(148, 163, 184, 0.35);
  }
.method-badge.method-get { color: #00daf3; border-color: rgba(0, 218, 243, 0.35); background: rgba(0, 218, 243, 0.08); }
.method-badge.method-post { color: #60a5fa; border-color: rgba(96, 165, 250, 0.35); background: rgba(96, 165, 250, 0.08); }
.method-badge.method-put, .method-badge.method-patch { color: #fbbf24; border-color: rgba(251, 191, 36, 0.35); background: rgba(251, 191, 36, 0.08); }
.method-badge.method-delete { color: #f87171; border-color: rgba(248, 113, 113, 0.35); background: rgba(248, 113, 113, 0.08); }
:global(html.light-mode) .status-code-badge.status-2xx, :global([data-theme="light"]) .status-code-badge.status-2xx {
    background: #DCFCE7 !important;
    color: #15803D !important;
    border: 1px solid #86EFAC !important;
  }
:global(html.light-mode) .status-code-badge.status-3xx, :global([data-theme="light"]) .status-code-badge.status-3xx {
    background: #E0F2FE !important;
    color: #0369A1 !important;
    border: 1px solid #7DD3FC !important;
  }
:global(html.light-mode) .status-code-badge.status-4xx, :global([data-theme="light"]) .status-code-badge.status-4xx {
    background: #FEF3C7 !important;
    color: #B45309 !important;
    border: 1px solid #FCD34D !important;
  }
:global(html.light-mode) .status-code-badge.status-5xx, :global([data-theme="light"]) .status-code-badge.status-5xx {
    background: #FEE2E2 !important;
    color: #B91C1C !important;
    border: 1px solid #FCA5A5 !important;
  }
:global(html.light-mode) .status-code-badge.status-other, :global([data-theme="light"]) .status-code-badge.status-other {
    background: #F1F5F9 !important;
    color: #334155 !important;
    border: 1px solid #CBD5E1 !important;
  }
:global(html.light-mode) .method-badge.method-get, :global([data-theme="light"]) .method-badge.method-get { color: #0284C7 !important; border-color: #7DD3FC !important; background: #F0F9FF !important; }
:global(html.light-mode) .method-badge.method-post, :global([data-theme="light"]) .method-badge.method-post { color: #2563EB !important; border-color: #93C5FD !important; background: #EFF6FF !important; }
:global(html.light-mode) .method-badge.method-put, :global(html.light-mode) .method-badge.method-patch, :global([data-theme="light"]) .method-badge.method-put, :global([data-theme="light"]) .method-badge.method-patch { color: #D97706 !important; border-color: #FCD34D !important; background: #FFFBEB !important; }
:global(html.light-mode) .method-badge.method-delete, :global([data-theme="light"]) .method-badge.method-delete { color: #DC2626 !important; border-color: #FCA5A5 !important; background: #FEF2F2 !important; }

:global(.raw-line.sev-4) {
    border-left: 2px solid var(--color-warning);
    background: var(--color-warning-muted);
  }
:global(.raw-line.sev-5) {
    border-left: 2px solid var(--color-error);
    background: var(--color-error-muted);
  }

</style>
