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

  let { activeCategory = $bindable(), activeSeverity = $bindable(), activeView = $bindable(), criticalCount, effectiveScore, getCategoryIcon, getScoreColor, getScoreLabel, mutedIds, report, scoreHistory, sparklinePath }: any = $props();
</script>

      <!-- ── Top Row: Score + Category Breakdown ── -->
      <div class="top-row">

        <!-- Compact Redesigned Score Card -->
        <div class="score-card glass-panel">
          <div class="score-card-header">
            <h3>Security Score</h3>
            <span class="verdict-tag" style="background: {getScoreColor(effectiveScore)}18; color: {getScoreColor(effectiveScore)}; border: 1px solid {getScoreColor(effectiveScore)}40;">
              {getScoreLabel(effectiveScore)}
            </span>
          </div>

          <div class="score-card-body">
            <!-- Compact Ring Gauge -->
            <div class="score-gauge-compact" style="--score-color: {getScoreColor(effectiveScore)}">
              <svg viewBox="0 0 100 100" class="gauge-svg">
                <circle class="gauge-bg" cx="50" cy="50" r="40"></circle>
                <circle class="gauge-fill" cx="50" cy="50" r="40"
                  style="stroke-dasharray: {effectiveScore * 2.513} 251.3;"></circle>
              </svg>
              <div class="score-text-compact">{effectiveScore}<span class="pct">%</span></div>
            </div>

            <div class="score-info-wrap">
              {#if criticalCount > 0}
                <div class="critical-alert-compact">
                  <ShieldAlert size={13} />
                  <span>{criticalCount} Critical issue{criticalCount > 1 ? 's' : ''}</span>
                </div>
              {:else}
                <div class="clean-alert-compact">
                  <ShieldCheck size={13} />
                  <span>No Critical Vulnerabilities</span>
                </div>
              {/if}

              <!-- Sparkline history -->
              {#if scoreHistory.length >= 2}
                <div class="sparkline-wrap-compact">
                  <span class="sparkline-label">History</span>
                  <svg class="sparkline" viewBox="0 0 110 26" preserveAspectRatio="none">
                    <path d={sparklinePath(scoreHistory)} class="sparkline-path" />
                    {#if scoreHistory.length > 0}
                      {@const lastX = 2 + ((scoreHistory.length - 1) / (scoreHistory.length - 1)) * 106}
                      {@const minV = Math.min(...scoreHistory)}
                      {@const range = Math.max(Math.max(...scoreHistory) - minV, 10)}
                      {@const lastY = 26 - 2 - ((scoreHistory[scoreHistory.length - 1] - minV) / range) * 22}
                      <circle cx={lastX} cy={lastY} r="2" fill={getScoreColor(report.score)} />
                    {/if}
                  </svg>
                </div>
              {/if}
            </div>
          </div>

          <div class="issue-stats-compact">
            <button
              type="button"
              onclick={() => activeSeverity = activeSeverity === 'Critical' ? 'all' : 'Critical'}
              class="stat-pill critical clickable"
              class:active={activeSeverity === 'Critical'}
              aria-pressed={activeSeverity === 'Critical'}
            >
              <XCircle size={11} />
              {report.findings.filter((f: any) => f.severity === 'Critical' && !f.is_resolved).length} Critical
            </button>
            <button
              type="button"
              onclick={() => activeSeverity = activeSeverity === 'Warning' ? 'all' : 'Warning'}
              class="stat-pill warning clickable"
              class:active={activeSeverity === 'Warning'}
              aria-pressed={activeSeverity === 'Warning'}
            >
              <AlertTriangle size={11} />
              {report.findings.filter((f: any) => f.severity === 'Warning' && !f.is_resolved).length} Warnings
            </button>
            <button
              type="button"
              onclick={() => activeSeverity = activeSeverity === 'Good' ? 'all' : 'Good'}
              class="stat-pill good clickable"
              class:active={activeSeverity === 'Good'}
              aria-pressed={activeSeverity === 'Good'}
            >
              <CheckCircle2 size={11} />
              {report.findings.filter((f: any) => f.is_resolved).length} Passed
            </button>
            {#if mutedIds.length > 0}
              <button
                type="button"
                onclick={() => { activeView = activeView === 'muted' ? 'all' : 'muted'; activeSeverity = 'all'; activeCategory = 'all'; }}
                class="stat-pill muted clickable"
                class:active={activeView === 'muted'}
                aria-pressed={activeView === 'muted'}
                title="Score excludes these {mutedIds.length} finding{mutedIds.length !== 1 ? 's' : ''}"
              >
                <EyeOff size={11} />
                {mutedIds.length} Muted
              </button>
            {/if}
          </div>
        </div>

        <!-- Category Breakdown (Reduced width by 10%) -->
        <div class="category-grid-wrap">
          <div class="category-grid">
            {#each report.category_scores as cs}
              {@const CatIcon = getCategoryIcon(cs.category)}
              {@const isRuntime = cs.category === 'Runtime Threats'}
              <button
                class="cat-card glass-panel {activeCategory === cs.category ? 'cat-active' : ''} {isRuntime && cs.issues > 0 ? 'cat-threat' : ''}"
                aria-pressed={activeCategory === cs.category}
                onclick={() => activeCategory = activeCategory === cs.category ? 'all' : cs.category}
                style="--cat-color: {isRuntime ? (cs.issues > 0 ? 'var(--color-error)' : 'var(--color-success)') : getScoreColor(cs.score)}"
              >
                <div class="cat-header">
                  <CatIcon size={15} />
                  <span class="cat-name">{cs.category.replace(' & ', ' &\u200B')}</span>
                  {#if cs.issues > 0}
                    <span class="cat-badge">{cs.issues}</span>
                  {/if}
                </div>
                {#if isRuntime}
                  <div class="cat-bar-wrap">
                    {#if cs.issues === 0}
                      <span style="font-size: 11px; color: var(--color-success); font-weight: 600;">✓ Clean</span>
                    {:else}
                      <span style="font-size: 11px; color: var(--color-error); font-weight: 600;">{cs.issues} active threat{cs.issues !== 1 ? 's' : ''}</span>
                    {/if}
                  </div>
                {:else}
                  <div class="cat-bar-wrap">
                    <div class="cat-bar">
                      <div class="cat-bar-fill" style="width: {cs.score}%; background: {getScoreColor(cs.score)}"></div>
                    </div>
                    <span class="cat-score">{cs.score}%</span>
                  </div>
                {/if}
              </button>
            {/each}
          </div>
        </div>
      </div>

<style>

.top-row {
    margin-top: 4px;
    margin-bottom: 8px;
    display: grid;
    grid-template-columns: 360px minmax(0, 1fr);
    gap: 12px;
    align-items: start;
    flex-shrink: 0;
  }
.glass-panel {
    background: rgba(255, 255, 255, 0.03);
    border: 1px solid rgba(255, 255, 255, 0.07);
    border-radius: 14px;
    padding: 16px;
  }
.score-card {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 14px 16px;
  }
.score-card-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }
.score-card-header h3 {
    margin: 0;
    font-size: 12px;
    font-weight: 600;
    color: var(--color-text-secondary);
    text-transform: uppercase;
    letter-spacing: 0.5px;
  }
.verdict-tag {
    font-size: 11px;
    font-weight: 700;
    padding: 2px 8px;
    border-radius: 12px;
    letter-spacing: 0.02em;
  }
.score-card-body {
    display: flex;
    align-items: center;
    gap: 12px;
  }
.score-gauge-compact {
    position: relative;
    width: 72px;
    height: 72px;
    flex-shrink: 0;
    display: flex;
    align-items: center;
    justify-content: center;
  }
.gauge-svg {
    transform: rotate(-90deg);
    width: 100%;
    height: 100%;
    filter: drop-shadow(0 0 6px var(--score-color));
  }
.gauge-bg {
    fill: none;
    stroke: rgba(255, 255, 255, 0.08);
    stroke-width: 9;
  }
.gauge-fill {
    fill: none;
    stroke: var(--score-color);
    stroke-width: 9;
    stroke-linecap: round;
    transition: stroke-dasharray 1.2s cubic-bezier(0.4, 0, 0.2, 1);
  }
.score-text-compact {
    position: absolute;
    font-size: 20px;
    font-weight: 700;
    color: var(--score-color);
    letter-spacing: -0.5px;
  }
.score-text-compact .pct {
    font-size: 10px;
    opacity: 0.7;
    font-weight: 400;
  }
.score-info-wrap {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-width: 0;
  }
.critical-alert-compact {
    display: flex;
    align-items: center;
    gap: 5px;
    background: rgba(239, 68, 68, 0.12);
    border: 1px solid rgba(239, 68, 68, 0.25);
    color: var(--color-error);
    font-size: 11px;
    font-weight: 600;
    padding: 4px 8px;
    border-radius: 6px;
  }
.clean-alert-compact {
    display: flex;
    align-items: center;
    gap: 5px;
    background: rgba(34, 197, 94, 0.12);
    border: 1px solid rgba(34, 197, 94, 0.25);
    color: var(--color-success);
    font-size: 11px;
    font-weight: 600;
    padding: 4px 8px;
    border-radius: 6px;
  }
.sparkline-wrap-compact {
    display: flex;
    align-items: center;
    gap: 6px;
  }
.sparkline-wrap-compact .sparkline-label {
    font-size: 10px;
    color: var(--color-text-muted);
    text-transform: uppercase;
    letter-spacing: 0.05em;
  }
.sparkline {
    flex: 1;
    height: 26px;
    overflow: visible;
  }
.sparkline-path {
    fill: none;
    stroke: var(--color-accent);
    stroke-width: 1.5;
    stroke-linejoin: round;
    stroke-linecap: round;
  }
.issue-stats-compact {
    display: flex;
    gap: 4px;
    flex-wrap: wrap;
    justify-content: space-between;
    width: 100%;
  }
.stat-pill {
    display: flex;
    align-items: center;
    gap: 3px;
    font-size: 10.5px;
    font-weight: 600;
    padding: 3px 6px;
    border-radius: 5px;
  }
.stat-pill.clickable {
    cursor: pointer;
    border: 1px solid transparent;
    font-family: inherit;
    transition: all 0.2s ease;
  }
.stat-pill.clickable:hover {
    filter: brightness(1.2);
  }
.stat-pill.clickable.active {
    background: var(--color-accent) !important;
    border-color: var(--color-accent) !important;
    color: var(--color-text-on-accent) !important;
  }
.stat-pill.critical { background: rgba(239,68,68,.12); color: var(--color-error); }
.stat-pill.warning { background: rgba(251,191,36,.12); color: var(--color-warning); }
.stat-pill.good { background: rgba(34,197,94,.12); color: var(--color-success); }
.stat-pill.muted { background: rgba(255,255,255,.07); color: var(--color-text-muted); }
.stat-pill.muted.active { background: rgba(255,255,255,.14); color: var(--color-text-secondary); }
.category-grid-wrap {
    width: 100%;
  }
.category-grid {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 8px;
    align-content: start;
  }
.cat-card {
    background: var(--color-bg-card);
    border: 1px solid var(--color-border);
    border-radius: 14px;
    padding: 9px 11px;
    cursor: pointer;
    transition: all 0.18s ease;
    text-align: left;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
.cat-card:hover {
    background: rgba(255, 255, 255, 0.05);
    border-color: var(--cat-color);
  }
.cat-card.cat-active {
    background: color-mix(in srgb, var(--cat-color) 10%, transparent);
    border-color: var(--cat-color);
  }
.cat-card.cat-threat {
    border-color: rgba(239, 68, 68, 0.4);
    background: rgba(239, 68, 68, 0.05);
    animation: threat-pulse 2.5s ease-in-out infinite;
  }
.cat-card.cat-threat:hover {
    border-color: rgba(239, 68, 68, 0.7);
    background: rgba(239, 68, 68, 0.1);
  }
.cat-header {
    display: flex;
    align-items: center;
    gap: 6px;
    color: var(--cat-color);
    font-size: 11px;
    font-weight: 600;
  }
.cat-name {
    flex: 1;
    color: var(--color-text-primary);
    font-size: 11px;
  }
.cat-badge {
    background: rgba(239, 68, 68, 0.2);
    color: var(--color-error);
    font-size: 10px;
    font-weight: 700;
    padding: 1px 5px;
    border-radius: 9999px;
  }
.cat-bar-wrap {
    display: flex;
    align-items: center;
    gap: 6px;
  }
.cat-bar {
    flex: 1;
    height: 4px;
    background: rgba(255, 255, 255, 0.08);
    border-radius: 2px;
    overflow: hidden;
  }
.cat-bar-fill {
    height: 100%;
    border-radius: 2px;
    transition: width 0.8s ease;
  }
.cat-score {
    font-size: 10.5px;
    font-weight: 700;
    color: var(--cat-color);
    width: 30px;
    text-align: right;
  }
@media (prefers-reduced-motion: reduce) {
.cat-card.cat-threat { animation: none; }
.gauge-fill { transition: none; }
.cat-bar-fill { transition: none; }
}
:global(html.light-mode) .cat-bar {
    background: #E5E7EB !important;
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
