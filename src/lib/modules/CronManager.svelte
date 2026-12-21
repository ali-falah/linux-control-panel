<script lang="ts">
  import { onMount } from 'svelte';
  import Button from '../components/ui/Button.svelte';
  import Badge from '../components/ui/Badge.svelte';
  import EmptyState from '../components/ui/EmptyState.svelte';
  import TabGroup from '../components/ui/TabGroup.svelte';
  import SearchBar from '../components/ui/SearchBar.svelte';
  import Toggle from '../components/ui/Toggle.svelte';
  import KpiCard from '../components/ui/KpiCard.svelte';

  import { invoke } from '@tauri-apps/api/core';
  import { open } from '@tauri-apps/plugin-dialog';
  import {
    Clock, Plus, Trash2, RefreshCw, ShieldAlert, FolderOpen,
    Copy, Check, Timer, CalendarClock, Info, Lock, User, PlayCircle
  } from '@lucide/svelte';
  import { uiStore } from '../stores/ui.svelte.ts';
  import { statusStore } from '../stores/status.svelte.ts';
  import PageHeader from '../components/PageHeader.svelte';
  import SideDrawer from '../components/SideDrawer.svelte';
  import {
    scheduleError, nextRun, humanizeSchedule,
    relativeLabel, relativePast, absoluteLabel, epochLabel
  } from '../utils/cronSchedule.ts';
  import CronJobsView from './cron-manager/CronJobsView.svelte';
  import CronTimersView from './cron-manager/CronTimersView.svelte';
  import CronAddDrawer from './cron-manager/CronAddDrawer.svelte';

  interface CronJob {
    id: string;
    schedule: string;
    command: string;
    user: string;
    source: 'user' | 'system';
    file: string;
    raw: string;
    editable: boolean;
    occurrence: number;
  }

  interface CronState {
    user: string;
    jobs: CronJob[];
    errors: string[];
  }

  interface SystemdTimer {
    unit: string;
    activates: string;
    description: string;
    enabled: boolean;
    active: boolean;
    state: string;
    status: string;
    next_run: number | null;
    last_run: number | null;
  }

  type View = 'cron' | 'timers';
  type Scope = 'all' | 'user' | 'system';
  type TimerScope = 'all' | 'active' | 'inactive';

  let view = $state<View>(
    uiStore.targetSubTab && ['cron', 'timers'].includes(uiStore.targetSubTab)
      ? (uiStore.targetSubTab as View)
      : 'cron'
  );
  if (uiStore.targetSubTab && ['cron', 'timers'].includes(uiStore.targetSubTab)) {
    uiStore.targetSubTab = null;
  }

  let cronState = $state<CronState>({ user: '', jobs: [], errors: [] });
  let timers = $state<SystemdTimer[]>([]);
  let loading = $state(true);
  let loaded = $state(false);
  let loadError = $state('');
  let timerError = $state('');

  let showAdd = $state(false);
  let adding = $state(false);
  let newSchedule = $state('0 3 * * *');
  let newCommand = $state('');
  let filterQuery = $state('');
  let scope = $state<Scope>('all');
  let timerScope = $state<TimerScope>('all');
  let copiedId = $state<string | null>(null);
  let nowTick = $state(Date.now());

  // ── View data ─────────────────────────────────────────────────────────
  const scheduleViews = $derived.by(() => {
    nowTick;
    const views = new Map<string, { human: string; next: Date | null; relative: string; absolute: string }>();
    for (const job of cronState.jobs) {
      if (views.has(job.schedule)) continue;
      const next = nextRun(job.schedule);
      views.set(job.schedule, {
        human: humanizeSchedule(job.schedule),
        next,
        relative: next
          ? relativeLabel(next, nowTick)
          : (job.schedule.trim().toLowerCase() === '@reboot' ? 'At boot' : '—'),
        absolute: next ? absoluteLabel(next) : ''
      });
    }
    return views;
  });

  const userJobCount = $derived(cronState.jobs.filter((job) => job.source === 'user').length);
  const systemJobCount = $derived(cronState.jobs.filter((job) => job.source === 'system').length);
  const enabledTimerCount = $derived(timers.filter((timer) => timer.enabled).length);
  const activeTimerCount = $derived(timers.filter((timer) => timer.active).length);

  const nextEvent = $derived.by(() => {
    nowTick;
    let best: { at: number; label: string; hint: string; short: string } | null = null;

    for (const timer of timers) {
      if (!timer.next_run) continue;
      const at = timer.next_run * 1000;
      if (!best || at < best.at) {
        best = {
          at,
          label: timer.unit,
          hint: 'systemd timer',
          short: timer.unit.replace(/\.timer$/, '')
        };
      }
    }
    for (const job of cronState.jobs) {
      const next = scheduleViews.get(job.schedule)?.next;
      if (!next) continue;
      if (!best || next.getTime() < best.at) {
        const binary = job.command.trim().split(/\s+/)[0] ?? job.command;
        best = {
          at: next.getTime(),
          label: job.command,
          hint: job.schedule,
          short: binary.split('/').pop() || binary
        };
      }
    }
    return best;
  });

  const visibleJobs = $derived.by(() => {
    const query = filterQuery.trim().toLowerCase();
    const list = cronState.jobs.filter((job) => {
      if (scope === 'user' && job.source !== 'user') return false;
      if (scope === 'system' && job.source !== 'system') return false;
      if (!query) return true;
      return [
        job.command,
        job.schedule,
        job.user,
        job.file,
        scheduleViews.get(job.schedule)?.human ?? ''
      ].some((value) => value.toLowerCase().includes(query));
    });

    return list.sort((a, b) => {
      if (a.source !== b.source) return a.source === 'user' ? -1 : 1;
      const nextA = scheduleViews.get(a.schedule)?.next?.getTime() ?? Number.MAX_SAFE_INTEGER;
      const nextB = scheduleViews.get(b.schedule)?.next?.getTime() ?? Number.MAX_SAFE_INTEGER;
      return nextA - nextB || a.raw.localeCompare(b.raw);
    });
  });

  const visibleTimers = $derived.by(() => {
    const query = filterQuery.trim().toLowerCase();
    return timers.filter((timer) => {
      if (timerScope === 'active' && !timer.active) return false;
      if (timerScope === 'inactive' && timer.active) return false;
      if (!query) return true;
      return [timer.unit, timer.activates, timer.description, timer.status]
        .some((value) => value.toLowerCase().includes(query));
    });
  });

  const errors = $derived([
    ...cronState.errors,
    ...(timerError ? [`Systemd timers: ${timerError}`] : [])
  ]);

  const scheduleValid = $derived(scheduleError(newSchedule) === null);
  const previewHuman = $derived(scheduleValid ? humanizeSchedule(newSchedule) : '');
  const previewNext = $derived.by(() => {
    nowTick;
    if (!scheduleValid) return '';
    const next = nextRun(newSchedule);
    return next ? `${relativeLabel(next, nowTick)} · ${absoluteLabel(next)}` : 'Runs once at boot';
  });
  const canSave = $derived(newCommand.trim().length > 0 && scheduleValid);

  // ── Data ──────────────────────────────────────────────────────────────
  async function loadData() {
    loading = true;
    statusStore.setBusy('Loading scheduled tasks…');
    try {
      const [cronResult, timerResult] = await Promise.allSettled([
        invoke<CronState>('list_cron_jobs'),
        invoke<SystemdTimer[]>('cron_list_timers')
      ]);

      let anySuccess = false;
      if (cronResult.status === 'fulfilled') {
        cronState = cronResult.value;
        anySuccess = true;
      } else {
        cronState = {
          user: cronState.user,
          jobs: [],
          errors: [`Your crontab could not be read: ${cronResult.reason}`]
        };
      }

      if (timerResult.status === 'fulfilled') {
        timers = timerResult.value;
        timerError = '';
        anySuccess = true;
      } else {
        timers = [];
        timerError = String(timerResult.reason);
      }

      loadError = anySuccess ? '' : 'Scheduled task data is unavailable.';
      statusStore.setLastCommand('crontab -l; systemctl list-timers', 0, anySuccess);
    } catch (error) {
      loadError = String(error);
      statusStore.setLastCommand('crontab -l; systemctl list-timers', 1, false);
    } finally {
      loading = false;
      loaded = true;
      statusStore.clearBusy();
    }
  }

  async function addJob() {
    if (!canSave || adding) return;
    adding = true;
    statusStore.setBusy('Adding cron job…');
    const entry = `${newSchedule.trim()} ${newCommand.trim()}`;
    try {
      await invoke('add_cron_job', { schedule: newSchedule, command: newCommand });
      statusStore.setLastCommand(`crontab - (append) <<< "${entry}"`, 0, true);
      uiStore.addToast('Job added to your crontab', 'success');
      showAdd = false;
      newCommand = '';
      await loadData();
    } catch (error) {
      statusStore.setLastCommand(`crontab - (append) <<< "${entry}"`, 1, false);
      uiStore.addToast(`Could not add the job: ${error}`, 'error');
    } finally {
      adding = false;
      statusStore.clearBusy();
    }
  }

  function confirmDelete(job: CronJob) {
    uiStore.confirm(
      'Delete scheduled task',
      `This removes the line from your crontab:\n\n${job.raw}\n\n${humanizeSchedule(job.schedule)}`,
      () => doDelete(job),
      true
    );
  }

  async function doDelete(job: CronJob) {
    statusStore.setBusy('Deleting cron job…');
    try {
      await invoke('delete_cron_job', { raw: job.raw, occurrence: job.occurrence });
      statusStore.setLastCommand(`crontab - (remove) <<< "${job.raw}"`, 0, true);
      uiStore.addToast('Job deleted', 'success');
      await loadData();
    } catch (error) {
      statusStore.setLastCommand(`crontab - (remove) <<< "${job.raw}"`, 1, false);
      uiStore.addToast(`Could not delete the job: ${error}`, 'error');
      await loadData();
    } finally {
      statusStore.clearBusy();
    }
  }

  async function copyJob(job: CronJob) {
    try {
      await navigator.clipboard.writeText(job.raw);
      copiedId = job.id;
      uiStore.addToast('Crontab line copied', 'success');
      setTimeout(() => { copiedId = null; }, 1500);
    } catch {
      uiStore.addToast('Could not copy the line', 'error');
    }
  }

  async function toggleTimer(timer: SystemdTimer, enable: boolean) {
    statusStore.setBusy(`${enable ? 'Enabling' : 'Disabling'} ${timer.unit}…`);
    try {
      await invoke('cron_toggle_timer', { unit: timer.unit, enable });
      uiStore.addToast(`Timer ${timer.unit} ${enable ? 'enabled' : 'disabled'}`, 'success');
      statusStore.setLastCommand(`systemctl ${enable ? 'enable' : 'disable'} --now ${timer.unit}`, 0, true);
      await loadData();
    } catch (error) {
      const message = String(error);
      if (message.includes('Admin mode is off')) {
        uiStore.addToast('Turn on Admin mode in the status bar to change timers.', 'warning');
      } else {
        uiStore.addToast(`Could not update ${timer.unit}: ${message}`, 'error');
      }
      statusStore.setLastCommand(`systemctl ${enable ? 'enable' : 'disable'} --now ${timer.unit}`, 1, false);
      // The switch flips locally first; reload so it mirrors the real cronState.
      await loadData();
    } finally {
      statusStore.clearBusy();
    }
  }

  function setPreset(preset: string) {
    newSchedule = preset;
  }

  async function browseFile() {
    try {
      const selected = await open({
        multiple: false,
        filters: [{ name: 'Scripts', extensions: ['sh', 'bash', 'py', 'pl'] }]
      });
      if (selected && typeof selected === 'string') newCommand = selected;
    } catch (error) {
      uiStore.addToast(`Could not open the file dialog: ${error}`, 'error');
    }
  }

  onMount(() => {
    loadData();
    const timer = setInterval(() => { nowTick = Date.now(); }, 30_000);
    return () => clearInterval(timer);
  });
</script>

<div class="module-page">
  <PageHeader title="Scheduled Tasks" subtitle="Cron jobs and systemd timers on this machine">
    <TabGroup
      size="sm"
      tabs={[
        { id: 'cron', label: 'Cron Jobs', count: cronState.jobs.length },
        { id: 'timers', label: 'Systemd Timers', count: timers.length }
      ]}
      bind:activeTab={view}
      onchange={() => (filterQuery = '')}
    />
    <button class="header-refresh-btn" onclick={loadData} disabled={loading}>
      <RefreshCw size={14} class={loading ? 'animate-spin-slow' : ''} /> Reload
    </button>
    {#if view === 'cron'}
      <Button size="sm" variant="primary" onclick={() => (showAdd = true)}>
        <Plus size={14} /> Add Job
      </Button>
    {/if}
  </PageHeader>

  <div class="cron-overview">
    <KpiCard icon={User} value={userJobCount} label="Your jobs" subtext={cronState.user || 'crontab'} />
    <KpiCard icon={Lock} value={systemJobCount} label="System jobs" subtext="read-only" />
    <KpiCard
      icon={Timer}
      value={enabledTimerCount}
      label="Timers enabled"
      subtext={`${activeTimerCount} running`}
    />
    <KpiCard
      icon={PlayCircle}
      value={nextEvent ? relativeLabel(new Date(nextEvent.at), nowTick) : '—'}
      label="Next run"
      subtext={nextEvent ? nextEvent.short : 'Nothing yet'}
      title={nextEvent ? `${nextEvent.label} — ${nextEvent.hint}` : 'No upcoming run found'}
    />
  </div>

  {#if errors.length > 0}
    <div class="cron-notice" role="status">
      <ShieldAlert size={16} />
      <div>
        <strong>Some schedules could not be read</strong>
        {#each errors as error}
          <p>{error}</p>
        {/each}
      </div>
    </div>
  {/if}

  {#if !loaded && loading}
    <div class="cron-card cron-loading">
      <RefreshCw size={22} class="animate-spin-slow" />
      <span>Loading scheduled tasks…</span>
    </div>
  {:else if !loaded && loadError}
    <EmptyState
      icon={ShieldAlert}
      title="Scheduled task data unavailable"
      description={loadError}
      actionLabel="Retry"
      actionIcon={RefreshCw}
      onAction={loadData}
    />
  {:else if view === 'cron'}
<CronJobsView
{confirmDelete}
{copiedId}
{copyJob}
{cronState}
bind:filterQuery
{scheduleViews}
bind:scope
bind:showAdd
{systemJobCount}
{userJobCount}
{view}
{visibleJobs}
/>
  {:else}
<CronTimersView
{activeTimerCount}
bind:filterQuery
{loading}
{nowTick}
bind:timerScope
{timers}
{toggleTimer}
{view}
{visibleTimers}
/>
  {/if}
</div>

<CronAddDrawer
{addJob}
{adding}
{browseFile}
{canSave}
{cronState}
bind:loading
bind:newCommand
bind:newSchedule
{previewHuman}
{previewNext}
{scheduleValid}
{setPreset}
bind:showAdd
/>

<style>
.cron-overview {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(180px, 1fr));
    gap: 8px;
    flex-shrink: 0;
  }
.cron-loading {
    flex-direction: row;
    align-items: center;
    justify-content: center;
    gap: 10px;
    padding: 54px 24px;
    color: var(--color-text-muted);
    font-size: 13px;
  }
.cron-notice {
    display: flex;
    align-items: flex-start;
    gap: 9px;
    padding: 10px 13px;
    border-radius: 9px;
    background: var(--color-warning-muted);
    color: var(--color-warning);
    font-size: 11.5px;
    flex-shrink: 0;
  }
.cron-notice strong {
    display: block;
    font-size: 12px;
    margin-bottom: 2px;
  }
.cron-notice p {
    margin: 1px 0 0;
    color: var(--color-text-secondary);
    line-height: 1.4;
  }
</style>
