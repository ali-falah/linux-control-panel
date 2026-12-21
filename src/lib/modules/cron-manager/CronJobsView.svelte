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

    type Scope = 'all' | 'user' | 'system';
  let { confirmDelete, copiedId, copyJob, cronState, filterQuery = $bindable(), scheduleViews, scope = $bindable(), showAdd = $bindable(), systemJobCount, userJobCount, view, visibleJobs }: any = $props();
</script>

    <section class="cron-card">
      <div class="card-head">
        <span class="head-chip"><CalendarClock size={15} /></span>
        <div class="head-copy">
          <h3>Command schedules</h3>
          <p>
            {cronState.user ? `${cronState.user}'s crontab` : 'Your crontab'}
            {#if systemJobCount > 0}· plus {systemJobCount} read-only system {systemJobCount === 1 ? 'entry' : 'entries'}{/if}
          </p>
        </div>
        <div class="head-tools">
          <div class="seg" role="group" aria-label="Filter by scope">
            {#each [
              { id: 'all' as Scope, label: 'All', count: cronState.jobs.length },
              { id: 'user' as Scope, label: 'Yours', count: userJobCount },
              { id: 'system' as Scope, label: 'System', count: systemJobCount }
            ] as option}
              <button
                type="button"
                class:active={scope === option.id}
                aria-pressed={scope === option.id}
                onclick={() => (scope = option.id)}
              >
                {option.label}<span>{option.count}</span>
              </button>
            {/each}
          </div>
          <SearchBar
            bind:value={filterQuery}
            placeholder="Filter jobs…"
            style="width: 200px"
          />
        </div>
      </div>

      {#if visibleJobs.length === 0}
        <div class="card-empty">
          <EmptyState
            icon={filterQuery || scope !== 'all' ? Info : Clock}
            title={filterQuery || scope !== 'all' ? 'No jobs match this view' : 'No scheduled commands'}
            description={filterQuery
              ? `Nothing matched "${filterQuery}". Try a different term.`
              : 'Commands added here run on the schedule you choose, using your account.'}
            actionLabel={filterQuery || scope !== 'all' ? 'Clear filters' : 'Add your first job'}
            actionIcon={filterQuery || scope !== 'all' ? undefined : Plus}
            onAction={() => {
              if (filterQuery || scope !== 'all') {
                filterQuery = '';
                scope = 'all';
              } else {
                showAdd = true;
              }
            }}
          />
        </div>
      {:else}
        <div class="task-list">
          {#each visibleJobs as job (job.id)}
            {@const scheduleView = scheduleViews.get(job.schedule)}
            <div class="task-row" class:readonly={!job.editable}>
              <span class="task-chip"><Clock size={13} /></span>

              <div class="task-main">
                <div class="task-top">
                  <span class="task-title">{scheduleView?.human ?? 'Custom schedule'}</span>
                  <code class="task-raw">{job.schedule}</code>
                  <span class="next-chip" title={scheduleView?.absolute || 'No upcoming run'}>
                    <PlayCircle size={11} />{scheduleView?.relative ?? '—'}
                  </span>
                </div>
                <div class="task-bottom">
                  <code class="task-command" title={job.command}>{job.command}</code>
                </div>
              </div>

              <div class="task-meta">
                {#if job.source === 'user'}
                  <Badge variant="info"><User size={10} /> {job.user}</Badge>
                {:else}
                  <Badge variant="muted" title={job.file}><Lock size={10} /> {job.user}</Badge>
                  <span class="source-path" title={job.file}>{job.file}</span>
                {/if}
              </div>

              <div class="task-actions">
                <button
                  type="button"
                  class="action-btn"
                  onclick={() => copyJob(job)}
                  title="Copy the crontab line"
                  aria-label="Copy the crontab line"
                >
                  {#if copiedId === job.id}<Check size={14} />{:else}<Copy size={14} />{/if}
                </button>
                {#if job.editable}
                  <button
                    type="button"
                    class="action-btn danger"
                    onclick={() => confirmDelete(job)}
                    title="Delete this job"
                    aria-label="Delete this job"
                  >
                    <Trash2 size={14} />
                  </button>
                {:else}
                  <span class="lock-note" title="System cron files are shown read-only">read-only</span>
                {/if}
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
.task-row.readonly {
    background: color-mix(in srgb, var(--color-text-muted) 3%, transparent);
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
.task-row.readonly .task-chip {
    background: color-mix(in srgb, var(--color-text-muted) 12%, transparent);
    color: var(--color-text-muted);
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
.task-title {
    font-size: 12.5px;
    font-weight: 650;
    color: var(--color-text-primary);
    white-space: nowrap;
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
.task-bottom {
    display: flex;
    align-items: baseline;
    gap: 6px;
    min-width: 0;
  }
.task-command {
    font-family: var(--font-mono);
    font-size: 11.5px;
    color: var(--color-text-secondary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
.task-row.readonly .task-command {
    color: var(--color-text-muted);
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
.action-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 26px;
    height: 26px;
    padding: 0;
    border: none;
    border-radius: 6px;
    background: transparent;
    color: var(--color-text-muted);
    cursor: pointer;
    transition: background 0.14s ease, color 0.14s ease;
  }
.action-btn:hover {
    background: var(--color-bg-hover);
    color: var(--color-text-primary);
  }
.action-btn.danger:hover {
    background: var(--color-error-muted);
    color: var(--color-error);
  }
.lock-note {
    font-size: 9.5px;
    font-weight: 600;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: var(--color-text-muted);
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


  .task-raw {
    font-family: var(--font-mono);
    font-size: 10.5px;
    color: var(--color-text-muted);
    padding: 0 5px;
    border-radius: 4px;
    background: color-mix(in srgb, var(--color-text-muted) 8%, transparent);
    white-space: nowrap;
    flex-shrink: 0;
  }
</style>
