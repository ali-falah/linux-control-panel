<script lang="ts">
  import { onMount } from 'svelte';
  import Button from '../../components/ui/Button.svelte';
  import Badge from '../../components/ui/Badge.svelte';
  import EmptyState from '../../components/ui/EmptyState.svelte';
  import TabGroup from '../../components/ui/TabGroup.svelte';
  import SearchBar from '../../components/ui/SearchBar.svelte';
  import Toggle from '../../components/ui/Toggle.svelte';
  import KpiCard from '../../components/ui/KpiCard.svelte';

  import { invoke } from '@tauri-apps/api/core';
  import { open } from '@tauri-apps/plugin-dialog';
  import {
    Clock, Plus, Trash2, RefreshCw, ShieldAlert, FolderOpen,
    Copy, Check, Timer, CalendarClock, Info, Lock, User, PlayCircle
  } from '@lucide/svelte';
  import { uiStore } from '../../stores/ui.svelte.ts';
  import { statusStore } from '../../stores/status.svelte.ts';
  import PageHeader from '../../components/PageHeader.svelte';
  import SideDrawer from '../../components/SideDrawer.svelte';
  import {
    scheduleError, nextRun, humanizeSchedule,
    relativeLabel, relativePast, absoluteLabel, epochLabel
  } from '../../utils/cronSchedule.ts';

    type TimerScope = 'all' | 'active' | 'inactive';
  let { activeTimerCount, filterQuery = $bindable(), loading, nowTick, timerScope = $bindable(), timers, toggleTimer, view, visibleTimers }: any = $props();
</script>

    <section class="cron-card">
      <div class="card-head">
        <span class="head-chip"><Timer size={15} /></span>
        <div class="head-copy">
          <h3>Systemd timers</h3>
          <p>Boot-enabled state and the unit each timer activates</p>
        </div>
        <div class="head-tools">
          <div class="seg" role="group" aria-label="Filter by run state">
            {#each [
              { id: 'all' as TimerScope, label: 'All', count: timers.length },
              { id: 'active' as TimerScope, label: 'Running', count: activeTimerCount },
              { id: 'inactive' as TimerScope, label: 'Stopped', count: timers.length - activeTimerCount }
            ] as option}
              <button
                type="button"
                class:active={timerScope === option.id}
                aria-pressed={timerScope === option.id}
                onclick={() => (timerScope = option.id)}
              >
                {option.label}<span>{option.count}</span>
              </button>
            {/each}
          </div>
          <SearchBar
            bind:value={filterQuery}
            placeholder="Filter timers…"
            style="width: 200px"
          />
        </div>
      </div>

      {#if visibleTimers.length === 0}
        <div class="card-empty">
          <EmptyState
            icon={filterQuery || timerScope !== 'all' ? Info : Timer}
            title={filterQuery || timerScope !== 'all' ? 'No timers match this view' : 'No systemd timers'}
            description={filterQuery
              ? `Nothing matched "${filterQuery}". Try a different term.`
              : 'This system has no timer units installed.'}
            actionLabel={filterQuery || timerScope !== 'all' ? 'Clear filters' : ''}
            onAction={() => {
              filterQuery = '';
              timerScope = 'all';
            }}
          />
        </div>
      {:else}
        <div class="task-list">
          {#each visibleTimers as timer (timer.unit)}
            <div class="task-row">
              <span class="task-chip timer"><Timer size={13} /></span>

              <div class="task-main">
                <div class="task-top">
                  <code class="task-unit">{timer.unit}</code>
                  <span class="state-chip" class:on={timer.active} class:off={!timer.active}>
                    <span class="state-dot"></span>{timer.status}
                  </span>
                  {#if timer.next_run}
                    <span class="next-chip" title={epochLabel(timer.next_run)}>
                      <PlayCircle size={11} />{relativeLabel(new Date(timer.next_run * 1000), nowTick)}
                    </span>
                  {:else}
                    <span class="next-chip muted"><PlayCircle size={11} />no next run</span>
                  {/if}
                </div>
                <div class="task-bottom">
                  <span class="task-desc" title={timer.description || timer.activates}>
                    {timer.description || `Activates ${timer.activates}`}
                  </span>
                  {#if timer.last_run}
                    <span class="task-sub">· last ran {relativePast(timer.last_run, nowTick)}</span>
                  {/if}
                </div>
              </div>

              <div class="task-meta">
                <code class="source-path" title={timer.activates}>{timer.activates}</code>
              </div>

              <div class="task-actions timer-actions">
                <span class="switch-caption" class:on={timer.enabled}>
                  {timer.enabled ? 'Enabled' : 'Disabled'}
                </span>
                <Toggle
                  checked={timer.enabled}
                  disabled={loading}
                  onToggle={(value) => toggleTimer(timer, value)}
                  aria-label={`Enable ${timer.unit} at boot`}
                  title="Enabled at boot — switching also starts or stops the timer"
                />
              </div>
            </div>
          {/each}
        </div>
      {/if}
    </section>

<style>

.cron-card {
    background: var(--color-bg-card);
    border: 1px solid var(--color-border);
    border-radius: 12px;
    overflow: hidden;
    display: flex;
    flex-direction: column;
    flex: 0 1 auto;
    min-height: 0;
  }
.card-head {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 12px 14px;
    background: var(--color-bg-raised);
    border-bottom: 1px solid var(--color-border-subtle);
    flex-wrap: wrap;
  }
.head-chip {
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border-radius: 8px;
    background: var(--color-accent-muted);
    color: var(--color-accent);
    flex-shrink: 0;
  }
.head-copy {
    min-width: 0;
  }
.head-copy h3 {
    margin: 0;
    font-size: 13px;
    font-weight: 700;
    color: var(--color-text-primary);
  }
.head-copy p {
    margin: 1px 0 0;
    font-size: 10.5px;
    color: var(--color-text-muted);
  }
.head-tools {
    margin-left: auto;
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
  }
.seg {
    display: inline-flex;
    align-items: center;
    gap: 2px;
    padding: 2px;
    border-radius: 8px;
    background: var(--color-bg-card);
  }
.seg button {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    height: 24px;
    padding: 0 9px;
    border: none;
    border-radius: 6px;
    background: transparent;
    color: var(--color-text-muted);
    font-size: 11px;
    font-weight: 600;
    font-family: var(--font-sans);
    cursor: pointer;
    transition: background 0.15s ease, color 0.15s ease;
  }
.seg button span {
    font-family: var(--font-mono);
    font-size: 9.5px;
    padding: 0 4px;
    border-radius: 999px;
    background: color-mix(in srgb, var(--color-text-muted) 14%, transparent);
  }
.seg button:hover {
    color: var(--color-text-primary);
    background: var(--color-bg-hover);
  }
.seg button.active {
    background: var(--color-accent-muted);
    color: var(--color-accent);
  }
.seg button.active span {
    background: color-mix(in srgb, var(--color-accent) 22%, transparent);
  }
.task-list {
    overflow-y: auto;
    min-height: 0;
  }
.task-row {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 9px 14px;
    border-bottom: 1px solid var(--color-border-subtle);
    transition: background 0.14s ease;
  }
.task-row:last-child {
    border-bottom: none;
  }
.task-row:hover {
    background: var(--color-bg-hover);
  }
.task-chip {
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    border-radius: 7px;
    background: var(--color-accent-muted);
    color: var(--color-accent);
    flex-shrink: 0;
  }
.task-main {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
.task-top {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }
.task-unit {
    font-family: var(--font-mono);
    border-radius: 4px;
    white-space: nowrap;
    flex-shrink: 0;
    font-size: 12px;
    color: var(--color-text-primary);
    background: transparent;
    padding: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }
.next-chip {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 10.5px;
    font-weight: 600;
    color: var(--color-accent);
    background: var(--color-accent-muted);
    border-radius: 999px;
    padding: 1px 7px;
    white-space: nowrap;
    flex-shrink: 0;
  }
.next-chip.muted {
    color: var(--color-text-muted);
    background: color-mix(in srgb, var(--color-text-muted) 8%, transparent);
  }
.task-bottom {
    display: flex;
    align-items: baseline;
    gap: 6px;
    min-width: 0;
  }
.task-desc {
    font-size: 11.5px;
    color: var(--color-text-secondary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
.task-sub {
    font-size: 10.5px;
    color: var(--color-text-muted);
    white-space: nowrap;
    flex-shrink: 0;
  }
.state-chip {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 10px;
    font-weight: 600;
    color: var(--color-text-muted);
    white-space: nowrap;
    flex-shrink: 0;
  }
.state-chip.on {
    color: var(--color-success);
  }
.state-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--color-text-muted);
    box-shadow: 0 0 0 2px color-mix(in srgb, var(--color-text-muted) 18%, transparent);
  }
.state-chip.on .state-dot {
    background: var(--color-success);
    box-shadow: 0 0 0 2px color-mix(in srgb, var(--color-success) 20%, transparent);
  }
.task-meta {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-shrink: 0;
    max-width: 190px;
  }
.source-path {
    font-family: var(--font-mono);
    font-size: 10px;
    color: var(--color-text-muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 130px;
  }
.task-actions {
    display: flex;
    align-items: center;
    gap: 4px;
    flex-shrink: 0;
    min-width: 64px;
    justify-content: flex-end;
  }
.timer-actions {
    gap: 8px;
    min-width: 118px;
  }
.switch-caption {
    font-size: 10px;
    font-weight: 600;
    color: var(--color-text-muted);
    white-space: nowrap;
  }
.switch-caption.on {
    color: var(--color-success);
  }
.card-empty {
    padding: 18px;
  }
.card-empty :global(.empty-state-wrap),
  :global(html.light-mode) .card-empty :global(.empty-state-wrap) {
    border: none;
    background: transparent !important;
    padding: 34px 22px;
  }
</style>
