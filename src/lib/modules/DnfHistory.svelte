<script lang="ts">
  import SearchBar from '../components/ui/SearchBar.svelte';
  import FilterChips from '../components/ui/FilterChips.svelte';
  import { tableFeatures } from '../actions/tableFeatures';
  import Button from '../components/ui/Button.svelte';
  import SideDrawer from '../components/SideDrawer.svelte';
  import EmptyState from '../components/ui/EmptyState.svelte';
  import Badge from '../components/ui/Badge.svelte';
  import Table from '../components/ui/Table.svelte';
  import CodeEditor from '../components/CodeEditor.svelte';
  import PageHeader from '../components/PageHeader.svelte';
  import KebabMenu from '../components/KebabMenu.svelte';
  import DnfDryRunModal from '../components/DnfDryRunModal.svelte';

  import { tick, onDestroy } from 'svelte';
  import { SvelteSet } from 'svelte/reactivity';
  import { invoke } from '@tauri-apps/api/core';
  import { listen, type UnlistenFn } from '@tauri-apps/api/event';
  import { History, RefreshCw, Undo2, Calendar, Package, Search } from '@lucide/svelte';
  import { Trash2, Info, ListTree, CheckCircle, Database, XCircle } from '@lucide/svelte';
  import { AlertTriangle, Lock, Ban, Sparkles, ShieldAlert, Copy, Terminal, WrapText, ChevronDown } from '@lucide/svelte';
  import Select from '../components/ui/Select.svelte';
  import DatePicker from '../components/ui/DatePicker.svelte';
  import ContextMenu, { type ContextMenuItem } from '../components/ui/ContextMenu.svelte';
  import { highlightSegments } from '../utils/highlight.ts';
  import { uiStore } from '../stores/ui.svelte.ts';
  import { statusStore } from '../stores/status.svelte.ts';
  import { dnfStore } from '../stores/dnfStore.svelte.ts';
  import { aiStore } from '../stores/aiStore.svelte.ts';
  import DnfUpdatesTab from './dnf-history/DnfUpdatesTab.svelte';
  import DnfHistoryTab from './dnf-history/DnfHistoryTab.svelte';
  import DnfPackagesTab from './dnf-history/DnfPackagesTab.svelte';
  import DnfMaintenanceTab from './dnf-history/DnfMaintenanceTab.svelte';
  import DnfLogsTab from './dnf-history/DnfLogsTab.svelte';
  import DnfHistoryDrawer from './dnf-history/DnfHistoryDrawer.svelte';

  // ─── Types ──────────────────────────────────────────────────────────────────

  interface DnfHistoryEntry {
    id: number;
    command: string;
    date: string;
    action: string;
    altered: number;
  }

  interface DnfHistoryPackage {
    action: string;
    nevra: string;
    repo: string;
  }

  interface DnfUpdateEntry {
    package: string;
    arch: string;
    version: string;
    repo: string;
    size: string;
  }

  interface DnfLockInfo {
    locked: boolean;
    pid: number | null;
    process_name: string | null;
    lock_path: string | null;
  }

  // ─── Tab State ───────────────────────────────────────────────────────────────

  type Tab = 'updates' | 'history' | 'packages' | 'maintenance' | 'logs';
  // Another module can send the user to a specific tab ("View in History" from
  // the App Manager), so the requested tab wins over the default.
  const REQUESTED_TABS: Tab[] = ['updates', 'history', 'packages', 'maintenance', 'logs'];
  let activeTab = $state<Tab>(
    uiStore.targetSubTab && REQUESTED_TABS.includes(uiStore.targetSubTab as Tab)
      ? (uiStore.targetSubTab as Tab)
      : 'updates'
  );
  if (uiStore.targetSubTab && REQUESTED_TABS.includes(uiStore.targetSubTab as Tab)) {
    uiStore.targetSubTab = null;
  }

  // ─── Date Formatter ─────────────────────────────────────────────────────────

  function formatToLocalDate(dateStr: string): string {
    if (!dateStr) return '—';
    let iso = dateStr.trim();
    if (!iso.includes('T')) {
      iso = iso.replace(' ', 'T');
    }
    if (!iso.endsWith('Z') && !iso.includes('+')) {
      iso += 'Z';
    }
    const d = new Date(iso);
    if (isNaN(d.getTime())) return dateStr;

    const pad = (n: number) => n.toString().padStart(2, '0');
    const year = d.getFullYear();
    const month = pad(d.getMonth() + 1);
    const day = pad(d.getDate());
    let hoursNum = d.getHours();
    const ampm = hoursNum >= 12 ? 'PM' : 'AM';
    hoursNum = hoursNum % 12 || 12;
    const hours = pad(hoursNum);
    const mins = pad(d.getMinutes());
    const secs = pad(d.getSeconds());
    return `${year}-${month}-${day} ${hours}:${mins}:${secs} ${ampm}`;
  }

  // ─── DNF System Logs ─────────────────────────────────────────────────────────

  let dnfLogContent = $state('');
  let loadingLog = $state(false);
  let historyDetail = $state<DnfHistoryEntry | null>(null);
  let historyDetailOpen = $state(false);
  let historyPackages = $state<DnfHistoryPackage[]>([]);
  let historyPackagesLoading = $state(false);
  let historyActionFilter = $state<'all' | 'install' | 'upgrade' | 'erase'>('all');
  // Date range is a preset selector (same control as Journal logs) instead of
  // two raw date inputs; "all" is the default so history is never hidden.
  let historyRange = $state('all');
  let historyRangeBeforeCustom = $state('all');
  let lastNonCustomHistoryRange = $state('all');
  let historyCustomStart = $state('');
  let historyCustomEnd = $state('');
  let historyCustomOpen = $state(false);

  /** Local midnight (or end of day) of a YYYY-MM-DD value, as a timestamp. */
  function historyBound(value: string, endOfDay = false): number {
    if (!value) return NaN;
    return new Date(`${value}T${endOfDay ? '23:59:59' : '00:00:00'}`).getTime();
  }

  /** Timestamp of a history entry; dnf reports UTC without a zone marker. */
  function historyEntryTime(entry: DnfHistoryEntry): number {
    let iso = (entry.date || '').trim();
    if (!iso) return NaN;
    if (!iso.includes('T')) iso = iso.replace(' ', 'T');
    if (!iso.endsWith('Z') && !iso.includes('+')) iso += 'Z';
    return new Date(iso).getTime();
  }

  function shortDate(value: string): string {
    const [y, m, d] = value.split('-');
    return y && m && d ? `${m}/${d}/${y}` : value;
  }

  let historyRangeLabel = $derived(
    historyCustomStart
      ? `${shortDate(historyCustomStart)} - ${shortDate(historyCustomEnd || historyCustomStart)}`
      : 'Custom Range...'
  );

  let historyCustomValid = $derived(
    Boolean(historyCustomStart && historyCustomEnd && historyCustomStart <= historyCustomEnd)
  );

  /** Active bounds; NaN means "unbounded on this side". */
  let historyBounds = $derived.by(() => {
    if (historyRange === 'custom') {
      return {
        start: historyBound(historyCustomStart),
        end: historyBound(historyCustomEnd, true),
      };
    }
    if (historyRange === 'all') return { start: NaN, end: NaN };
    const days = parseInt(historyRange, 10);
    if (!Number.isFinite(days)) return { start: NaN, end: NaN };
    return { start: Date.now() - days * 86_400_000, end: NaN };
  });

  // Remember the preset the user came from so Cancel restores it.
  $effect(() => {
    if (historyRange !== 'custom') lastNonCustomHistoryRange = historyRange;
  });

  function handleHistoryRangeChange() {
    if (historyRange === 'custom') {
      historyRangeBeforeCustom = lastNonCustomHistoryRange;
      // One tick later: the click that picked the option must not close the
      // popover through a bubbling document handler.
      setTimeout(() => { historyCustomOpen = true; }, 0);
    } else {
      historyCustomOpen = false;
    }
  }

  function applyHistoryRange() {
    if (!historyCustomValid) {
      uiStore.addToast('Choose a start and end date with start before end', 'warning');
      return;
    }
    historyCustomOpen = false;
  }

  function cancelHistoryRange() {
    historyCustomOpen = false;
    historyRange = historyRangeBeforeCustom;
  }

  // ── Right-click menu on history rows (same actions as the Actions column) ──
  let historyMenu = $state<{ open: boolean; x: number; y: number; entry: DnfHistoryEntry | null }>({
    open: false,
    x: 0,
    y: 0,
    entry: null,
  });

  function openHistoryContextMenu(event: MouseEvent, entry: DnfHistoryEntry) {
    event.preventDefault();
    historyMenu = { open: true, x: event.clientX, y: event.clientY, entry };
  }

  let historyContextItems: ContextMenuItem[] = $derived.by(() => {
    const entry = historyMenu.entry;
    if (!entry) return [];
    const rollingBack = undoingId === entry.id;
    return [
      {
        label: 'Transaction details',
        icon: Info,
        action: () => { void openHistoryDetails(entry); },
      },
      {
        label: rollingBack ? 'Rolling back…' : 'Undo Transaction',
        icon: Undo2,
        danger: true,
        disabled: rollingBack,
        action: () => confirmUndo(entry),
      },
    ];
  });

  async function openHistoryDetails(entry: DnfHistoryEntry) {
    historyDetail = entry;
    historyDetailOpen = true;
    historyPackages = [];
    historyPackagesLoading = true;
    try {
      historyPackages = await invoke<DnfHistoryPackage[]>('dnf_history_info', { id: entry.id });
    } catch (e) {
      historyPackages = [];
      uiStore.addToast(`Could not read transaction #${entry.id}: ${e}`, 'error');
    } finally {
      historyPackagesLoading = false;
    }
  }
  let logPageSize = $state(100);
  let logPageSizeValue = $state('100');
  let logCurrentPage = $state(1);
  let logFollow = $state(false);
  let logFollowTimer: ReturnType<typeof setInterval> | null = null;
  let logRawView = $state(false);
  let logWrap = $state(true);

  interface DnfLogRow {
    stamp: string;
    message: string;
    level: 'error' | 'warn' | 'info';
  }

  function dnfLogLevel(message: string): 'error' | 'warn' | 'info' {
    if (/curl error|\berror\b|failed|failure|critical/i.test(message)) return 'error';
    if (/warn|timeout|retry|deprecat/i.test(message)) return 'warn';
    return 'info';
  }

  function parseDnfLogLine(line: string): DnfLogRow {
    const match = line.match(/^\[([^\]]+)\][^ ]*\s+(.*?)\s+dnf5\[\d+\]:\s*(.*)$/);
    if (match) {
      return { stamp: match[1], message: match[3], level: dnfLogLevel(match[3]) };
    }
    return { stamp: '', message: line, level: 'info' };
  }

  let logQuery = $state('');
  let logLevel = $state<'all' | 'error' | 'warn' | 'info'>('all');

  let logLines = $derived(dnfLogContent ? dnfLogContent.split('\n') : []);

  /** Search + severity filter over the log before pagination. */
  let filteredLogLines = $derived.by(() => {
    const query = logQuery.trim().toLowerCase();
    return logLines.filter(line => {
      if (!line.trim()) return false;
      const lower = line.toLowerCase();
      if (query && !lower.includes(query)) return false;
      if (logLevel === 'error' && !/error|crit|emerg|fail/.test(lower)) return false;
      if (logLevel === 'warn' && !/warn|timeout|retry|deprecat/.test(lower)) return false;
      if (logLevel === 'info' && /error|crit|emerg|fail|warn/.test(lower)) return false;
      return true;
    });
  });

  let totalLogPages = $derived(Math.max(1, Math.ceil(filteredLogLines.length / logPageSize)));

  let paginatedLogContent = $derived(() => {
    if (logLines.length === 0) return 'No log file content — /var/log/dnf.log is empty or missing.';
    if (filteredLogLines.length === 0) return 'No log lines match this filter.';
    const start = (logCurrentPage - 1) * logPageSize;
    const end = start + logPageSize;
    return filteredLogLines.slice(start, end).join('\n');
  });

  function toggleLogFollow() {
    logFollow = !logFollow;
    if (logFollow) {
      logFollowTimer = setInterval(() => {
        if (uiStore.isThrottled) return;
        void followDnfLog();
      }, 5000);
    } else if (logFollowTimer) {
      clearInterval(logFollowTimer);
      logFollowTimer = null;
    }
  }

  /** Follow tick: re-read without blanking the pane, then jump to the newest page. */
  async function followDnfLog() {
    await loadDnfLog({ silent: true });
    logCurrentPage = totalLogPages;
  }

  function setLogPage(p: number) {
    if (p < 1) logCurrentPage = 1;
    else if (p > totalLogPages) logCurrentPage = totalLogPages;
    else logCurrentPage = p;
  }

  let logReadInFlight = false;

  async function loadDnfLog(opts: { silent?: boolean } = {}) {
    // A tick while a read is still running is skipped, not queued.
    if (logReadInFlight) return;
    logReadInFlight = true;
    loadingLog = true;
    if (!opts.silent) statusStore.setBusy('Loading DNF log…');
    try {
      const content = await invoke<string>('dnf_read_log');
      // Replace the pane only after a successful read: the previous content
      // and page stay visible while following.
      dnfLogContent = content;
      logCurrentPage = 1;
      statusStore.setLastCommand('cat /var/log/dnf5.log', 0, true);
    } catch (e) {
      if (!opts.silent) {
        uiStore.addToast(`Failed to load DNF log: ${e}`, 'error');
        dnfLogContent = `Error: ${e}`;
        statusStore.setLastCommand('cat /var/log/dnf5.log', 1, false);
      }
    } finally {
      loadingLog = false;
      logReadInFlight = false;
      if (!opts.silent) statusStore.clearBusy();
    }
  }

  $effect(() => {
    if (activeTab === 'logs' && !dnfLogContent) loadDnfLog();
  });

  // ─── Updates State ───────────────────────────────────────────────────────────

  let updates = $state<DnfUpdateEntry[]>([]);
  let selectedUpdates = new SvelteSet<string>();
  let loadingUpdates = $state(false);

  /**
   * Identity of an update row. A package name can appear several times (one
   * row per architecture), so the architecture has to be part of the key —
   * otherwise the selection collapses the rows and the counter lies.
   */
  function updateKey(u: DnfUpdateEntry): string {
    return `${u.package}.${u.arch}`;
  }

  /** Last 40 lines of upgradeOutput — what the AI conflict explainer reads. */
  let terminalLines = $derived.by(() => {
    const lines = dnfStore.upgradeOutput.split('\n');
    return lines.slice(Math.max(0, lines.length - 40)).join('\n');
  });

  let upgradeTerminalRef = $state<HTMLDivElement | null>(null);
  let upgradeTerminalPinned = $state(true);
  let copiedUpgradeLog = $state(false);
  let showFailedOnly = $state(false);

  /** What the finished-upgrade log shows: the whole output or only failures. */
  let upgradeLogText = $derived(
    showFailedOnly && (dnfStore.upgradeSummary?.errors.length ?? 0) > 0
      ? (dnfStore.upgradeSummary?.errors ?? []).join('\n')
      : dnfStore.upgradeOutput
  );
  let upgradeLogLineCount = $derived.by(() => {
    const errors = dnfStore.upgradeSummary?.errors ?? [];
    if (showFailedOnly && errors.length > 0) return errors.length;
    return dnfStore.upgradeOutputLineCount;
  });

  // Keep the live tail at the newest line unless the user scrolled up to read
  // earlier output.
  $effect(() => {
    void dnfStore.upgradeOutput;
    if (!dnfStore.isUpgrading || !upgradeTerminalPinned) return;
    tick().then(() => {
      const element = upgradeTerminalRef;
      if (element) element.scrollTop = element.scrollHeight;
    });
  });

  function handleUpgradeTerminalScroll() {
    const element = upgradeTerminalRef;
    if (!element) return;
    upgradeTerminalPinned =
      element.scrollHeight - element.scrollTop - element.clientHeight <= 24;
  }

  function jumpUpgradeTerminalToLatest() {
    upgradeTerminalPinned = true;
    if (upgradeTerminalRef) {
      upgradeTerminalRef.scrollTop = upgradeTerminalRef.scrollHeight;
    }
  }

  function copyUpgradeLog() {
    navigator.clipboard.writeText(upgradeLogText).then(() => {
      copiedUpgradeLog = true;
      uiStore.addToast('Upgrade log copied', 'info', 2000);
      setTimeout(() => (copiedUpgradeLog = false), 2000);
    });
  }

  let selectAllUpdates = $derived(
    updates.length > 0 && selectedUpdates.size === updates.length
  );
  const visibleLogRows = $derived(
    paginatedLogContent()
      .split('\n')
      .filter((line, index, all) => line.trim() !== '' || (index === 0 && all.length > 1))
      .map(parseDnfLogLine)
  );

  // ─── Update list filters ────────────────────────────────────────────────────

  let updateSearch = $state('');
  let repoFilter = $state('all');
  let archFilter = $state('all');
  let securityOnly = $state(false);

  /** The repositories that offer updates, with the number of packages each. */
  let repoCounts = $derived.by(() => {
    const counts = new Map<string, number>();
    for (const u of updates) counts.set(u.repo, (counts.get(u.repo) ?? 0) + 1);
    return [...counts.entries()].sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]));
  });

  let archList = $derived([...new Set(updates.map((u) => u.arch))].sort());

  /** The updates that pass the search, repository, architecture and security filter. */
  let filteredUpdates = $derived(
    updates.filter((u) => {
      if (repoFilter !== 'all' && u.repo !== repoFilter) return false;
      if (archFilter !== 'all' && u.arch !== archFilter) return false;
      if (securityOnly && !dnfStore.isSecurityUpdate(u.package, u.arch, u.version)) return false;
      const query = updateSearch.trim().toLowerCase();
      if (query && !`${u.package} ${u.version} ${u.repo} ${u.arch}`.toLowerCase().includes(query)) {
        return false;
      }
      return true;
    })
  );

  /** The download size of every available update. */
  let totalListSize = $derived(
    formatSize(updates.reduce((acc, u) => acc + parseSize(u.size), 0))
  );

  /** How many of the available updates are covered by a security advisory. */
  let securityUpdateCount = $derived(
    updates.filter((u) => dnfStore.isSecurityUpdate(u.package, u.arch, u.version)).length
  );

  // ─── Size helpers ─────────────────────────────────────────────────────────────

  function parseSize(sizeStr: string): number {
    const units: Record<string, number> = {
      'B': 1, 'K': 1024, 'M': 1024 ** 2, 'G': 1024 ** 3,
      'KiB': 1024, 'MiB': 1024 ** 2, 'GiB': 1024 ** 3, 'TiB': 1024 ** 4,
      'k': 1024, 'm': 1024 ** 2, 'g': 1024 ** 3,
    };
    const match = sizeStr.trim().match(/^([\d.]+)\s*([a-zA-Z]+)?$/);
    if (!match) return 0;
    return parseFloat(match[1]) * (units[match[2] || 'B'] || 1);
  }

  function formatSize(bytes: number): string {
    if (bytes === 0) return '0 B';
    const k = 1024;
    const sizes = ['B', 'KiB', 'MiB', 'GiB', 'TiB'];
    const i = Math.floor(Math.log(bytes) / Math.log(k));
    return parseFloat((bytes / Math.pow(k, i)).toFixed(1)) + ' ' + sizes[i];
  }

  let totalSelectedSize = $derived(
    formatSize(
      updates
        .filter(u => selectedUpdates.has(updateKey(u)))
        .reduce((acc, u) => acc + parseSize(u.size), 0)
    )
  );


  // A machine with many updates would render hundreds of table rows at once.
  // The list is therefore filled step by step — the selection and the totals
  // always cover every update, only the rendering is limited.
  const UPDATE_PAGE_SIZE = 100;
  let visibleUpdateCount = $state(UPDATE_PAGE_SIZE);
  let visibleUpdates = $derived(filteredUpdates.slice(0, visibleUpdateCount));
  let hiddenUpdateCount = $derived(Math.max(0, filteredUpdates.length - visibleUpdateCount));

  // ─── Selection ───────────────────────────────────────────────────────────────

  function toggleSelectAll(e: Event) {
    const checked = (e.target as HTMLInputElement).checked;
    if (checked) {
      for (const u of updates) {
        selectedUpdates.add(updateKey(u));
      }
    } else {
      selectedUpdates.clear();
    }
  }

  function toggleUpdateSelection(key: string) {
    if (selectedUpdates.has(key)) {
      selectedUpdates.delete(key);
    } else {
      selectedUpdates.add(key);
    }
  }

  // ─── Check Updates ─────────────────────────────────────────────────────────

  let lastCheckedAt = $state('');

  async function checkUpdates() {
    dnfStore.resetUpgradeView();
    loadingUpdates = true;
    statusStore.setBusy('Checking for updates…');
    try {
      await refreshUpdates();
      lastCheckedAt = new Date().toLocaleTimeString();
      // The advisories decide which updates are security relevant — they are
      // read in the background, the list is usable right away.
      void dnfStore.loadAdvisories();
    } finally {
      loadingUpdates = false;
      statusStore.clearBusy();
    }
  }

  /**
   * Re-read the available updates without leaving the upgrade view — used
   * after a finished transaction so the list and the counters no longer show
   * the packages that were just upgraded.
   */
  async function refreshUpdates() {
    visibleUpdateCount = UPDATE_PAGE_SIZE;
    try {
      updates = await invoke<DnfUpdateEntry[]>('dnf_check_updates');
      uiStore.availableUpdatesCount = updates.length;
      statusStore.setLastCommand('dnf check-update', 0, true);
    } catch (e) {
      uiStore.addToast(`Failed to check updates: ${e}`, 'error');
      statusStore.setLastCommand('dnf check-update', 1, false);
      updates = [];
      uiStore.availableUpdatesCount = 0;
    }
  }

  async function startUpgrade() {
    if (selectedUpdates.size === 0) return;
    const pkgs = Array.from(selectedUpdates).map(p => p.trim()).filter(Boolean);
    await dnfStore.requestUpgrade(pkgs);
  }

  /**
   * The tooltip of an update row: the full NEVRA (so the user can see the
   * epoch) and the advisories that recommend it.
   */
  function updateTooltip(u: DnfUpdateEntry): string {
    const cleanVersion = u.version.includes(':') ? u.version.split(':').slice(1).join(':') : u.version;
    const parts = [`${u.package}-${cleanVersion}.${u.arch}`, u.repo, u.size];
    const advisories = dnfStore.advisoriesFor(u.package, u.arch, u.version);
    if (advisories.length) {
      parts.push(
        advisories
          .map((a) => `${a.id}${a.severity ? ` (${a.severity})` : ''}`)
          .join(', ')
      );
    }
    return parts.join('\n');
  }

  /** Upgrade every available update, not only the ticked rows. */
  function startUpgradeAll() {
    uiStore.confirm(
      'Update all packages',
      `This upgrades all ${updates.length} available updates (${totalListSize} to download). The full transaction is shown before anything is changed.`,
      () => dnfStore.requestUpgrade([]),
      false
    );
  }

  // ─── History ─────────────────────────────────────────────────────────────────

  let history = $state<DnfHistoryEntry[]>([]);
  let loadingHistory = $state(false);
  let undoingId = $state<number | null>(null);
  let historySearch = $state('');

  const filteredHistory = $derived(
    history.filter(h =>
      h.command.toLowerCase().includes(historySearch.toLowerCase()) ||
      h.action.toLowerCase().includes(historySearch.toLowerCase())
    ).sort((a, b) => b.id - a.id)
  );

  const historyActionFilters = [
    { id: 'all', label: 'All' },
    { id: 'install', label: 'Install' },
    { id: 'upgrade', label: 'Upgrade' },
    { id: 'erase', label: 'Erase' },
  ] as const;

  /** Apply the action filter, then group the rows by calendar day. */
  let historyGroups = $derived.by(() => {
    const { start, end } = historyBounds;
    const list = filteredHistory.filter(entry => {
      const time = historyEntryTime(entry);
      if (Number.isFinite(start) && time < start) return false;
      if (Number.isFinite(end) && time > end) return false;
      if (historyActionFilter === 'all') return true;
      return actionLabel(entry.action).toLowerCase() === historyActionFilter;
    });
    const groups = new Map<string, DnfHistoryEntry[]>();
    for (const entry of list) {
      const day = formatToLocalDate(entry.date).slice(0, 10);
      const bucket = groups.get(day);
      if (bucket) bucket.push(entry);
      else groups.set(day, [entry]);
    }
    return [...groups.entries()];
  });

  /** dnf history stores one letter: show the verb admins actually read. */
  function actionLabel(action: string): string {
    switch ((action || '').toUpperCase()) {
      case 'I': return 'Install';
      case 'U': return 'Upgrade';
      case 'E': return 'Erase';
      case 'R': return 'Reinstall';
      case 'D': return 'Downgrade';
      default: return action || 'Transaction';
    }
  }

  function actionBadge(action: string): string {
    // `dnf history` reports one letter; map that before the word forms.
    switch ((action || '').toUpperCase()) {
      case 'I': return 'badge-success';
      case 'U': return 'badge-info';
      case 'E': return 'badge-error';
      case 'D': return 'badge-warning';
      case 'R': return 'badge-info';
    }
    const a = action.toLowerCase();
    if (a.includes('install')) return 'badge-success';
    if (a.includes('remove') || a.includes('erase')) return 'badge-error';
    if (a.includes('update') || a.includes('upgrade')) return 'badge-info';
    if (a.includes('downgrade')) return 'badge-warning';
    return 'badge-muted';
  }

  async function loadHistory() {
    loadingHistory = true;
    statusStore.setBusy('Loading DNF history…');
    try {
      history = await invoke<DnfHistoryEntry[]>('list_dnf_history');
      statusStore.setLastCommand('dnf history list', 0, true);
    } catch (e) {
      uiStore.addToast(`Failed to load history: ${e}`, 'error');
      statusStore.setLastCommand('dnf history list', 1, false);
    } finally {
      loadingHistory = false;
      statusStore.clearBusy();
    }
  }

  function confirmUndo(entry: DnfHistoryEntry) {
    uiStore.confirm(
      'Rollback Transaction',
      `Are you sure you want to undo transaction #${entry.id}?\n\n"${entry.command || entry.action}" — ${entry.date}\n\nThis will ${entry.action.toLowerCase()} ${entry.altered} package(s). A polkit password prompt will appear.`,
      () => doUndo(entry.id),
      true
    );
  }

  async function doUndo(id: number, confirmed = false) {
    undoingId = id;
    statusStore.setBusy(`Undoing transaction #${id}…`);
    try {
      await invoke('undo_transaction', { id, confirmed });
      uiStore.addToast(`Successfully rolled back transaction #${id}`, 'success');
      statusStore.setLastCommand(`dnf history undo ${id} -y`, 0, true);
      loadHistory();
    } catch (e) {
      const message = String(e);
      if (message.startsWith('CONFIRMATION_REQUIRED:')) {
        // The helper's preview found the running kernel or a protected
        // package. Show its full package/risk list verbatim and retry the
        // same rollback with the explicit confirmation value.
        uiStore.confirm(
          'Rollback Requires Confirmation',
          message,
          () => doUndo(id, true),
          true
        );
        return;
      }
      uiStore.addToast(`Rollback failed: ${e}`, 'error');
      statusStore.setLastCommand(`dnf history undo ${id} -y`, 1, false);
    } finally {
      undoingId = null;
      statusStore.clearBusy();
    }
  }

  // ─── Find Packages ────────────────────────────────────────────────────────────

  let pkgQuery = $state('');
  let pkgOutput = $state('');
  let pkgLoading = $state(false);
  let pkgMode = $state<'search' | 'info' | 'versions'>('search');
  let pkgRaw = $state(false);

  interface PkgResult {
    name: string;
    arch: string;
    version: string;
    repo: string;
    summary: string;
    installed?: boolean;
  }

  interface DnfSearchResult extends PkgResult {
    installed: boolean;
  }

  let pkgSearchResults = $state<DnfSearchResult[]>([]);

  /** Turn dnf's human output into rows; the raw text stays one click away. */
  const pkgResults = $derived.by((): PkgResult[] => {
    const results: PkgResult[] = [];
    if (!pkgOutput || pkgOutput.startsWith('Error:')) return results;

    if (pkgMode === 'search') {
      for (const line of pkgOutput.split('\n')) {
        // dnf search puts two or more spaces (or a colon) between name.arch
        // and the summary; the summary itself contains single spaces.
        const match = line.match(/^\s*(\S+?)\.([a-z0-9_]+)(?:\s*:\s*|\s{2,})(.+)$/i);
        if (!match) continue;
        results.push({ name: match[1], arch: match[2], version: '', repo: '', summary: match[3].trim() });
      }
    } else if (pkgMode === 'versions') {
      for (const line of pkgOutput.split('\n')) {
        const cols = line.trim().split(/\s+/);
        if (cols.length < 3) continue;
        const nameArch = cols[0].match(/^(.+?)\.([a-z0-9_]+)$/i);
        if (!nameArch) continue;
        results.push({
          name: nameArch[1],
          arch: nameArch[2],
          version: cols[1],
          repo: cols[2],
          summary: '',
        });
      }
    } else {
      let current: Partial<PkgResult> | null = null;
      const commit = () => {
        if (current?.name) {
          results.push({ name: current.name, arch: current.arch ?? '', version: current.version ?? '', repo: current.repo ?? '', summary: current.summary ?? '' });
        }
        current = null;
      };
      for (const line of pkgOutput.split('\n')) {
        const trimmed = line.trim();
        if (/^(Installed|Available) Packages$/.test(trimmed)) { commit(); continue; }
        if (trimmed.startsWith('Name') && trimmed.includes(':')) {
          commit();
          current = { name: trimmed.split(':')[1].trim() };
        } else if (current && trimmed.startsWith('Version') && trimmed.includes(':')) {
          current.version = trimmed.split(':')[1].trim();
        } else if (current && trimmed.startsWith('Release') && trimmed.includes(':')) {
          current.version = `${current.version ?? ''}-${trimmed.split(':')[1].trim()}`;
        } else if (current && trimmed.startsWith('Architecture') && trimmed.includes(':')) {
          current.arch = trimmed.split(':')[1].trim();
        } else if (current && trimmed.startsWith('Repository') && trimmed.includes(':')) {
          current.repo = trimmed.split(':')[1].trim();
        } else if (current && trimmed.startsWith('Summary') && trimmed.includes(':')) {
          current.summary = trimmed.split(':').slice(1).join(':').trim();
        }
      }
      commit();
    }
    return results;
  });

  const pkgRows = $derived<PkgResult[]>(
    pkgMode === 'search' && pkgSearchResults.length > 0 ? pkgSearchResults : pkgResults
  );

  async function runPkgCmd(cmd: string) {
    if (!pkgQuery.trim()) return;
    pkgLoading = true;
    pkgOutput = '';
    statusStore.setBusy(`Running dnf ${cmd}…`);
    try {
      pkgMode = cmd as typeof pkgMode;
      pkgRaw = false;
      if (cmd === 'search') {
        try {
          pkgSearchResults = await invoke<DnfSearchResult[]>('dnf_search_packages_structured', {
            query: pkgQuery,
          });
        } catch {
          // repoquery is the richer path; fall back to plain search text.
          pkgSearchResults = [];
        }
        if (pkgSearchResults.length > 0) {
          pkgOutput = pkgSearchResults
            .map(row => `${row.name}.${row.arch}  ${row.version}  ${row.repo} — ${row.summary}`)
            .join('\n');
          statusStore.setLastCommand(`dnf repoquery --available ${pkgQuery}`, 0, true);
        } else {
          pkgOutput = await invoke('dnf_search_packages', { query: pkgQuery });
          statusStore.setLastCommand(`dnf search ${pkgQuery}`, 0, true);
        }
      } else if (cmd === 'info') {
        pkgSearchResults = [];
        pkgOutput = await invoke('dnf_package_info', { pkg: pkgQuery });
        statusStore.setLastCommand(`dnf info ${pkgQuery}`, 0, true);
      } else if (cmd === 'versions') {
        pkgSearchResults = [];
        pkgOutput = await invoke('dnf_list_versions', { pkg: pkgQuery });
        statusStore.setLastCommand(`dnf list --showduplicates ${pkgQuery}`, 0, true);
      }
    } catch (e) {
      pkgOutput = `Error: ${e}`;
      statusStore.setLastCommand(`dnf ${cmd}`, 1, false);
    } finally {
      pkgLoading = false;
      statusStore.clearBusy();
    }
  }

  // ─── Maintenance ─────────────────────────────────────────────────────────────

  let maintRunning = $state(false);
  let maintOutput = $state('');
  let maintLast = $state<{ name: string; at: string; ok: boolean } | null>(null);
  let maintLastByCmd = $state<Record<string, { at: string; ok: boolean }>>({});

  // Lock status
  let lockInfo = $state<DnfLockInfo | null>(null);
  let lockLoading = $state(false);
  let lockKillRunning = $state(false);

  async function checkLockStatus() {
    lockLoading = true;
    try {
      lockInfo = await invoke<DnfLockInfo>('dnf_check_lock_status');
    } catch (e) {
      lockInfo = null;
    } finally {
      lockLoading = false;
    }
  }

  async function killLock() {
    uiStore.confirm(
      'Remove Stale DNF Lock',
      'This will remove the stale DNF lock file.\n\nOnly proceed if you are CERTAIN no DNF process is running. Incorrect use may affect the package database.\n\ndnf check will run automatically after removal to verify integrity.',
      async () => {
        lockKillRunning = true;
        try {
          const result = await invoke<string>('dnf_kill_lock');
          uiStore.addToast('Lock removed. Running dnf check…', 'info');
          maintOutput = result;
          // Run integrity check automatically
          const checkOut = await invoke<string>('dnf_check');
          maintOutput += '\n\n--- dnf check output ---\n' + (checkOut || 'No issues found.');
          uiStore.addToast('Database integrity check complete.', 'success');
          await checkLockStatus();
        } catch (e) {
          uiStore.addToast(`Failed to remove lock: ${e}`, 'error');
          maintOutput = `Error: ${e}`;
        } finally {
          lockKillRunning = false;
        }
      },
      true
    );
  }

  function confirmMaintenance(cmdName: string, tauriCmd: string, warning: string) {
    uiStore.confirm(
      `Confirm ${cmdName}`,
      warning,
      () => runMaintenance(cmdName, tauriCmd),
      true
    );
  }

  async function runMaintenance(cmdName: string, tauriCmd: string) {
    maintRunning = true;
    maintOutput = `Running ${cmdName}…\nThis may take a moment.`;
    statusStore.setBusy(`Running ${cmdName}…`);
    try {
      const out = await invoke<string>(tauriCmd);
      maintLast = { name: cmdName, at: new Date().toLocaleTimeString(), ok: true };
      maintLastByCmd[cmdName] = { at: maintLast.at, ok: true };
      uiStore.addToast(`${cmdName} completed successfully`, 'success');
      statusStore.setLastCommand(cmdName, 0, true);
      maintOutput = out || 'Command completed with no output.';
    } catch (e) {
      maintLast = { name: cmdName, at: new Date().toLocaleTimeString(), ok: false };
      maintLastByCmd[cmdName] = { at: maintLast.at, ok: false };
      uiStore.addToast(`${cmdName} failed: ${e}`, 'error');
      statusStore.setLastCommand(cmdName, 1, false);
      maintOutput = `Error: ${e}`;
    } finally {
      maintRunning = false;
      statusStore.clearBusy();
    }
  }

  $effect(() => {
    if (activeTab !== 'logs' && logFollowTimer) {
      clearInterval(logFollowTimer);
      logFollowTimer = null;
      logFollow = false;
    }
  });

  onDestroy(() => {
    if (logFollowTimer) {
      clearInterval(logFollowTimer);
      logFollowTimer = null;
    }
  });

  // ─── Init ────────────────────────────────────────────────────────────────────

  $effect(() => {
    loadHistory();
    checkUpdates();
  });

  // After a finished transaction the list still shows the packages that were
  // just upgraded (and the counters still count them) — refresh it so the
  // page reflects what is actually still pending.
  $effect(() => {
    if (dnfStore.upgradeFinished) refreshUpdates();
  });

  // A new transaction starts a fresh view: do not carry the previous run's
  // failures-only filter or scroll state into it.
  $effect(() => {
    if (dnfStore.isUpgrading) {
      showFailedOnly = false;
      upgradeTerminalPinned = true;
    }
  });

  $effect(() => {
    if (activeTab === 'maintenance') checkLockStatus();
  });
</script>

<svelte:window
  onfocus={() => {
    if (logFollow) void followDnfLog();
  }}
/>

<div class="module-page">
  <PageHeader title="Packages & Updates" subtitle="Manage packages, view history, and perform system upgrades">
    {#if activeTab === 'history'}
      <div class="custom-range-container">
        <Select
          class="history-range-select {historyRange === 'custom' ? 'is-custom' : ''}"
          size="sm"
          ariaLabel="Filter transactions by date range"
          bind:value={historyRange}
          onchange={handleHistoryRangeChange}
        >
          <option value="all">All time</option>
          <option value="1">Last 24 Hours</option>
          <option value="3">Last 3 Days</option>
          <option value="7">Last 7 Days</option>
          <option value="30">Last 30 Days</option>
          <option value="custom">{historyRangeLabel}</option>
        </Select>

        {#if historyRange === 'custom' && historyCustomOpen}
          <div class="custom-range-popover">
            <div class="popover-row">
              <span class="popover-label">From</span>
              <DatePicker bind:value={historyCustomStart} placeholder="Start date" />
            </div>
            <div class="popover-row" style="margin-top: 10px;">
              <span class="popover-label">To</span>
              <DatePicker bind:value={historyCustomEnd} placeholder="End date" />
            </div>
            <div class="popover-actions">
              <button
                type="button"
                class="popover-btn apply-btn"
                disabled={!historyCustomValid}
                onclick={applyHistoryRange}
              >
                Apply
              </button>
              <button type="button" class="popover-btn cancel-btn" onclick={cancelHistoryRange}>
                Cancel
              </button>
            </div>
          </div>
        {/if}
      </div>
      <button class="header-refresh-btn" onclick={loadHistory} disabled={loadingHistory}>
        <RefreshCw size={13} class={loadingHistory ? 'animate-spin-slow' : ''} /> Refresh
      </button>
    {:else if activeTab === 'updates'}
      {#if lastCheckedAt}
        <span class="check-age">checked {lastCheckedAt}</span>
      {/if}
      <Button variant="outline" size="sm" onclick={checkUpdates} disabled={loadingUpdates}>
        <RefreshCw size={13} class={loadingUpdates ? 'animate-spin-slow' : ''} /> Check
      </Button>
    {:else if activeTab === 'packages'}
      <Button variant="primary" size="sm" onclick={() => runPkgCmd('search')} disabled={!pkgQuery || pkgLoading}>
        <Search size={13} /> Search
      </Button>
      <Button variant="outline" size="sm" onclick={() => runPkgCmd('info')} disabled={!pkgQuery || pkgLoading}>
        <Info size={13} /> Info
      </Button>
      <Button variant="outline" size="sm" onclick={() => runPkgCmd('versions')} disabled={!pkgQuery || pkgLoading}>
        <ListTree size={13} /> Versions
      </Button>
    {:else if activeTab === 'logs'}
      <button class="header-refresh-btn" onclick={() => loadDnfLog()} disabled={loadingLog}>
        <RefreshCw size={13} class={loadingLog ? 'animate-spin-slow' : ''} /> Refresh
      </button>
    {:else if activeTab === 'maintenance'}
      <Button variant="outline" size="sm" onclick={checkLockStatus} disabled={lockLoading}>
        <RefreshCw size={13} class={lockLoading ? 'animate-spin-slow' : ''} /> Check Lock
      </Button>
    {/if}
  </PageHeader>

  <!-- Tab bar + actions row -->
  <div class="controls-row">
    <div class="tab-bar">
      {#each [['updates','Updates'],['history','History'],['packages','Packages'],['maintenance','Maintenance'],['logs','Logs']] as [id, label]}
        <button class="tab-btn {activeTab === id ? 'active' : ''}" onclick={() => activeTab = id as Tab}>
          {label}
        </button>
      {/each}
    </div>

    <div class="tab-actions">
      {#if activeTab === 'history'}
        <SearchBar bind:value={historySearch} placeholder="Search history by command or action…" style="margin: 0; max-width: 320px;" />
        <FilterChips
          options={[...historyActionFilters]}
          bind:value={historyActionFilter}
          label="Filter transactions by action"
        />
      {:else if activeTab === 'updates'}
        {#if updates.length > 0}
          <Button variant="outline" size="sm" onclick={startUpgradeAll} disabled={dnfStore.isUpgrading}>
            <RefreshCw size={13} class={dnfStore.isUpgrading ? 'animate-spin-slow' : ''} />
            Update All
          </Button>
          <Button variant="primary" size="sm" onclick={startUpgrade} disabled={selectedUpdates.size === 0 || dnfStore.isUpgrading}>
            <RefreshCw size={13} class={dnfStore.isUpgrading ? 'animate-spin-slow' : ''} />
            Update {selectedUpdates.size} Package{selectedUpdates.size !== 1 ? 's' : ''} ({totalSelectedSize})
          </Button>
        {/if}
      {:else if activeTab === 'packages'}
        <SearchBar bind:value={pkgQuery} placeholder="Enter package name (e.g. htop)..." style="margin:0; width: 250px;" />
      {:else if activeTab === 'logs'}
        <span style="font-size:13px; color:var(--color-text-secondary);">reads /var/log/dnf.log</span>
      {/if}
    </div>
  </div>

  <!-- ── Updates Tab ─────────────────────────────────────────────────────────── -->
  {#if activeTab === 'updates'}
<DnfUpdatesTab
{UPDATE_PAGE_SIZE}
bind:activeTab
bind:archFilter
{archList}
{checkUpdates}
{copiedUpgradeLog}
{copyUpgradeLog}
{handleUpgradeTerminalScroll}
{hiddenUpdateCount}
{history}
{jumpUpgradeTerminalToLatest}
{loadHistory}
{loadingUpdates}
{lockInfo}
{repoCounts}
bind:repoFilter
bind:securityOnly
{securityUpdateCount}
{selectAllUpdates}
{selectedUpdates}
bind:showFailedOnly
{terminalLines}
{toggleSelectAll}
{toggleUpdateSelection}
{updateKey}
bind:updateSearch
{updateTooltip}
{updates}
{upgradeLogLineCount}
{upgradeLogText}
{upgradeTerminalPinned}
bind:upgradeTerminalRef
bind:visibleUpdateCount
{visibleUpdates}
/>
  {:else if activeTab === 'history'}
<DnfHistoryTab
{actionBadge}
{actionLabel}
{confirmUndo}
{formatToLocalDate}
{history}
{historyActionFilter}
{historyBounds}
{historyGroups}
{historySearch}
{loadingHistory}
{openHistoryContextMenu}
{openHistoryDetails}
{undoingId}
/>
  {:else if activeTab === 'packages'}
<DnfPackagesTab
{pkgLoading}
{pkgMode}
{pkgOutput}
bind:pkgQuery
bind:pkgRaw
{pkgRows}
{runPkgCmd}
/>
  {:else if activeTab === 'maintenance'}
<DnfMaintenanceTab
{confirmMaintenance}
{killLock}
{lockInfo}
{lockKillRunning}
{lockLoading}
{maintLast}
{maintLastByCmd}
{maintOutput}
{maintRunning}
{runMaintenance}
/>
  {:else if activeTab === 'logs'}
<DnfLogsTab
{filteredLogLines}
bind:logCurrentPage
{logFollow}
bind:logLevel
{logLines}
bind:logPageSize
bind:logPageSizeValue
bind:logQuery
bind:logRawView
bind:logWrap
{paginatedLogContent}
{setLogPage}
{toggleLogFollow}
{totalLogPages}
{visibleLogRows}
/>
  {/if}
</div>
<!-- Right-click menu for a history row: same actions as the Actions column. -->
<ContextMenu
  bind:isOpen={historyMenu.open}
  x={historyMenu.x}
  y={historyMenu.y}
  title={`Transaction #${historyMenu.entry?.id ?? ''}`}
  subtitle={historyMenu.entry
    ? `${historyMenu.entry.command || actionLabel(historyMenu.entry.action)} · ${formatToLocalDate(historyMenu.entry.date)}`
    : ''}
  items={historyContextItems}
/>

<DnfHistoryDrawer
{actionBadge}
{actionLabel}
{confirmUndo}
{formatToLocalDate}
{history}
{historyDetail}
bind:historyDetailOpen
{historyPackages}
{historyPackagesLoading}
{undoingId}
/>

<DnfDryRunModal onConfirm={() => selectedUpdates.clear()} />

<style>
.check-age {
    color: var(--color-text-muted);
    font-size: 11.5px;
  }
.custom-range-container {
    position: relative;
    display: inline-block;
    flex-shrink: 0;
  }
:global(.history-range-select) {
    width: 130px;
    flex: 0 0 130px;
    transition: width 0.18s ease, flex-basis 0.18s ease;
  }
:global(.history-range-select.is-custom) {
    width: 250px;
    flex: 0 0 250px;
  }
  @media (prefers-reduced-motion: reduce) {
    :global(.history-range-select) { transition: none; }
  }

.custom-range-popover {
    position: absolute;
    top: calc(100% + 6px);
    right: 0;
    z-index: 100;
    width: 310px;
    background: var(--color-bg-popover, var(--color-bg-card));
    border: 1px solid var(--color-border);
    border-radius: 8px;
    padding: 14px;
    box-shadow: 0 10px 25px -5px rgba(0, 0, 0, 0.25);
  }
.popover-row {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
.popover-label {
    font-size: 10px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.5px;
    color: var(--color-text-muted);
  }
.popover-actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 14px;
    padding-top: 10px;
    border-top: 1px solid var(--color-border-subtle);
  }
.popover-btn {
    font-family: inherit;
    font-size: 11px;
    font-weight: 600;
    padding: 5px 12px;
    border: none;
    border-radius: 6px;
    cursor: pointer;
    transition: all 0.15s ease;
  }
.popover-btn:focus-visible {
    outline: 2px solid var(--color-accent);
    outline-offset: 1px;
  }
.apply-btn {
    background: var(--color-accent);
    color: var(--color-text-on-accent);
  }
.apply-btn:hover:not(:disabled) {
    filter: brightness(1.08);
  }
.apply-btn:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }
.cancel-btn {
    background: var(--color-bg-hover);
    color: var(--color-text-secondary);
  }
.cancel-btn:hover {
    background: var(--color-active-bg);
    color: var(--color-text-primary);
  }
.controls-row :global(.tab-actions) {
    flex-wrap: wrap;
    row-gap: 8px;
  }
</style>
