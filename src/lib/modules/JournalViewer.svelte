<script lang="ts">
  import { onMount, onDestroy, untrack } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { listen } from '@tauri-apps/api/event';
  import { FileText, Code, FolderOpen } from '@lucide/svelte';
  import type { ContextMenuItem } from '../components/ui/ContextMenu.svelte';
  import { statusStore } from '../stores/status.svelte.ts';
  import { uiStore } from '../stores/ui.svelte.ts';
  import { csvCell } from '../utils/csv.ts';
  import { safeExport } from '../utils/safeExport.ts';
  import JournalHeader from './journal-viewer/JournalHeader.svelte';
  import JournalControls from './journal-viewer/JournalControls.svelte';
  import JournalAlerts from './journal-viewer/JournalAlerts.svelte';
  import JournalLogsTab from './journal-viewer/JournalLogsTab.svelte';
  import JournalAuthTab from './journal-viewer/JournalAuthTab.svelte';
  import JournalAuditTab from './journal-viewer/JournalAuditTab.svelte';
  import JournalThreatsTab from './journal-viewer/JournalThreatsTab.svelte';
  import JournalDetailDrawer from './journal-viewer/JournalDetailDrawer.svelte';
  import { formatTimestamp } from './journal-viewer/journalFormat';
  import type { JournalTab, LogItem } from './journal-viewer/types';

  // raw state: a large journal page is replaced wholesale, never mutated in
  // place — deep reactivity would proxy every one of the 20k entries
  let logs = $state.raw<any[]>([]);
  let isLoading = $state(false);
  /** True when the selected range holds more entries than we fetched */
  let journalTruncated = $state(false);
  /** Wall-clock time of the last fetch (ms) */
  let journalFetchMs = $state(0);
  /** Total number of entries the current range holds (0 = not known yet) */
  let journalTotalInRange = $state(0);
  /** Timestamp of the oldest entry we have — used to page further back */
  let journalOldestTs = $state<string | null>(null);
  let journalOldestCursor = $state<string | null>(null);
  let isLoadingOlder = $state(false);
  let journalError = $state('');
  let journalLoaded = $state(false);
  let fetchGeneration = 0;
  let authGeneration = 0;
  let auditGeneration = 0;
  let threatGeneration = 0;
  let authLoaded = $state(false);
  let auditLoaded = $state(false);
  let threatsLoaded = $state(false);
  let rangeBeforeCustom = $state('1');
  let lastNonCustomRange = $state('1');
  /** How many entries a single fetch may return */
  let maxEntries = $state(20000);

  // Backend filters (re-fetch journalctl)
  let currentUnitFilter = $state('');
  let filterPriority = $state('all');
  let journalUserScope = $state(false);
  let journalCurrentBoot = $state(false);
  let timeRange = $state('1'); // Default to last 24 hours (1 day)
  let customStartDate = $state('');
  let customStartTime = $state('00:00');
  let customEndDate = $state('');
  let customEndTime = $state('23:59');
  let showCustomPopover = $state(false);

  let customRangeLabel = $derived(
    customStartDate
      ? `${formatDateLabel(customStartDate)} - ${formatDateLabel(customEndDate)}`
      : 'Custom Range...'
  );

  let customRangeValid = $derived.by(() => {
    const start = getCustomStart();
    const end = getCustomEnd();
    return Boolean(start && end && start < end);
  });

  $effect(() => {
    if (timeRange !== 'custom') lastNonCustomRange = timeRange;
  });

  // Sorting state
  let authSortKey = $state('timestamp');
  let authSortAsc = $state(false);

  let auditSortKey = $state('timestamp');
  let auditSortAsc = $state(false);

  // Live Streaming state
  let isLiveFollowing = $state(false);
  let unlistenLive: (() => void) | null = null;
  /** Newest log entries kept in the live view. */
  const LIVE_LOG_LIMIT = 2500;
  /** Entries that arrived while the window was hidden, newest first. */
  let liveBuffer: any[] = [];

  // Client-side live search (instant, no fetch)
  let searchQuery = $state('');

  let logContainer: HTMLElement;

  // New Tab state
  let activeTab = $state<JournalTab>(
    uiStore.targetSubTab && ['journal', 'auth', 'audit', 'threats'].includes(uiStore.targetSubTab)
      ? (uiStore.targetSubTab as any)
      : 'journal'
  );
  if (uiStore.targetSubTab && ['journal', 'auth', 'audit', 'threats'].includes(uiStore.targetSubTab)) {
    uiStore.targetSubTab = null;
  }

  // Auth Events state
  let authEvents = $state<any[]>([]);
  let loadingAuth = $state(false);
  let authError = $state('');
  let authTotal = $state(0);
  let authTruncated = $state(false);

  // Command Audit state
  let auditLogs = $state<any[]>([]);
  let loadingAudit = $state(false);
  let auditError = $state('');
  let auditTotal = $state(0);
  let auditTruncated = $state(false);
  let auditdStatus = $state<{ installed: boolean; running: boolean; rules_configured: boolean } | null>(null);
  let installingAuditd = $state(false);
  let setupError = $state('');

  // Threats state
  let runtimeThreats = $state<any[]>([]);
  let threatRules = $state<any[]>([]);
  let loadingThreats = $state(false);
  let threatsError = $state('');

  const LOG_TABS = $derived([
    { id: 'journal', label: 'Journal' },
    { id: 'auth', label: 'Auth' },
    { id: 'audit', label: 'Audit' },
    { id: 'threats', label: 'Threats', count: runtimeThreats.length > 0 ? runtimeThreats.length : undefined },
  ]);

  function getCustomStart() {
    if (timeRange !== 'custom' || !customStartDate) return null;
    return `${customStartDate} ${customStartTime || '00:00'}:00`;
  }

  function getCustomEnd() {
    if (timeRange !== 'custom' || !customEndDate) return null;
    return `${customEndDate} ${customEndTime || '23:59'}:59`;
  }

  async function fetchLogs(opts: { appendOlder?: boolean } = {}) {
    const appendOlder = opts.appendOlder === true;
    const generation = ++fetchGeneration;
    const previousOldest = journalOldestTs;
    const previousCursor = journalOldestCursor;

    if (appendOlder) {
      isLoadingOlder = true;
    } else {
      isLoading = true;
      isLoadingOlder = false;
      journalError = '';
      journalTruncated = false;
      journalOldestTs = null;
      journalOldestCursor = null;
      journalTotalInRange = 0;
    }
    statusStore.setBusy('Fetching journal logs...');

    try {
      const prioF = filterPriority !== 'all' ? parseInt(filterPriority) : null;
      let sinceF = null;
      let untilF = null;
      if (timeRange === 'custom') {
        sinceF = getCustomStart();
        untilF = getCustomEnd();
      } else {
        sinceF = `${timeRange} days ago`;
      }

      // Paging further back: prefer the opaque journal cursor; fall back to
      // the oldest timestamp for older backends.
      const usingCursor = appendOlder && !!previousCursor;
      if (appendOlder && previousOldest && !usingCursor) {
        untilF = new Date(Number(previousOldest) / 1000).toISOString();
      }

      const unitF = currentUnitFilter.trim() || null;
      const page = await invoke<any>('get_journal_logs', {
        unitFilter: unitF,
        priority: prioF,
        sinceFilter: sinceF,
        untilFilter: untilF,
        maxEntries: maxEntries,
        userMode: journalUserScope,
        boot: journalCurrentBoot,
        cursor: usingCursor ? previousCursor : null
      });

      if (generation !== fetchGeneration) return;

      // The backend returns newest-first. `--until` is inclusive, so the
      // boundary entry is repeated on every page; drop it and anything newer.
      const incoming = page.entries || [];
      const entries = appendOlder && previousOldest && !usingCursor
        ? incoming.filter((entry: any) => Number(entry.__REALTIME_TIMESTAMP) < Number(previousOldest))
        : incoming;

      logs = appendOlder ? [...logs, ...entries] : entries;
      journalTruncated = !!page.truncated;
      if (page.oldest_ts) journalOldestTs = page.oldest_ts;
      if (page.oldest_cursor) journalOldestCursor = page.oldest_cursor;
      journalFetchMs = page.elapsed_ms || 0;
      journalLoaded = true;

      if (!appendOlder) {
        setTimeout(() => {
          const tableWrap = logContainer?.querySelector('.table-wrap') as HTMLElement | null;
          if (tableWrap) {
            tableWrap.scrollTop = 0;
            logScrollTop = 0;
            logContainerHeight = tableWrap.clientHeight || 700;
          }
        }, 50);

        // Count the whole range in the background — the table is already
        // usable, the exact total fills in when it arrives.
        countRange(unitF, prioF, sinceF, untilF, generation);

        if (page.truncated) {
          uiStore.addToast(
            `This range holds more entries — showing the most recent ${(page.entries || []).length.toLocaleString()}.`,
            'warning',
            5000,
            'Load older',
            () => loadOlderLogs()
          );
        }
      }

      statusStore.setLastCommand(
        `journalctl -n ${maxEntries} -o json ${prioF ? '-p ' + prioF : ''} ${sinceF ? '--since="' + sinceF + '"' : ''} ${untilF ? '--until="' + untilF + '"' : ''}`,
        0,
        true
      );
    } catch (e) {
      if (generation !== fetchGeneration) return;
      journalError = String(e);
      journalTruncated = false;
      journalTotalInRange = 0;
      statusStore.setLastCommand('journalctl', 1, false);
    } finally {
      if (generation === fetchGeneration) {
        isLoading = false;
        isLoadingOlder = false;
        statusStore.clearBusy();
      }
    }
  }

  /** Fetch the next page of older entries and append them. */
  async function loadOlderLogs() {
    if (isLoadingOlder) return;
    await fetchLogs({ appendOlder: true });
  }

  /**
   * Ask the backend how many entries the whole range holds. Runs in the
   * background so the table is usable immediately; the total simply fills in
   * when it arrives.
   */
  async function countRange(
    unitFilter: string | null,
    priority: number | null,
    sinceFilter: string | null,
    untilFilter: string | null,
    generation: number
  ) {
    try {
      const total = await invoke<number>('count_journal_entries', {
        unitFilter,
        priority,
        sinceFilter,
        untilFilter,
        userMode: journalUserScope,
        boot: journalCurrentBoot
      });
      if (generation !== fetchGeneration) return;
      journalTotalInRange = total || 0;
    } catch {
      if (generation === fetchGeneration) journalTotalInRange = 0;
    }
  }

  async function fetchAuthEvents() {
    const generation = ++authGeneration;
    loadingAuth = true;
    authError = '';
    try {
      const isCustom = timeRange === 'custom';
      const days = isCustom ? null : parseInt(timeRange);
      const page = await invoke<{ events: any[]; total: number; truncated: boolean }>('get_auth_events', {
        sinceDays: days,
        customStart: getCustomStart(),
        customEnd: getCustomEnd()
      });
      if (generation !== authGeneration) return;
      authEvents = page.events;
      authTotal = page.total;
      authTruncated = page.truncated;
      authLoaded = true;
    } catch (e: any) {
      if (generation !== authGeneration) return;
      authError = String(e);
    } finally {
      if (generation === authGeneration) loadingAuth = false;
    }
  }

  async function fetchAuditLogs() {
    const generation = ++auditGeneration;
    loadingAudit = true;
    auditError = '';
    try {
      const isCustom = timeRange === 'custom';
      const days = isCustom ? null : parseInt(timeRange);
      const [status, logs] = await Promise.all([
        invoke<any>('check_auditd_status').catch(() => null),
        invoke<{ events: any[]; total: number; truncated: boolean }>('get_command_audit_logs', {
          sinceDays: days,
          customStart: getCustomStart(),
          customEnd: getCustomEnd()
        })
      ]);
      if (generation !== auditGeneration) return;
      auditdStatus = status;
      auditLogs = logs.events;
      auditTotal = logs.total;
      auditTruncated = logs.truncated;
      auditLoaded = true;
    } catch (e: any) {
      if (generation !== auditGeneration) return;
      auditError = String(e);
    } finally {
      if (generation === auditGeneration) loadingAudit = false;
    }
  }

  async function handleSetupAuditd() {
    installingAuditd = true;
    setupError = '';
    try {
      await invoke('setup_auditd_rules');
      statusStore.setLastCommand("setup_auditd_rules", 0, true);
      await fetchAuditLogs();
    } catch (e: any) {
      console.error("Error setting up auditd:", e);
      setupError = String(e);
      statusStore.setLastCommand("setup_auditd_rules", 1, false);
    } finally {
      installingAuditd = false;
    }
  }

  async function fetchThreats() {
    const generation = ++threatGeneration;
    loadingThreats = true;
    threatsError = '';
    try {
      const isCustom = timeRange === 'custom';
      const days = isCustom ? null : parseInt(timeRange);
      const [threats, rules] = await Promise.all([
        invoke<any[]>('get_runtime_threats', {
          sinceDays: days,
          customStart: getCustomStart(),
          customEnd: getCustomEnd()
        }),
        invoke<any[]>('get_threat_rules').catch(() => [])
      ]);
      if (generation !== threatGeneration) return;
      runtimeThreats = threats;
      threatRules = rules;
      threatsLoaded = true;
    } catch (e: any) {
      if (generation !== threatGeneration) return;
      threatsError = String(e);
    } finally {
      if (generation === threatGeneration) loadingThreats = false;
    }
  }

  let popoverContainer = $state<HTMLDivElement | null>(null);

  function handleTabChange(tabId: string) {
    if (tabId !== 'journal' && tabId !== 'auth' && tabId !== 'audit' && tabId !== 'threats') return;
    activeTab = tabId;
    // Load a tab the first time it is opened — switching back is instant.
    // A range/level change calls refreshActiveTab() explicitly.
    if (tabId === 'journal' && !journalLoaded) fetchLogs();
    else if (tabId === 'auth' && !authLoaded) fetchAuthEvents();
    else if (tabId === 'audit' && !auditLoaded) fetchAuditLogs();
    else if (tabId === 'threats' && !threatsLoaded) fetchThreats();
  }

  function handleRangeChange() {
    if (timeRange === 'custom') {
      rangeBeforeCustom = lastNonCustomRange;
      // Delay by one tick so the triggering click doesn't bubble
      // to the document handler and immediately close the popover
      setTimeout(() => { showCustomPopover = true; }, 0);
    } else {
      showCustomPopover = false;
      refreshActiveTab();
    }
  }

  function applyCustomRange() {
    if (!customRangeValid) {
      uiStore.addToast('Choose a start and end date with start before end', 'warning');
      return;
    }
    showCustomPopover = false;
    refreshActiveTab();
  }

  function cancelCustomRange() {
    showCustomPopover = false;
    timeRange = rangeBeforeCustom;
  }

  function formatDateLabel(dateStr: string) {
    if (!dateStr) return '';
    const parts = dateStr.split('-');
    if (parts.length === 3) {
      return `${parts[1]}/${parts[2]}/${parts[0]}`; // MM/DD/YYYY
    }
    return dateStr;
  }

  // Stable click-outside and Escape handlers — registered once in onMount
  // We read showCustomPopover directly (Svelte $state is a live signal).

  function timestampValue(ts: string): number {
    if (!ts) return 0;
    const text = ts.includes('-') ? ts : `${new Date().getFullYear()} ${ts}`;
    const parsed = Date.parse(text);
    return Number.isNaN(parsed) ? 0 : parsed;
  }

  function toggleAuthSort(key: string) {
    if (authSortKey === key) {
      authSortAsc = !authSortAsc;
    } else {
      authSortKey = key;
      authSortAsc = false;
    }
  }

  function toggleAuditSort(key: string) {
    if (auditSortKey === key) {
      auditSortAsc = !auditSortAsc;
    } else {
      auditSortKey = key;
      auditSortAsc = false;
    }
  }

  function clearAll() {
    if (activeTab === 'journal') logs = [];
    else if (activeTab === 'auth') authEvents = [];
    else if (activeTab === 'audit') auditLogs = [];
    else if (activeTab === 'threats') runtimeThreats = [];
    searchQuery = '';
  }

  function clearSearch() {
    searchQuery = '';
  }

  /**
   * Apply deep-link filters coming from another module (Dashboard, Service
   * Manager …) exactly once — they are consumed here so that later state
   * changes never overwrite what the user typed.
   *
   * Only the four deep-link fields are tracked. Applying them (and the
   * fetch that follows) is untracked on purpose: an effect that reads and
   * writes the same state re-triggers itself and Svelte aborts the update
   * with "Maximum update depth exceeded".
   */
  let hasLoadedOnce = false;
  $effect(() => {
    const prio = uiStore.preAppliedJournalPriority;
    const search = uiStore.preAppliedJournalSearch;
    const unit = uiStore.preAppliedJournalUnit;
    const boot = uiStore.preAppliedJournalBoot;

    untrack(() => {
      let applied = false;

      if (prio && prio !== 'all') {
        filterPriority = prio;
        applied = true;
      }
      if (search) {
        searchQuery = search;
        applied = true;
      }
      if (unit) {
        currentUnitFilter = unit;
        applied = true;
      }
      if (boot) {
        journalCurrentBoot = true;
        applied = true;
      }

      // consume the deep link so it is not applied again on the next visit
      uiStore.preAppliedJournalPriority = 'all';
      uiStore.preAppliedJournalSearch = '';
      uiStore.preAppliedJournalUnit = '';
      uiStore.preAppliedJournalBoot = false;

      // remember the applied context — the page header shows it as a
      // breadcrumb, but the pre-applied fields are already cleared here
      if (applied) {
        uiStore.journalDeepLinkContext = { unit: unit ?? '', search: search ?? '' };
      }

      // The first run loads the page: either with the deep-linked filters or
      // the default tab. Later runs only refetch when a filter was applied.
      if (applied) {
        fetchLogs();
        hasLoadedOnce = true;
      } else if (!hasLoadedOnce) {
        refreshActiveTab();
        hasLoadedOnce = true;
      }
    });
  });

  // the deep-link context only belongs to this view
  onDestroy(() => {
    uiStore.journalDeepLinkContext = null;
  });

  onMount(() => {
    // Stable document listeners for popover close-on-outside-click and Escape
    function handleOutsideClick(e: MouseEvent) {
      if (!showCustomPopover) return;
      // If target was unmounted/detached during click handling (e.g. DatePicker calendar cell unmounted on select), ignore
      if (e.target && !document.body.contains(e.target as Node)) return;
      if (popoverContainer && popoverContainer.contains(e.target as Node)) return;
      // Also ignore clicks within the custom-range-container (the Select trigger area)
      const rangeContainer = document.querySelector('.custom-range-container');
      if (rangeContainer && rangeContainer.contains(e.target as Node)) return;
      showCustomPopover = false;
    }
    function handleGlobalKeyDown(e: KeyboardEvent) {
      if (e.key === 'Escape') {
        showCustomPopover = false;
      }
    }

    document.addEventListener('click', handleOutsideClick);
    document.addEventListener('keydown', handleGlobalKeyDown);

    return () => {
      document.removeEventListener('click', handleOutsideClick);
      document.removeEventListener('keydown', handleGlobalKeyDown);
      if (unlistenLive) {
        unlistenLive();
        unlistenLive = null;
      }
      invoke('stop_journal_live_stream').catch(() => {});
    };
  });

  let liveStreamKey = '';
  let liveRestartBusy = false;

  function currentLiveKey() {
    return `${filterPriority}|${currentUnitFilter}|${journalUserScope}|${journalCurrentBoot}`;
  }

  async function stopLiveStream() {
    if (unlistenLive) {
      unlistenLive();
      unlistenLive = null;
    }
    await invoke('stop_journal_live_stream').catch(() => {});
    liveStreamKey = '';
    liveBuffer = [];
  }

  /** Merge the entries that arrived while the window was hidden. */
  function flushLiveBuffer() {
    if (liveBuffer.length === 0) return;
    logs = [...liveBuffer, ...logs].slice(0, LIVE_LOG_LIMIT);
    liveBuffer = [];
  }

  async function startLiveStream() {
    const prioF = filterPriority !== 'all' ? parseInt(filterPriority) : null;
    const unitF = currentUnitFilter.trim() || null;
    await invoke('start_journal_live_stream', {
      unitFilter: unitF,
      priority: prioF,
      userMode: journalUserScope,
      boot: journalCurrentBoot,
    });
    try {
      unlistenLive = await listen<any>('journal-live-log', (event) => {
        const parsed = event.payload;
        if (!parsed) return;
        // While the window is hidden, buffer instead of rebuilding the table.
        if (uiStore.isThrottled) {
          liveBuffer.unshift(parsed);
          if (liveBuffer.length > LIVE_LOG_LIMIT) liveBuffer.length = LIVE_LOG_LIMIT;
          return;
        }
        logs = [parsed, ...logs.slice(0, LIVE_LOG_LIMIT)];
      });
    } catch (e) {
      await invoke('stop_journal_live_stream').catch(() => {});
      throw e;
    }
    liveStreamKey = currentLiveKey();
  }

  async function toggleLiveFollow() {
    if (isLiveFollowing) {
      isLiveFollowing = false;
      await stopLiveStream();
      uiStore.addToast('Live follow paused', 'info');
      return;
    }

    try {
      await startLiveStream();
      isLiveFollowing = true;
      uiStore.addToast('Live Journal streaming active', 'success');
    } catch (e) {
      await stopLiveStream();
      isLiveFollowing = false;
      uiStore.addToast(`Failed to start live stream: ${e}`, 'error');
    }
  }

  async function restartLiveStream() {
    if (!isLiveFollowing || liveRestartBusy) return;
    liveRestartBusy = true;
    try {
      await stopLiveStream();
      await startLiveStream();
    } catch (e) {
      await stopLiveStream();
      isLiveFollowing = false;
      uiStore.addToast(`Failed to restart live stream: ${e}`, 'error');
    } finally {
      liveRestartBusy = false;
    }
  }

  // Changing the level or unit filter must restart the stream with the new
  // arguments; the backend supersedes the old generation.
  $effect(() => {
    const key = `${filterPriority}|${currentUnitFilter}|${journalUserScope}|${journalCurrentBoot}`;
    if (!isLiveFollowing || liveRestartBusy || liveStreamKey === key) return;
    void restartLiveStream();
  });

  async function copyLog(log: LogItem) {
    const ts = formatTimestamp(log.__REALTIME_TIMESTAMP);
    const unit = log._SYSTEMD_UNIT || log.SYSLOG_IDENTIFIER || 'kernel';
    const text = `[${ts}] [${unit}] [Priority: ${log.PRIORITY}] ${log.MESSAGE}`;
    try {
      await navigator.clipboard.writeText(text);
      uiStore.addToast('Log entry copied to clipboard', 'success');
    } catch (e) {
      uiStore.addToast(`Could not copy log entry: ${e}`, 'error');
    }
  }

  const exportMenuItems: ContextMenuItem[] = [
    { label: 'Export as Text (.txt)', icon: FileText, action: () => safeExport(() => handleExportLogs('txt', false)) },
    { label: 'Export as JSON (.json)', icon: Code, action: () => safeExport(() => handleExportLogs('json', false)) },
    { label: 'Export as CSV (.csv, loaded rows)', icon: FileText, action: () => safeExport(() => handleExportLogs('csv', false)) },
    { label: 'Export full range (CSV)', icon: FolderOpen, action: () => safeExport(handleExportAll) },
    { label: '', divider: true },
    { label: 'Export Text & Open Folder', icon: FolderOpen, action: () => safeExport(() => handleExportLogs('txt', true)) },
  ];

  function csvRowsForTab(tab: string, items: any[]): unknown[][] {
    if (tab === 'journal') {
      return [
        ['Time', 'Unit', 'Priority', 'Message'],
        ...items.map(l => [
          formatTimestamp(l.__REALTIME_TIMESTAMP),
          l._SYSTEMD_UNIT || l.SYSLOG_IDENTIFIER || 'kernel',
          l.PRIORITY,
          l.MESSAGE,
        ]),
      ];
    }
    if (tab === 'auth') {
      return [
        ['Time', 'User', 'Event Type', 'Source IP', 'Result', 'Details'],
        ...items.map(e => [e.timestamp, e.user, e.event_type, e.source_ip, e.result, e.details]),
      ];
    }
    if (tab === 'audit') {
      return [
        ['Time', 'User', 'Command', 'CWD', 'Result'],
        ...items.map(a => [a.timestamp, a.user, a.command, a.cwd, a.result]),
      ];
    }
    return [
      ['Time', 'Severity', 'Category', 'Title', 'Description'],
      ...items.map(t => [t.timestamp, t.severity, t.category, t.title, t.description]),
    ];
  }

  async function handleExportAll() {
    if (timeRange === 'custom' && !customRangeValid) {
      uiStore.addToast('Choose a valid custom date range first', 'warning');
      return;
    }

    let items: any[] = [];
    let truncated = false;
    try {
      if (activeTab === 'journal') {
        const prioF = filterPriority !== 'all' ? parseInt(filterPriority) : null;
        const sinceF = timeRange === 'custom' ? getCustomStart() : `${timeRange} days ago`;
        const untilF = timeRange === 'custom' ? getCustomEnd() : null;
        const page = await invoke<any>('get_journal_logs', {
          unitFilter: currentUnitFilter.trim() || null,
          priority: prioF,
          sinceFilter: sinceF,
          untilFilter: untilF,
          maxEntries: 200000,
          userMode: journalUserScope,
          boot: journalCurrentBoot,
          cursor: null,
        });
        items = page.entries || [];
        truncated = !!page.truncated;
      } else if (activeTab === 'auth') {
        const isCustom = timeRange === 'custom';
        const page = await invoke<{ events: any[]; truncated: boolean }>('get_auth_events', {
          sinceDays: isCustom ? null : parseInt(timeRange),
          customStart: getCustomStart(),
          customEnd: getCustomEnd(),
          all: true,
        });
        items = page.events;
        truncated = page.truncated;
      } else if (activeTab === 'audit') {
        const isCustom = timeRange === 'custom';
        const page = await invoke<{ events: any[]; truncated: boolean }>('get_command_audit_logs', {
          sinceDays: isCustom ? null : parseInt(timeRange),
          customStart: getCustomStart(),
          customEnd: getCustomEnd(),
          all: true,
        });
        items = page.events;
        truncated = page.truncated;
      } else {
        items = runtimeThreats;
      }

      if (items.length === 0) {
        uiStore.addToast('No entries in the selected range', 'warning');
        return;
      }

      const content = csvRowsForTab(activeTab, items)
        .map(row => row.map(csvCell).join(','))
        .join('\n');
      const dateStr = new Date().toISOString().replace(/[:.]/g, '-');
      const filename = `${activeTab}-full-${dateStr}.csv`;
      const savedPath = await invoke<string>('export_journal_logs_to_file', { filename, content });
      uiStore.addToast(
        `Exported ${items.length.toLocaleString()} entries to ${filename}${truncated ? ' (range still exceeds the 200k cap)' : ''}`,
        truncated ? 'warning' : 'success',
      );
    } catch (e) {
      console.error('Export failed:', e);
      uiStore.addToast(`Export failed: ${e}`, 'error');
    }
  }

  async function handleExportLogs(format: 'txt' | 'json' | 'csv', openFolder: boolean = false) {
    let exportCount = 0;
    let content = '';
    const dateStr = new Date().toISOString().replace(/[:.]/g, '-');
    let filename = `journal-logs-${dateStr}.${format}`;

    if (activeTab === 'journal') {
      if (filteredLogs.length === 0) {
        uiStore.addToast('No journal logs to export', 'warning');
        return;
      }
      exportCount = filteredLogs.length;
      filename = `system-journal-${dateStr}.${format}`;
      if (format === 'json') {
        content = JSON.stringify(filteredLogs, null, 2);
      } else if (format === 'csv') {
        const rows = [
          ['Time', 'Unit', 'Priority', 'Message'],
          ...filteredLogs.map(l => [
            formatTimestamp(l.__REALTIME_TIMESTAMP),
            l._SYSTEMD_UNIT || l.SYSLOG_IDENTIFIER || 'kernel',
            l.PRIORITY,
            l.MESSAGE,
          ]),
        ];
        content = rows.map(row => row.map(csvCell).join(',')).join('\n');
      } else {
        content = filteredLogs.map(l => {
          const ts = formatTimestamp(l.__REALTIME_TIMESTAMP);
          const unit = l._SYSTEMD_UNIT || l.SYSLOG_IDENTIFIER || 'kernel';
          return `[${ts}] [${unit}] [Prio:${l.PRIORITY}] ${l.MESSAGE}`;
        }).join('\n');
      }
    } else if (activeTab === 'auth') {
      const items = filteredAuthEvents;
      if (items.length === 0) {
        uiStore.addToast('No auth events to export', 'warning');
        return;
      }
      exportCount = items.length;
      filename = `auth-events-${dateStr}.${format}`;
      if (format === 'json') {
        content = JSON.stringify(items, null, 2);
      } else if (format === 'csv') {
        const rows = [
          ['Time', 'User', 'Event Type', 'Source IP', 'Result', 'Details'],
          ...items.map(e => [e.timestamp, e.user, e.event_type, e.source_ip, e.result, e.details]),
        ];
        content = rows.map(row => row.map(csvCell).join(',')).join('\n');
      } else {
        content = items.map(e => `[${e.timestamp}] [${e.event_type}] [${e.user || 'unknown'}] [${e.result}] ${e.details || ''}`).join('\n');
      }
    } else if (activeTab === 'audit') {
      const items = filteredAuditLogs;
      if (items.length === 0) {
        uiStore.addToast('No audit logs to export', 'warning');
        return;
      }
      exportCount = items.length;
      filename = `audit-logs-${dateStr}.${format}`;
      if (format === 'json') {
        content = JSON.stringify(items, null, 2);
      } else if (format === 'csv') {
        const rows = [
          ['Time', 'User', 'Command', 'CWD', 'Result'],
          ...items.map(a => [a.timestamp, a.user, a.command, a.cwd, a.result]),
        ];
        content = rows.map(row => row.map(csvCell).join(',')).join('\n');
      } else {
        content = items.map(a => `[${a.timestamp}] [${a.user || 'unknown'}] [${a.result}] ${a.command || ''} (cwd: ${a.cwd || '—'})`).join('\n');
      }
    } else if (activeTab === 'threats') {
      const items = filteredThreats;
      if (items.length === 0) {
        uiStore.addToast('No threat entries to export', 'warning');
        return;
      }
      exportCount = items.length;
      filename = `threat-events-${dateStr}.${format}`;
      if (format === 'json') {
        content = JSON.stringify(items, null, 2);
      } else if (format === 'csv') {
        const rows = [
          ['Time', 'Severity', 'Category', 'Title', 'Description'],
          ...items.map(t => [t.timestamp, t.severity, t.category, t.title, t.description]),
        ];
        content = rows.map(row => row.map(csvCell).join(',')).join('\n');
      } else {
        content = items.map(t => `[${t.timestamp}] [${t.severity}] [${t.category}] ${t.title} — ${t.description}`).join('\n');
      }
    }

    try {
      // The backend writes the file straight into ~/Downloads — a browser
      // download on top of that would leave the user with two copies.
      const savedPath = await invoke<string>('export_journal_logs_to_file', { filename, content });

      if (openFolder) {
        await invoke('reveal_in_file_manager', { path: savedPath });
        uiStore.addToast(`Exported ${exportCount} logs & opened Downloads folder`, 'success');
      } else {
        uiStore.addToast(`Exported ${exportCount} logs to ${filename}`, 'success');
      }
    } catch (e: any) {
      console.error('Export failed:', e);
      uiStore.addToast(`Export failed: ${e}`, 'error');
    }
  }

  /** Lower-cased haystack for one entry — built once, not on every keystroke. */
  function buildHaystack(log: any): string {
    const unit = log._SYSTEMD_UNIT || log.SYSLOG_IDENTIFIER || log._COMM || 'kernel';
    const msg = typeof log.MESSAGE === 'string' ? log.MESSAGE : JSON.stringify(log.MESSAGE || '');
    return `${msg} ${unit} ${log.SYSLOG_IDENTIFIER || ''} ${log._COMM || ''} ${log._PID || ''} ${log._EXE || ''}`.toLowerCase();
  }

  // Collapse consecutive duplicates
  let collapsedLogs = $derived.by(() => {
    const list: LogItem[] = [];
    let idx = 0;
    for (const log of logs) {
      if (!log) continue;
      const last = list[list.length - 1];
      const unit = log._SYSTEMD_UNIT || log.SYSLOG_IDENTIFIER || 'kernel';
      const lastUnit = last ? (last._SYSTEMD_UNIT || last.SYSLOG_IDENTIFIER || 'kernel') : null;
      if (last && unit === lastUnit && log.MESSAGE === last.MESSAGE) {
        last.count = (last.count || 1) + 1;
        last.__REALTIME_TIMESTAMP = log.__REALTIME_TIMESTAMP;
      } else {
        idx++;
        const uniqueId = `${log.__REALTIME_TIMESTAMP || ''}_${unit}_${idx}`;
        list.push({ ...log, _unique_id: uniqueId, count: 1, _hay: buildHaystack(log) });
      }
    }
    return list;
  });

  // Instant client-side filters
  let filteredLogs = $derived.by(() => {
    const q = searchQuery.trim().toLowerCase();
    if (!q) return collapsedLogs;
    return collapsedLogs.filter(log => {
      if (!log) return false;
      // prebuilt haystack — no JSON.stringify on every keystroke
      return (log._hay ?? buildHaystack(log)).includes(q);
    });
  });

  // Virtual Scrolling State for Journal Logs Table
  let logScrollTop = $state(0);
  let logContainerHeight = $state(700);
  const LOG_OVERSCAN = 35;

  let logRowHeight = $state(28);
  let journalFilteredCount = $derived(filteredLogs.length);

  // The density rules in app.css decide the real row height (padding, font,
  // line-height and the 1px row border), so measure one instead of repeating
  // the arithmetic here — a density change can no longer desync the padding.
  $effect(() => {
    uiStore.tableDensity; // re-measure when the density changes
    journalFilteredCount; // …and once the table has rows to measure
    const row = logContainer?.querySelector<HTMLElement>('.log-table tbody tr');
    const height = row?.getBoundingClientRect().height ?? 0;
    logRowHeight = height > 0 ? Math.round(height) : 28;
  });

  let logStartIndex = $derived.by(() => {
    if (journalFilteredCount <= 60) return 0;
    const raw = Math.floor(logScrollTop / logRowHeight) - LOG_OVERSCAN;
    return Math.max(0, Math.min(raw, Math.max(0, journalFilteredCount - 1)));
  });

  let logVisibleCount = $derived.by(() => {
    if (journalFilteredCount <= 60) return journalFilteredCount;
    return Math.ceil(logContainerHeight / logRowHeight) + 2 * LOG_OVERSCAN;
  });

  let logEndIndex = $derived(
    journalFilteredCount <= 60
      ? journalFilteredCount
      : Math.min(journalFilteredCount, logStartIndex + logVisibleCount)
  );

  let visibleLogs = $derived(
    journalFilteredCount <= 60
      ? filteredLogs
      : filteredLogs.slice(logStartIndex, logEndIndex)
  );

  let logTopPadding = $derived(journalFilteredCount <= 60 ? 0 : logStartIndex * logRowHeight);
  let logBottomPadding = $derived(journalFilteredCount <= 60 ? 0 : Math.max(0, (journalFilteredCount - logEndIndex) * logRowHeight));

  function handleLogScroll(e: Event) {
    const target = e.currentTarget as HTMLElement;
    if (target) {
      logScrollTop = target.scrollTop;
      logContainerHeight = target.clientHeight || 700;
    }
  }

  // Structured Log Detail Drawer State
  let selectedLog = $state<any | null>(null);
  let isLogDrawerOpen = $state(false);
  let activeDrawerTab = $state<'fields' | 'json'>('fields');
  let copiedField = $state<string | null>(null);

  function openLogDrawer(log: any) {
    selectedLog = log;
    isLogDrawerOpen = true;
    activeDrawerTab = 'fields';
  }

  async function copyField(name: string, value: string) {
    try {
      await navigator.clipboard.writeText(value);
      copiedField = name;
      uiStore.addToast(`Copied ${name} to clipboard`, 'success', 2000);
      setTimeout(() => {
        if (copiedField === name) copiedField = null;
      }, 2000);
    } catch (e) {
      uiStore.addToast(`Could not copy ${name}: ${e}`, 'error');
    }
  }

  function filterByDrawerUnit(unitName: string) {
    currentUnitFilter = unitName;
    searchQuery = '';
    isLogDrawerOpen = false;
    activeTab = 'journal';
    fetchLogs();
    uiStore.addToast(`Filtering journal by unit: ${unitName}`, 'info');
  }

  function filterByDrawerPid(pid: string) {
    searchQuery = pid;
    isLogDrawerOpen = false;
    uiStore.addToast(`Filtering logs by PID: ${pid}`, 'info');
  }

  let filteredAuthEvents = $derived.by(() => {
    const q = searchQuery.trim().toLowerCase();
    let items = q ? authEvents.filter(ev =>
      (ev.user || '').toLowerCase().includes(q) ||
      (ev.event_type || '').toLowerCase().includes(q) ||
      (ev.source_ip || '').toLowerCase().includes(q) ||
      (ev.details || '').toLowerCase().includes(q)
    ) : [...authEvents];

    items.sort((a, b) => {
      if (authSortKey === 'timestamp') {
        const diff = timestampValue(a.timestamp) - timestampValue(b.timestamp);
        return authSortAsc ? diff : -diff;
      }
      const valA = String(a[authSortKey] ?? '');
      const valB = String(b[authSortKey] ?? '');
      return authSortAsc ? valA.localeCompare(valB) : valB.localeCompare(valA);
    });
    return items;
  });

  let filteredAuditLogs = $derived.by(() => {
    const q = searchQuery.trim().toLowerCase();
    let items = q ? auditLogs.filter(ev =>
      (ev.user || '').toLowerCase().includes(q) ||
      (ev.command || '').toLowerCase().includes(q) ||
      (ev.cwd || '').toLowerCase().includes(q)
    ) : [...auditLogs];

    items.sort((a, b) => {
      if (auditSortKey === 'timestamp') {
        const diff = timestampValue(a.timestamp) - timestampValue(b.timestamp);
        return auditSortAsc ? diff : -diff;
      }
      const valA = String(a[auditSortKey] ?? '');
      const valB = String(b[auditSortKey] ?? '');
      return auditSortAsc ? valA.localeCompare(valB) : valB.localeCompare(valA);
    });
    return items;
  });

  let filteredThreats = $derived.by(() => {
    const q = searchQuery.trim().toLowerCase();
    if (!q) return runtimeThreats;
    return runtimeThreats.filter(t =>
      (t.title || '').toLowerCase().includes(q) ||
      (t.description || '').toLowerCase().includes(q) ||
      (t.severity || '').toLowerCase().includes(q)
    );
  });

  let hasActiveSearch = $derived(searchQuery.trim().length > 0);
  let activeLogsCount = $derived.by(() => {
    if (activeTab === 'journal') return filteredLogs.length;
    if (activeTab === 'auth') return filteredAuthEvents.length;
    if (activeTab === 'audit') return filteredAuditLogs.length;
    return filteredThreats.length;
  });
  let totalLogsCount = $derived.by(() => {
    if (activeTab === 'journal') return collapsedLogs.length;
    if (activeTab === 'auth') return authEvents.length;
    if (activeTab === 'audit') return auditLogs.length;
    return runtimeThreats.length;
  });
  let activeTabLoading = $derived.by(() => {
    if (activeTab === 'journal') return isLoading;
    if (activeTab === 'auth') return loadingAuth;
    if (activeTab === 'audit') return loadingAudit;
    return loadingThreats;
  });
  function refreshActiveTab() {
    if (timeRange === 'custom' && !customRangeValid) {
      uiStore.addToast('Choose a valid custom date range first', 'warning');
      showCustomPopover = true;
      return;
    }
    if (activeTab === 'journal') fetchLogs();
    else if (activeTab === 'auth') fetchAuthEvents();
    else if (activeTab === 'audit') fetchAuditLogs();
    else if (activeTab === 'threats') fetchThreats();
  }
</script>
<svelte:window onfocus={flushLiveBuffer} />

<div class="module-page">
  <JournalHeader
    bind:activeTab
    tabs={LOG_TABS}
    loading={activeTabLoading}
    onTabChange={handleTabChange}
    onRefresh={refreshActiveTab}
    onClear={clearAll}
    {exportMenuItems}
  />

  <div class="log-viewer">
    <JournalControls
      {activeTab}
      bind:searchQuery
      {hasActiveSearch}
      activeLogsCount={activeLogsCount}
      totalLogsCount={totalLogsCount}
      bind:currentUnitFilter
      bind:timeRange
      {customRangeLabel}
      {customRangeValid}
      bind:customStartDate
      bind:customStartTime
      bind:customEndDate
      bind:customEndTime
      bind:showCustomPopover
      bind:popoverContainer
      bind:filterPriority
      bind:journalUserScope
      bind:journalCurrentBoot
      {isLiveFollowing}
      onRangeChange={handleRangeChange}
      onApplyCustomRange={applyCustomRange}
      onCancelCustomRange={cancelCustomRange}
      onClearUnit={() => { currentUnitFilter = ''; fetchLogs(); }}
      onFetchLogs={() => fetchLogs()}
      onToggleLive={toggleLiveFollow}
    />

    <JournalAlerts
      {activeTab}
      {journalError}
      {authError}
      {auditError}
      {setupError}
      {threatsError}
      {auditdStatus}
      {installingAuditd}
      onRetryJournal={() => fetchLogs()}
      onRetryAuth={fetchAuthEvents}
      onRetryAudit={fetchAuditLogs}
      onSetupAuditd={handleSetupAuditd}
      onRetryThreats={fetchThreats}
    />

    <div class="log-container" bind:this={logContainer}>
      <!-- Tab 1: Journalctl logs -->
      {#if activeTab === 'journal'}
        <JournalLogsTab
          {searchQuery}
          {filteredLogs}
          {collapsedLogs}
          {visibleLogs}
          loadedCount={logs.length}
          {isLoading}
          {hasActiveSearch}
          {currentUnitFilter}
          {logTopPadding}
          {logBottomPadding}
          {journalTruncated}
          {isLoadingOlder}
          {journalFetchMs}
          {journalTotalInRange}
          onLogScroll={handleLogScroll}
          onOpenLog={openLogDrawer}
          onCopyLog={copyLog}
          onLoadOlder={loadOlderLogs}
          onClearSearch={clearSearch}
          onRefresh={() => fetchLogs()}
        />

      <!-- Tab 2: Auth Events -->
      {:else if activeTab === 'auth'}
        <JournalAuthTab
          {authEvents}
          {filteredAuthEvents}
          {loadingAuth}
          {authError}
          {hasActiveSearch}
          {searchQuery}
          {authTruncated}
          {authTotal}
          {authSortKey}
          {authSortAsc}
          onSort={toggleAuthSort}
          onClearSearch={clearSearch}
          onRefresh={() => fetchAuthEvents()}
        />

      <!-- Tab 3: Command Audit -->
      {:else if activeTab === 'audit'}
        <JournalAuditTab
          {auditLogs}
          {filteredAuditLogs}
          {loadingAudit}
          {auditError}
          {hasActiveSearch}
          {searchQuery}
          {auditTruncated}
          {auditTotal}
          {auditSortKey}
          {auditSortAsc}
          onSort={toggleAuditSort}
          onClearSearch={clearSearch}
          onRefresh={() => fetchAuditLogs()}
        />

      <!-- Tab 4: Threats -->
      {:else if activeTab === 'threats'}
        <JournalThreatsTab
          {loadingThreats}
          {filteredThreats}
          {threatsError}
          {hasActiveSearch}
          {searchQuery}
          {threatRules}
          onClearSearch={clearSearch}
          onRetry={fetchThreats}
        />
      {/if}
    </div>
  </div>
</div>

<JournalDetailDrawer
  {selectedLog}
  bind:isOpen={isLogDrawerOpen}
  bind:activeDrawerTab
  {copiedField}
  onCopyField={copyField}
  onFilterByUnit={filterByDrawerUnit}
  onFilterByPid={filterByDrawerPid}
/>

<style>
  /* ── Log viewer ──────────────────────────────────────── */
  .log-viewer {
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 20px;
    overflow: hidden;
    flex: 1;
    min-height: 0;
  }
  .log-container {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    background: var(--color-bg-card);
    border: 1px solid var(--color-border);
    border-radius: 8px;
    font-family: 'JetBrains Mono', 'Fira Code', monospace;
    font-size: 12px;
  }
  :global(.log-container .table-frame) {
    flex: 1;
    min-height: 0;
  }
  :global(.log-container .table-wrap) {
    overflow-y: auto;
    box-shadow: none !important;
    border: none;
    border-radius: 0;
    background: transparent;
  }
</style>
