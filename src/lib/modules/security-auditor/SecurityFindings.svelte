<script lang="ts">
  import { onMount } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { open } from '@tauri-apps/plugin-shell';
  import { downloadDir } from '@tauri-apps/api/path';
  import { uiStore } from '../../stores/ui.svelte.ts';
  import { statusStore } from '../../stores/status.svelte.ts';
  import PageHeader from '../../components/PageHeader.svelte';
  import Button from '../../components/ui/Button.svelte';
  import TabGroup from '../../components/ui/TabGroup.svelte';
  import EmptyState from '../../components/ui/EmptyState.svelte';
  import GuideBanner from '../../components/ui/GuideBanner.svelte';
  import ContextMenu, { type ContextMenuItem } from '../../components/ui/ContextMenu.svelte';
  import { safeExport } from '../../utils/safeExport.ts';
  import {
    Shield, ShieldAlert, ShieldCheck, Info, CheckCircle2,
    AlertTriangle, XCircle, RefreshCw, Lock, Zap, Download,
    Server, Cpu, User, FolderLock, Network, Settings,
    ExternalLink, RotateCcw, FolderOpen, ChevronDown, Sparkles, EyeOff, Eye
  } from '@lucide/svelte';
  import AiSecurityAdvisorModal from '../../components/AiSecurityAdvisorModal.svelte';
  import { aiStore, getHardcodedFix } from '../../stores/aiStore.svelte.ts';

  let { activeCategory = $bindable(), activeSeverity = $bindable(), activeView = $bindable(), expandedId = $bindable(), exportDropdownItems, exportMenuPos, filteredFindings, fixingId, getSeverityColor, handleFix, isRevertable, loading, mutedIds, openReference, reviewedTamperIds = $bindable(), showExportDropdown = $bindable(), toggleExportDropdown, totalIssues, triggerAiAdvisor }: any = $props();
</script>

      <!-- ── Category Tabs + Findings ── -->
      <div class="findings-header">
        <div class="findings-header-right">
          <span class="issue-badge" class:has-issues={totalIssues > 0}>
            {#if activeSeverity !== 'all' || activeCategory !== 'all'}
              {filteredFindings.length} showing ({totalIssues} unresolved total)
            {:else}
              {totalIssues} issue{totalIssues !== 1 ? 's' : ''} total
            {/if}
          </span>

          <!-- Export lives with the findings summary it belongs to. -->
          <div class="export-dropdown-wrap">
            <button
              class="export-action-btn"
              onclick={(e) => toggleExportDropdown(e.currentTarget)}
              title="Export options"
              aria-label="Export options"
              aria-haspopup="menu"
              aria-expanded={showExportDropdown}
            >
              <Download size={14} />
              Export
              <ChevronDown size={12} />
            </button>
            <ContextMenu
              bind:isOpen={showExportDropdown}
              x={exportMenuPos.x}
              y={exportMenuPos.y}
              title="Export Report"
              minWidth="200px"
              items={exportDropdownItems}
            />
          </div>
        </div>
      </div>

        <div class="findings-list density-{uiStore.tableDensity}">
          {#each filteredFindings as finding, idx (finding.id || idx)}
            <div
              class="finding-card"
              class:resolved={finding.is_resolved}
              class:muted={mutedIds.includes(finding.id)}
              class:expanded={expandedId === finding.id}
              style="--sev-color: {getSeverityColor(finding.severity)}"
            >
              <!-- Card Header (always visible) -->
              <button
                class="finding-row"
                aria-expanded={expandedId === finding.id}
                onclick={() => expandedId = expandedId === finding.id ? null : finding.id}
              >
                <div class="finding-icon">
                  {#if finding.severity === 'Critical'}<XCircle size={18} />
                  {:else if finding.severity === 'Warning'}<AlertTriangle size={18} />
                  {:else if finding.severity === 'Good'}<CheckCircle2 size={18} />
                  {:else}<Info size={18} />{/if}
                </div>
                <div class="finding-main">
                  <div class="finding-title-row">
                    <span class="finding-title">{finding.title}</span>
                    <span class="sev-badge" style="background:{getSeverityColor(finding.severity)}20;color:{getSeverityColor(finding.severity)}">
                      {finding.severity}
                    </span>
                    {#if finding.tamper_flag}
                      <span class="sev-badge" style="background: rgba(245, 158, 11, 0.15); color: var(--color-warning); border: 1px solid rgba(245, 158, 11, 0.3); display: flex; align-items: center; gap: 4px;">
                        <AlertTriangle size={10} />
                        {finding.tamper_flag}
                      </span>
                    {/if}
                    {#if mutedIds.includes(finding.id)}
                      <span class="sev-badge" style="background:rgba(255,255,255,0.1); color:var(--color-text-muted); border: 1px solid rgba(255,255,255,0.2);">
                        MUTED
                      </span>
                    {/if}
                  </div>
                  <div class="finding-desc">{finding.description}</div>
                </div>
                <span class="cat-tag" style="margin-left: auto; align-self: center; flex-shrink: 0; font-size: 10px; padding: 2px 8px; border-radius: 4px; background: rgba(255, 255, 255, 0.07); color: var(--color-text-muted); border: 1px solid rgba(255, 255, 255, 0.1);">
                  {finding.category}
                </span>
                <div class="finding-expand-icon" class:rotated={expandedId === finding.id}>
                  <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                    <polyline points="6 9 12 15 18 9"></polyline>
                  </svg>
                </div>
              </button>

              <!-- Expanded Detail -->
              {#if expandedId === finding.id}
                <div class="finding-detail">
                  <div class="countermeasure-box">
                    <Zap size={14} />
                    <div>
                      <div class="cm-label">Countermeasure</div>
                      <div class="cm-text">{finding.countermeasure}</div>
                      {#if finding.category === 'Runtime Threats'}
                        <!-- Deep-link buttons: navigate directly to the relevant log tabs -->
                        <div style="display: flex; gap: 8px; margin-top: 10px; flex-wrap: wrap;">
                          <Button type="button" variant="outline" size="sm"
                            onclick={() => {
                              uiStore.preAppliedJournalPriority = 'all';
                              uiStore.targetSubTab = 'auth';
                              uiStore.setActiveTab('journal-logs');
                            }}
                          >
                            <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M20 21v-2a4 4 0 0 0-4-4H8a4 4 0 0 0-4 4v2"/><circle cx="12" cy="7" r="4"/></svg>
                            View Auth Events
                          </Button>
                          <Button type="button" variant="outline" size="sm"
                            onclick={() => {
                              uiStore.preAppliedJournalPriority = 'all';
                              uiStore.targetSubTab = 'audit';
                              uiStore.setActiveTab('journal-logs');
                            }}
                          >
                            <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"/><polyline points="14 2 14 8 20 8"/></svg>
                            View Command Audit
                          </Button>
                        </div>
                      {/if}
                    </div>
                  </div>

                  {#if finding.reference}
                    <button
                      type="button"
                      class="reference-row"
                      onclick={() => openReference(finding.reference ?? '', finding.title)}
                      title="Open Reference in Browser"
                    >
                      <ExternalLink size={12} />
                      <span>Reference: {finding.reference}</span>
                    </button>
                  {/if}

                  <div class="finding-actions">
                    <!-- ── Dry-run diff preview ─────────────────────────────── -->
                    {#if finding.has_auto_fix && !finding.is_resolved}
                      {@const hfix = getHardcodedFix(finding.id)}
                      {#if hfix}
                        <div class="dryrun-diff">
                          <div class="dryrun-header">
                            <Lock size={11} style="color:var(--color-success)" />
                            <span>Proposed Change</span>
                            <code class="dryrun-target">{hfix.target}</code>
                          </div>
                          <div class="dryrun-rows">
                            <div class="dryrun-row dryrun-del"><span class="dryrun-sign">−</span><code>{hfix.current_label}</code></div>
                            <div class="dryrun-row dryrun-add"><span class="dryrun-sign">+</span><code>{hfix.proposed_label}</code></div>
                          </div>
                        </div>
                      {/if}
                    {/if}

                    {#if uiStore.advancedFeatures && aiStore.enabled}
                      <Button
                        variant="outline"
                        size="sm"
                        onclick={() => triggerAiAdvisor(finding)}
                        title="Analyze finding & generate remediation command with Ollama AI"
                      >
                        <Sparkles size={13} style="color:var(--color-accent);" />
                        AI Advisor
                      </Button>
                    {/if}

                    {#if finding.has_auto_fix}
                      {#if !finding.is_resolved}
                        <!-- ── Tamper-flag gate ─────────────────────────── -->
                        {#if finding.tamper_flag && !reviewedTamperIds.includes(finding.id)}
                          <span class="tamper-block-label">
                            <AlertTriangle size={12} />
                            Review tamper warning before applying
                          </span>
                          <Button
                            variant="outline"
                            size="sm"
                            onclick={() => reviewedTamperIds = [...reviewedTamperIds, finding.id]}
                            title="Acknowledge the tamper warning and enable Apply Fix"
                          >
                            <Eye size={13} /> I've Reviewed
                          </Button>
                        {:else}
                          <Button
                            variant="primary"
                            size="sm"
                            onclick={() => handleFix(finding)}
                            disabled={fixingId === finding.id || loading}
                          >
                            {#if fixingId === finding.id}<div class="spinner-sm"></div>
                            {:else}<Lock size={13} />{/if}
                            Apply Fix
                          </Button>
                        {/if}
                      {/if}
                      {#if finding.is_resolved && isRevertable(finding)}
                        <Button
                          variant="outline"
                          size="sm"
                          onclick={() => handleFix(finding)}
                          disabled={fixingId === finding.id || loading}
                        >
                          {#if fixingId === finding.id}<div class="spinner-sm"></div>
                          {:else}<RotateCcw size={13} />{/if}
                          Revert
                        </Button>
                      {/if}
                    {:else if !finding.is_resolved}
                      <span class="manual-label">
                        <Info size={12} />
                        Manual remediation required
                      </span>
                    {/if}
                  </div>
                </div>
              {/if}
            </div>
          {/each}

          {#if filteredFindings.length === 0}
            {#if activeCategory === 'Runtime Threats'}
              <GuideBanner
                variant="success"
                icon={ShieldCheck}
                title="Zero Active Runtime Threats Detected"
                description="The correlation engine evaluated authentication and kernel audit activity for this range and found no violations."
                actionLabel="View Live Threats Log"
                onAction={() => {
                  uiStore.targetSubTab = 'threats';
                  uiStore.setActiveTab('journal-logs');
                }}
              />
            {:else}
              <EmptyState
                icon={ShieldCheck}
                title="No issues in this category"
                description={activeView === 'muted'
                  ? 'Every finding in this view is muted, so none are listed.'
                  : activeSeverity !== 'all'
                    ? `No ${activeSeverity} findings are listed under the current severity filter.`
                    : activeCategory !== 'all'
                      ? `Nothing needs attention in ${activeCategory}.`
                      : 'Every check in this view passed — nothing needs attention.'}
                actionLabel={activeView !== 'all' || activeSeverity !== 'all' || activeCategory !== 'all' ? 'Clear filters' : ''}
                onAction={() => { activeView = 'all'; activeSeverity = 'all'; activeCategory = 'all'; }}
              />
            {/if}
          {/if}
        </div>

<style>

.export-dropdown-wrap {
    position: relative;
    display: inline-block;
  }
.dryrun-diff {
    width: 100%;
    border: 1px solid rgba(255, 255, 255, 0.08);
    border-radius: 8px;
    overflow: hidden;
    margin-bottom: 10px;
  }
:global(html.light-mode) .dryrun-diff {
    border-color: #E2E8F0;
  }
.dryrun-header {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 6px 10px;
    background: rgba(34, 197, 94, 0.05);
    border-bottom: 1px solid rgba(255, 255, 255, 0.06);
    font-size: 11px;
    font-weight: 600;
    color: var(--color-success);
  }
:global(html.light-mode) .dryrun-header {
    background: rgba(22, 163, 74, 0.05);
    border-bottom-color: #E2E8F0;
  }
.dryrun-target {
    margin-left: auto;
    font-family: var(--font-mono);
    font-size: 10.5px;
    font-weight: 400;
    color: var(--color-text-muted);
    background: rgba(255,255,255,0.05);
    padding: 1px 5px;
    border-radius: 4px;
  }
.dryrun-rows { display: flex; flex-direction: column; }
.dryrun-row {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 10px;
    font-size: 11.5px;
  }
.dryrun-del { background: rgba(239, 68, 68, 0.08); }
.dryrun-add { background: rgba(34, 197, 94, 0.08); }
:global(html.light-mode) .dryrun-del { background: rgba(220, 38, 38, 0.06); }
:global(html.light-mode) .dryrun-add { background: rgba(22, 163, 74, 0.06); }
.dryrun-sign {
    font-family: var(--font-mono);
    font-weight: 700;
    font-size: 14px;
    width: 12px;
    flex-shrink: 0;
    text-align: center;
  }
.dryrun-del .dryrun-sign { color: var(--color-error); }
.dryrun-add .dryrun-sign { color: var(--color-success); }
.dryrun-del code { color: rgba(239, 68, 68, 0.85); font-family: var(--font-mono); }
.dryrun-add code { color: rgba(34, 197, 94, 0.9);  font-family: var(--font-mono); }
:global(html.light-mode) .dryrun-del code { color: #dc2626; }
:global(html.light-mode) .dryrun-add code { color: #16a34a; }
.tamper-block-label {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 11px;
    color: var(--color-warning);
    background: rgba(245, 158, 11, 0.10);
    border: 1px solid rgba(245, 158, 11, 0.25);
    padding: 4px 9px;
    border-radius: 6px;
  }
.findings-header {
    display: flex;
    justify-content: flex-end;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px;
    flex-shrink: 0;
    padding-bottom: 8px;
  }
.findings-header-right {
    display: flex;
    align-items: center;
    gap: 10px;
  }
.issue-badge {
    font-size: 11.5px;
    font-weight: 600;
    padding: 4px 12px;
    border-radius: 20px;
    background: rgba(255, 255, 255, 0.05);
    color: var(--color-text-secondary);
    border: 1px solid rgba(255, 255, 255, 0.08);
  }
.issue-badge.has-issues {
    background: rgba(239, 68, 68, 0.1);
    color: var(--color-error);
    border-color: rgba(239, 68, 68, 0.25);
  }
.findings-list {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding-bottom: 32px;
  }
.finding-card {
    background: var(--color-bg-card);
    border: 1px solid var(--color-border);
    border-left: 4px solid var(--sev-color);
    border-radius: 8px;
    overflow: hidden;
    transition: background 0.12s ease, border-color 0.12s ease;
    contain: layout style;
  }
.finding-card:hover {
    border-color: rgba(255, 255, 255, 0.1);
    border-left-color: var(--sev-color);
    background: rgba(255, 255, 255, 0.02);
  }
.finding-card.resolved {
    opacity: 0.65;
  }
.finding-card.muted {
    opacity: 0.45;
    border-left-color: var(--color-text-muted) !important;
  }
.finding-card.expanded {
    border-color: rgba(255, 255, 255, 0.1);
    border-left-color: var(--sev-color);
    background: rgba(255, 255, 255, 0.03);
  }
.finding-row {
    display: flex;
    gap: 14px;
    align-items: flex-start;
    padding: 14px 16px;
    width: 100%;
    background: none;
    border: none;
    color: inherit;
    cursor: pointer;
    text-align: left;
  }
.finding-row:hover { background: rgba(255,255,255,0.02); }

.findings-list:global(.density-compact) .finding-row { padding: 8px 12px; gap: 10px; }
.findings-list:global(.density-spacious) .finding-row { padding: 18px 20px; gap: 16px; }
.finding-icon {
    color: var(--sev-color);
    flex-shrink: 0;
    padding-top: 1px;
  }
.finding-main {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 0;
  }
.finding-title-row {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
  }
.finding-title {
    font-size: 14px;
    font-weight: 600;
    color: var(--color-text-primary);
  }
.sev-badge {
    font-size: 10px;
    padding: 2px 7px;
    border-radius: 9999px;
    text-transform: uppercase;
    font-weight: 700;
    letter-spacing: 0.3px;
  }
.cat-tag {
    font-size: 10px;
    padding: 2px 7px;
    border-radius: 4px;
    background: rgba(255, 255, 255, 0.07);
    color: var(--color-text-muted);
    font-weight: 500;
  }
.finding-desc {
    font-size: 12px;
    color: var(--color-text-secondary);
    line-height: 1.5;
  }
.finding-expand-icon {
    color: var(--color-text-muted);
    flex-shrink: 0;
    padding-top: 2px;
    transition: transform 0.2s ease;
  }
.finding-expand-icon.rotated {
    transform: rotate(180deg);
  }
.finding-detail {
    padding: 0 16px 14px 44px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    border-top: 1px solid rgba(255, 255, 255, 0.05);
  }
.countermeasure-box {
    display: flex;
    gap: 10px;
    align-items: flex-start;
    background: rgba(0, 218, 243, 0.06);
    border: 1px solid rgba(0, 218, 243, 0.15);
    border-radius: 8px;
    padding: 10px 12px;
    margin-top: 10px;
    font-size: 13px;
    color: var(--color-text-primary);
  }
.countermeasure-box :global(svg) {
    color: var(--color-accent);
    flex-shrink: 0;
    margin-top: 2px;
  }
.cm-label {
    font-size: 10px;
    text-transform: uppercase;
    letter-spacing: 0.5px;
    color: var(--color-accent);
    font-weight: 700;
    margin-bottom: 3px;
  }
.cm-text {
    font-size: 13px;
    color: var(--color-text-secondary);
    line-height: 1.5;
  }
.reference-row {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 11px;
    color: var(--color-text-muted);
    background: transparent;
    border: none;
    padding: 0;
    cursor: pointer;
    font-family: inherit;
    transition: color 0.15s ease;
  }
.reference-row:hover {
    color: var(--color-accent);
    text-decoration: underline;
  }
.finding-actions {
    display: flex;
    gap: 8px;
    align-items: center;
    flex-wrap: wrap;
  }
.manual-label {
    display: flex;
    align-items: center;
    gap: 5px;
    font-size: 12px;
    color: var(--color-text-muted);
    font-style: italic;
  }
.spinner-sm {
    width: 13px;
    height: 13px;
    border: 2px solid rgba(255,255,255,0.3);
    border-top-color: #fff;
    border-radius: 50%;
    animation: spin 0.7s linear infinite;
  }
:global(html.light-mode) .finding-card:hover,
  :global(html.light-mode) .finding-card.expanded {
    border-color: #D1D5DB !important;
    border-left: 4px solid var(--sev-color) !important;
    box-shadow: 0 4px 12px rgba(0, 0, 0, 0.08) !important;
    background: #FFFFFF !important;
  }
:global(html.light-mode) .countermeasure-box {
    background: rgba(37, 99, 235, 0.06) !important;
    border: 1px solid rgba(37, 99, 235, 0.2) !important;
    color: #111827 !important;
  }
:global(html.light-mode) .cm-text {
    color: #374151 !important;
  }
:global(html.light-mode) .cat-tag {
    background: #F3F4F6 !important;
    color: #374151 !important;
    border: 1px solid #E5E7EB !important;
  }
:global(html.light-mode) .issue-badge {
    background: #F3F4F6 !important;
    color: #374151 !important;
    border: 1px solid #E5E7EB !important;
  }
:global(html.light-mode) .issue-badge.has-issues {
    background: rgba(239, 68, 68, 0.1) !important;
    color: #DC2626 !important;
    border-color: rgba(239, 68, 68, 0.25) !important;
  }
@keyframes scan-pulse {
    0% { transform: scale(0.8); opacity: 0.8; }
    100% { transform: scale(1.4); opacity: 0; }
  }
@keyframes threat-pulse {
    0%, 100% { box-shadow: 0 0 0 0 rgba(239, 68, 68, 0); }
    50% { box-shadow: 0 0 8px 2px rgba(239, 68, 68, 0.15); }
  }
</style>
