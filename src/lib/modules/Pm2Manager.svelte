<script lang="ts">
  import { onMount, onDestroy, tick } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { RotateCw } from '@lucide/svelte';
  import { uiStore } from '../stores/ui.svelte.ts';
  import ConfigDiffModal from '../components/ConfigDiffModal.svelte';
  import { open } from '@tauri-apps/plugin-dialog';
  import Pm2HeaderStrip from './pm2/Pm2HeaderStrip.svelte';
  import Pm2InstallHero from './pm2/Pm2InstallHero.svelte';
  import Pm2FleetView from './pm2/Pm2FleetView.svelte';
  import Pm2EcosystemView from './pm2/Pm2EcosystemView.svelte';
  import Pm2DaemonView from './pm2/Pm2DaemonView.svelte';
  import Pm2ProcessDrawer from './pm2/Pm2ProcessDrawer.svelte';
  import Pm2ActivityDrawer from './pm2/Pm2ActivityDrawer.svelte';
  import Pm2LaunchModal from './pm2/Pm2LaunchModal.svelte';
  import Pm2ScaleModal from './pm2/Pm2ScaleModal.svelte';
  import Pm2NewEcosystemModal from './pm2/Pm2NewEcosystemModal.svelte';
  import Pm2ProcessContextMenu from './pm2/Pm2ProcessContextMenu.svelte';
  import { envIsSensitive, extractPm2Port, stripAnsi } from './pm2/pm2Format';
  import type { ParsedLogLine, Pm2Activity, Pm2ActivityTone, Pm2DumpInfo, Pm2EcosystemFile, Pm2LogOverview, Pm2Process, Pm2SavedDumpApp, Pm2StartupStatus, Pm2SystemStatus, ProcessSnapshot } from './pm2/types';

  // Active Top Navigation Scope. A GlobalSearch request captured at mount
  // always wins over a persisted tab.
  const initialTargetSubTab = uiStore.targetSubTab;
  let activeTab = $state<'fleet' | 'ecosystem' | 'daemon'>(
    initialTargetSubTab === 'ecosystem' || initialTargetSubTab === 'daemon'
      ? initialTargetSubTab
      : 'fleet'
  );

  async function handlePm2TabChange(t: string) {
    if (t === 'fleet') {
      if (showLogsDrawer && selectedInspectorTab === 'logs') loadLogs();
    } else if (t === 'daemon') {
      await loadProcesses(true);
      await loadAuxiliary();
    } else if (t === 'ecosystem') {
      await loadAuxiliary();
    }
  }

  // Loading and State
  let loading = $state(true);
  let refreshing = $state(false);
  let fleetError = $state<string | null>(null);

  // Dump drift, activity and process operations
  let dumpInfo = $state<Pm2DumpInfo | null>(null);
  let showActivityDrawer = $state(false);
  let activityLog = $state<Pm2Activity[]>([]);
  let showScaleModal = $state(false);
  let scaleTarget = $state<Pm2Process | null>(null);
  let scaleInstances = $state(1);
  let scaling = $state(false);
  let restartEvents = $state<Record<number, number[]>>({});
  let dismissedStorms = $state<Set<number>>(new Set());

  let activitySeq = 0;
  const ACTIVITY_KEY = 'lcp_pm2_activity_v1';
  const RESTART_WINDOW_MS = 5 * 60 * 1000;
  const RESTART_THRESHOLD = 3;
  let lastProcessSnapshot = new Map<number, ProcessSnapshot>();
  let hasProcessBaseline = false;
  let suppressProcessEvents = new Map<number, number>();
  let suppressAllProcessEventsUntil = 0;
  let showEcosystemDiffModal = $state(false);
  let systemStatus = $state<Pm2SystemStatus | null>(null);
  let processes = $state<Pm2Process[]>([]);
  let ecosystemFiles = $state<Pm2EcosystemFile[]>([]);
  let startupStatus = $state<Pm2StartupStatus | null>(null);
  let startupActionBusy = $state(false);
  // `unknown` means systemctl did not give a trustworthy answer.
  let startupStatusKnown = $derived(
    !!startupStatus && startupStatus.systemctl_available && startupStatus.unit_file_state !== 'unknown'
  );
  let savedDumpApps = $state<Pm2SavedDumpApp[]>([]);
  let savedDumpLoaded = $state(false);

  // Master-Detail & SideDrawer Selection State
  let selectedProcessId = $state<number | null>(null);
  let showProcessDrawer = $state(false);
  let showLogsDrawer = $state(false);
  let logFollow = $state(true);
  let drawerTab = $state<'vitals' | 'env'>('vitals');
  let selectedInspectorTab = $state<'logs' | 'vitals' | 'env'>('logs');
  let procContextMenu = $state<{
    show: boolean;
    x: number;
    y: number;
    process: Pm2Process | null;
  }>({ show: false, x: 0, y: 0, process: null });

  // Filters & Search
  let searchQuery = $state('');
  let statusFilter = $state<'all' | 'online' | 'stopped' | 'errored'>('all');
  let namespaceFilter = $state('all');
  let fleetView = $state<'cards' | 'table'>('table');
  let processSortKey = $state<'name' | 'status' | 'cpu' | 'memory' | 'restarts' | 'uptime' | 'instances'>('name');
  let processSortAsc = $state(true);
  let processPollPaused = $state(false);
  let lastProcessUpdate = $state<Date | null>(null);
  let processHistory = $state<Record<number, { cpu: number[]; mem: number[] }>>({});
  let revealedEnvKeys = $state<Set<string>>(new Set());
  let envSearchQuery = $state('');

  let uiStateLoaded = $state(false);
  const UI_STATE_KEY = 'lcp_pm2_ui_v1';
  const UI_STATE_VERSION = 2;
  const HISTORY_LIMIT = 40;

  // Copy Feedback
  let copiedCommand = $state<string | null>(null);
  let copiedLogs = $state(false);
  let copiedField = $state<string | null>(null);

  // Launch App Modal & Stepper State
  let showLaunchModal = $state(false);
  let launchStep = $state<1 | 2 | 3>(1);
  let bulkEnvText = $state('');
  let showBulkEnvInput = $state(false);

  let launchForm = $state({
    script_path: '',
    name: '',
    cwd: '',
    exec_mode: 'fork',
    instances: 1,
    watch: false,
    max_memory_restart: '500M',
    args: '',
    env_vars: [{ key: 'NODE_ENV', value: 'production' }]
  });

  let detectedRuntime = $derived.by(() => {
    const p = launchForm.script_path.toLowerCase().trim();
    if (!p) return null;
    if (p.endsWith('.py')) return { label: 'Python Script', badge: '🐍 Python', type: 'python' };
    if (p.endsWith('.sh') || p.endsWith('.bash')) return { label: 'Shell Script', badge: '🐚 Shell', type: 'shell' };
    if (p.endsWith('.json') || p.includes('ecosystem')) return { label: 'PM2 Ecosystem', badge: '📦 Ecosystem', type: 'ecosystem' };
    if (p.endsWith('.ts') || p.endsWith('.tsx')) return { label: 'TypeScript App', badge: '🔷 TypeScript', type: 'ts' };
    if (p.endsWith('.js') || p.endsWith('.mjs') || p.endsWith('.cjs')) return { label: 'Node.js App', badge: '🟩 Node.js', type: 'node' };
    return { label: 'Generic Executable', badge: '⚙️ Binary / Script', type: 'generic' };
  });

  /** Folders that sit between a project root and its real entrypoint. */
  const GENERIC_SCRIPT_DIRS = new Set([
    'dist',
    'build',
    'out',
    'src',
    'public',
    'static',
    'bin',
    'lib',
    'coverage',
    '.next',
    'node_modules',
  ]);

  let launchPathLooksLikeFolder = $derived.by(() => {
    const raw = launchForm.script_path.trim();
    if (!raw) return false;
    if (raw.endsWith('/')) return true;
    const base = raw.split('/').filter(Boolean).pop() || '';
    // An ecosystem file is a file even though it is not an executable.
    if (base.includes('.')) return false;
    return GENERIC_SCRIPT_DIRS.has(base.toLowerCase());
  });

  function slugName(value: string): string {
    return value
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, '-')
      .replace(/^-+|-+$/g, '');
  }

  /**
   * Derive a sane process name and working directory from an entrypoint,
   * skipping bundler output folders such as dist/ or build/.
   */
  function inferLaunchHints(forceName = false, forceCwd = false) {
    const raw = launchForm.script_path.trim().replace(/\/+$/, '');
    if (!raw) return;
    const segments = raw.split('/').filter(Boolean);
    const fileName = segments.pop() || '';
    if (!fileName) return;

    const dirSegments = [...segments];
    while (
      dirSegments.length > 0 &&
      GENERIC_SCRIPT_DIRS.has((dirSegments[dirSegments.length - 1] || '').toLowerCase())
    ) {
      dirSegments.pop();
    }
    const dirPath = raw.startsWith('/') ? `/${dirSegments.join('/')}` : '';

    if (dirPath && (forceCwd || !launchForm.cwd.trim())) {
      launchForm.cwd = dirPath;
    }

    if (forceName || !launchForm.name.trim()) {
      const baseName = fileName.replace(/\.[^/.]+$/, '');
      const parent = dirSegments[dirSegments.length - 1] || '';
      let inferred = baseName;
      if (['index', 'main', 'app', 'server', 'start', 'cli'].includes(baseName.toLowerCase())) {
        inferred = parent || baseName;
      }
      let slug = slugName(inferred);
      if (!slug) slug = slugName(baseName);
      if (slug) launchForm.name = slug;
    }
  }

  let launchDuplicateError = $derived.by(() => {
    const raw = launchForm.script_path.trim();
    if (!raw) return '';
    const name = launchForm.name.trim();
    const sameScript = processes.find((proc) => proc.script_path === raw);
    if (sameScript) {
      return `That entrypoint is already managed as "${sameScript.name}" (#${sameScript.pm_id}). Use Restart instead of launching a duplicate.`;
    }
    if (name) {
      const sameName = processes.find((proc) => proc.name === name);
      if (sameName) {
        return `The name "${name}" is already in use by ${sameName.script_path}. Choose another name.`;
      }
    }
    return '';
  });

  let livePm2Command = $derived.by(() => {
    let cmd = `pm2 start "${launchForm.script_path || '<script_path>'}"`;
    if (launchForm.name && launchForm.name.trim()) cmd += ` --name "${launchForm.name.trim()}"`;
    if (launchForm.cwd && launchForm.cwd.trim()) cmd += ` --cwd "${launchForm.cwd.trim()}"`;
    if (launchForm.exec_mode === 'cluster') {
      cmd += ` -i ${launchForm.instances || 'max'}`;
    }
    if (launchForm.max_memory_restart && launchForm.max_memory_restart.trim()) {
      cmd += ` --max-memory-restart ${launchForm.max_memory_restart.trim()}`;
    }
    if (launchForm.watch) cmd += ` --watch`;
    if (launchForm.args && launchForm.args.trim()) {
      cmd += ` -- ${launchForm.args.trim()}`;
    }
    return cmd;
  });

  // Ecosystem Editor
  let selectedEcosystemFile = $state<Pm2EcosystemFile | null>(null);
  let ecosystemContent = $state('');
  let originalEcosystemContent = $state('');
  let isEcosystemDirty = $derived(ecosystemContent !== originalEcosystemContent);
  let ecosystemOnly = $state('');
  let ecosystemEnv = $state('');
  let ecosystemValidationError = $state('');
  let ecosystemValidating = $state(false);
  let ecosystemLoadToken = 0;
  let showNewEcosystemModal = $state(false);
  let newEcosystemPath = $state('');
  let newEcosystemTemplate = $state<'express' | 'nest' | 'next' | 'microservice'>('express');

  // Logs Stream State
  let selectedLogType = $state<'combined' | 'err'>('combined');
  let rawLogText = $state<string>('');
  let logSearchQuery = $state('');
  let logAutoRefresh = $state(true);
  let logErrorsOnly = $state(false);
  let logAtBottom = $state(true);
  let logOverview = $state<Pm2LogOverview | null>(null);
  let logOverviewLoading = $state(false);
  let exportingLog = $state(false);
  let logRefreshInterval = $state(2); // seconds
  let logTailLines = $state('200');
  let logLoading = $state(false);
  let logContainerRef = $state<HTMLDivElement | null>(null);
  let logLoadToken = 0;

  // Timers
  let refreshTimer: any = null;
  let logStreamTimer: any = null;
  let processesInFlight = false;

  // Aggregate Metrics Computed
  let totalApps = $derived(processes.length);
  let onlineApps = $derived(processes.filter(p => p.status === 'online').length);
  let stoppedApps = $derived(processes.filter(p => p.status === 'stopped').length);
  let erroredApps = $derived(processes.filter(p => p.status === 'errored').length);
  let totalMemoryBytes = $derived(processes.reduce((acc, p) => acc + (p.memory || 0), 0));
  let totalCpuPercent = $derived(processes.reduce((acc, p) => acc + (p.cpu || 0), 0));

  // Filtered Processes for Master Pane
  let namespaceOptions = $derived.by(() => {
    const names = new Set(processes.map((proc) => proc.namespace || 'default'));
    return [...names].sort();
  });

  function toggleProcessSort(key: typeof processSortKey) {
    if (processSortKey === key) {
      processSortAsc = !processSortAsc;
    } else {
      processSortKey = key;
      processSortAsc = key === 'name' || key === 'status';
    }
  }

  function processSortValue(proc: Pm2Process, key: typeof processSortKey): number | string {
    switch (key) {
      case 'status':
        return proc.status;
      case 'cpu':
        return proc.cpu || 0;
      case 'memory':
        return proc.memory || 0;
      case 'restarts':
        return proc.restarts || 0;
      case 'uptime':
        return proc.uptime ? Date.now() - proc.uptime : 0;
      case 'instances':
        return proc.instances || 0;
      default:
        return proc.name;
    }
  }

  let filteredProcesses = $derived.by(() => {
    const query = searchQuery.trim().toLowerCase();
    const list = processes.filter((proc) => {
      if (statusFilter === 'online' && proc.status !== 'online') return false;
      if (statusFilter === 'stopped' && proc.status !== 'stopped') return false;
      if (statusFilter === 'errored' && proc.status !== 'errored') return false;
      if (namespaceFilter !== 'all' && (proc.namespace || 'default') !== namespaceFilter) {
        return false;
      }
      if (query) {
        return (
          proc.name.toLowerCase().includes(query) ||
          proc.pm_id.toString().includes(query) ||
          proc.pid?.toString().includes(query) ||
          proc.script_path.toLowerCase().includes(query)
        );
      }
      return true;
    });

    return list.sort((a, b) => {
      const left = processSortValue(a, processSortKey);
      const right = processSortValue(b, processSortKey);
      let result =
        typeof left === 'string' && typeof right === 'string'
          ? left.localeCompare(right)
          : Number(left) - Number(right);
      if (result === 0) result = a.pm_id - b.pm_id;
      return processSortAsc ? result : -result;
    });
  });

  // Selected process must belong to the current filter, otherwise the detail
  // pane would show an app the list says is filtered out.
  let selectedProcess = $derived.by<Pm2Process | null>(() => {
    // Follow the explicit selection only. Falling back to the first filtered
    // process would silently retarget the drawer's actions (stop, restart,
    // scale, delete) at an app the user never selected when a filter hides
    // the current one.
    if (selectedProcessId === null) return null;
    return processes.find(p => p.pm_id === selectedProcessId) ?? null;
  });

  // Restart storms (3+ restarts in five minutes) and dump drift.
  let restartStorms = $derived.by(() => {
    const now = Date.now();
    return processes
      .filter((proc) => !proc.is_module && !dismissedStorms.has(proc.pm_id))
      .map((proc) => ({
        process: proc,
        count: (restartEvents[proc.pm_id] || []).filter(
          (stamp) => now - stamp <= RESTART_WINDOW_MS
        ).length,
      }))
      .filter((item) => item.count >= RESTART_THRESHOLD)
      .sort((a, b) => b.count - a.count);
  });

  let dumpDrift = $derived.by(() => {
    if (!savedDumpLoaded) {
      // Without a successful dump read, every live app would look unsaved and
      // the banner would invite a save that drops saved-but-stopped apps.
      return { hasDrift: false, notSaved: [] as Pm2Process[], notRunning: [], noDump: false };
    }
    const live = processes.filter((proc) => !proc.is_module);
    const saved = savedDumpApps.filter((app) => !app.name.startsWith('pm2-'));
    const savedKeys = new Set(
      saved.map((app) => `${app.namespace || 'default'}:${app.name}`)
    );
    const savedScripts = new Set(
      saved.map((app) => app.script_path).filter((path) => Boolean(path))
    );
    const liveKeys = new Set(
      live.map((proc) => `${proc.namespace || 'default'}:${proc.name}`)
    );
    const liveScripts = new Set(
      live.map((proc) => proc.script_path).filter((path) => Boolean(path))
    );
    const notSaved = live.filter(
      (proc) =>
        !savedKeys.has(`${proc.namespace || 'default'}:${proc.name}`) &&
        !(proc.script_path && savedScripts.has(proc.script_path))
    );
    const notRunning = saved.filter(
      (app) =>
        !liveKeys.has(`${app.namespace || 'default'}:${app.name}`) &&
        !(app.script_path && liveScripts.has(app.script_path))
    );
    return {
      hasDrift: notSaved.length > 0 || notRunning.length > 0,
      notSaved,
      notRunning,
      noDump: dumpInfo !== null && !dumpInfo.exists,
    };
  });

  // Filtered Environment Variables
  let filteredEnvVars = $derived.by<[string, string][]>(() => {
    if (!selectedProcess?.env_vars) return [];
    const entries = Object.entries(selectedProcess.env_vars);
    if (!envSearchQuery.trim()) return entries;
    const q = envSearchQuery.toLowerCase();
    return entries.filter(
      ([k, v]) =>
        k.toLowerCase().includes(q) ||
        ((!envIsSensitive(k) || revealedEnvKeys.has(k)) && v.toLowerCase().includes(q))
    );
  });

  // Parsed log lines with level, timestamp and Nest context.
  let parsedLogs = $derived.by<ParsedLogLine[]>(() => {
    if (!rawLogText || rawLogText.trim().length === 0) return [];
    const lines = rawLogText.split('\n');
    const result: ParsedLogLine[] = [];
    const search = logSearchQuery.trim().toLowerCase();

    for (let i = 0; i < lines.length; i++) {
      const line = stripAnsi(lines[i]);
      if (!line && i === lines.length - 1) continue;

      let level: 'error' | 'warn' | 'info' = 'info';
      let timestamp: string | undefined;
      let context: string | undefined;
      let message = line;

      const nest = line.match(
        /^\[Nest\]\s+\d+\s+-\s+(.+?)\s+(LOG|ERROR|WARN|DEBUG|VERBOSE|FATAL)\s+(?:\[([^\]]+)\]\s+)?(.*)$/i
      );
      if (nest) {
        timestamp = nest[1].trim();
        const nestLevel = nest[2].toUpperCase();
        level = nestLevel === 'ERROR' || nestLevel === 'FATAL' ? 'error' : nestLevel === 'WARN' ? 'warn' : 'info';
        context = nest[3]?.trim();
        message = nest[4] || '';
      } else {
        // Word-boundary matching, so "preferred", "stderr" or a user name
        // containing "err" are not mistaken for error lines.
        if (
          /\b(error|err|fatal|exception|failure|failed|critical|panic)\b|\[(error|fatal)\]|\bERR!/i.test(
            line
          )
        ) {
          level = 'error';
        } else if (/\b(warn|warning)\b|\[warn\]/i.test(line)) {
          level = 'warn';
        }

        const tsMatch = line.match(
          /^(\d{4}-\d{2}-\d{2}[T ]\d{2}:\d{2}:\d{2}(?:\.\d+)?(?:Z|[+-]\d{2}:\d{2})?):?\s*(.*)$/
        );
        if (tsMatch) {
          timestamp = tsMatch[1];
          message = tsMatch[2] || '';
        }
      }

      if (search && !line.toLowerCase().includes(search)) {
        continue;
      }
      if (logErrorsOnly && level !== 'error') {
        continue;
      }

      result.push({
        lineNumber: i + 1,
        raw: line,
        level,
        timestamp,
        context,
        message,
      });
    }
    return result;
  });

  function envDisplayValue(key: string, value: string): string {
    return envIsSensitive(key) && !revealedEnvKeys.has(key) ? '••••••••' : value;
  }

  function toggleEnvReveal(key: string) {
    const next = new Set(revealedEnvKeys);
    if (next.has(key)) next.delete(key);
    else next.add(key);
    revealedEnvKeys = next;
  }

  async function copyPm2Command(proc: Pm2Process) {
    const command = `pm2 restart ${proc.name}`;
    try {
      await navigator.clipboard.writeText(command);
      uiStore.showToast(`Copied ${command}`, 'info');
    } catch {
      uiStore.showToast('Could not copy the PM2 command', 'error');
    }
  }

  function loadUiState() {
    try {
      const raw = localStorage.getItem(UI_STATE_KEY);
      if (!raw) return;
      const state = JSON.parse(raw);
      // A legacy cache (no version marker) may still hold the old 'cards'
      // default; ignore only that value, keep every other saved setting.
      if (
        state.uiVersion === UI_STATE_VERSION &&
        (state.fleetView === 'cards' || state.fleetView === 'table')
      ) {
        fleetView = state.fleetView;
      }
      if (['all', 'online', 'stopped', 'errored'].includes(state.statusFilter)) {
        statusFilter = state.statusFilter;
      }
      if (typeof state.searchQuery === 'string') searchQuery = state.searchQuery;
      if (typeof state.namespaceFilter === 'string') namespaceFilter = state.namespaceFilter;
      if (typeof state.processPollPaused === 'boolean') processPollPaused = state.processPollPaused;
      if (
        ['name', 'status', 'cpu', 'memory', 'restarts', 'uptime', 'instances'].includes(
          state.processSortKey
        )
      ) {
        processSortKey = state.processSortKey;
      }
      if (typeof state.processSortAsc === 'boolean') processSortAsc = state.processSortAsc;
      if (state.selectedProcessId === null || typeof state.selectedProcessId === 'number') {
        selectedProcessId = state.selectedProcessId;
      }
      if (
        !initialTargetSubTab &&
        !uiStore.targetSubTab &&
        ['fleet', 'ecosystem', 'daemon'].includes(state.activeTab)
      ) {
        activeTab = state.activeTab;
      }
    } catch {
      // Ignore a corrupt UI state cache.
    }
  }

  $effect(() => {
    const snapshot = {
      uiVersion: UI_STATE_VERSION,
      fleetView,
      statusFilter,
      searchQuery,
      namespaceFilter,
      processPollPaused,
      processSortKey,
      processSortAsc,
      selectedProcessId,
      activeTab,
    };
    if (!uiStateLoaded) return;
    try {
      localStorage.setItem(UI_STATE_KEY, JSON.stringify(snapshot));
    } catch {
      // A full/disabled storage must not break the page.
    }
  });

  $effect(() => {
    const target = uiStore.targetSubTab;
    if (!target) return;
    if (target === 'ecosystem' || target === 'daemon') {
      activeTab = target;
    } else if (target === 'fleet' || target === 'processes' || target === 'logs') {
      activeTab = 'fleet';
    }
    uiStore.targetSubTab = null;
  });

  // Jump straight to a specific PM2 process when navigated from another module (e.g. Nginx).
  $effect(() => {
    if (uiStore.activeTab !== 'pm2-manager' || !uiStore.navigationPayload) return;
    const payload = uiStore.navigationPayload;
    if (payload.pmId === undefined || processes.length === 0) return;
    const targetId = Number(payload.pmId);
    if (processes.some((p) => p.pm_id === targetId)) {
      activeTab = 'fleet';
      handleSelectProcess(targetId, true);
    }
    uiStore.navigationPayload = null;
  });

  function exposeViaNginx(proc: Pm2Process) {
    const port = extractPm2Port(proc) ?? '3000';
    uiStore.navigateTo('nginx-manager', 'sites', {
      initialDomain: `${proc.name}.local`,
      targetIp: '127.0.0.1',
      targetPort: port,
    });
  }

  // Keep unsaved ecosystem edits from disappearing on app close or reload.
  // Switching tabs keeps the editor state, so only file switches need a modal.
  $effect(() => {
    if (!isEcosystemDirty || typeof window === 'undefined') return;
    const handleBeforeUnload = (event: BeforeUnloadEvent) => {
      event.preventDefault();
      event.returnValue = '';
    };
    window.addEventListener('beforeunload', handleBeforeUnload);
    return () => window.removeEventListener('beforeunload', handleBeforeUnload);
  });

  // Also guard in-app module switches: leaving unmounts this page and would
  // silently discard the draft.
  $effect(() => {
    if (!isEcosystemDirty) return;
    return uiStore.registerLeaveGuard(() => isEcosystemDirty);
  });

  $effect(() => {
    // Wait for the first process scan before deciding a saved namespace no
    // longer exists.
    if (processes.length === 0) return;
    if (namespaceFilter !== 'all' && !namespaceOptions.includes(namespaceFilter)) {
      namespaceFilter = 'all';
    }
  });

  let envRevealOwner: number | null = null;
  $effect(() => {
    // A revealed secret belongs to one process only; never carry it over to
    // another app that happens to use the same variable name.
    if (selectedProcessId === envRevealOwner) return;
    envRevealOwner = selectedProcessId;
    if (revealedEnvKeys.size > 0) revealedEnvKeys = new Set();
  });

  function persistActivity() {
    try {
      localStorage.setItem(ACTIVITY_KEY, JSON.stringify(activityLog.slice(0, 50)));
    } catch {
      // A full/disabled storage must not break PM2 actions.
    }
  }

  function loadActivity() {
    try {
      const raw = localStorage.getItem(ACTIVITY_KEY);
      if (!raw) return;
      const parsed = JSON.parse(raw);
      if (!Array.isArray(parsed)) return;
      activityLog = parsed
        .filter(
          (event) =>
            event &&
            typeof event.id === 'number' &&
            typeof event.time === 'number' &&
            typeof event.title === 'string'
        )
        .slice(0, 50);
      activitySeq = activityLog.reduce(
        (max, event) => Math.max(max, event.id || 0),
        0
      );
    } catch {
      // Ignore a corrupt activity cache.
    }
  }

  function recordActivity(
    title: string,
    detail: string | undefined,
    tone: Pm2ActivityTone = 'info',
    pmId?: number,
    kind = 'event'
  ) {
    activityLog = [
      { id: ++activitySeq, time: Date.now(), title, detail, tone, pmId, kind },
      ...activityLog,
    ].slice(0, 50);
    persistActivity();
  }

  function clearActivity() {
    activityLog = [];
    persistActivity();
  }

  function dismissStorm(pmId: number) {
    dismissedStorms = new Set(dismissedStorms).add(pmId);
  }

  function viewStormProcess(proc: Pm2Process) {
    openLogsForProcess(proc);
  }

  function openActivityProcess(event: Pm2Activity) {
    if (event.pmId == null) return;
    const proc = processes.find((item) => item.pm_id === event.pmId);
    if (!proc) {
      uiStore.showToast('That process is no longer running.', 'warning');
      return;
    }
    showActivityDrawer = false;
    openLogsForProcess(proc);
  }

  function openScaleModal(proc: Pm2Process) {
    scaleTarget = proc;
    scaleInstances = Math.max(1, proc.instances || 1);
    showScaleModal = true;
  }

  async function submitScale() {
    if (!scaleTarget) return;
    const instances = Number(scaleInstances);
    if (!Number.isInteger(instances) || instances < 1 || instances > 64) {
      uiStore.showToast('Instances must be an integer between 1 and 64.', 'warning');
      return;
    }
    scaling = true;
    try {
      const name = scaleTarget.name;
      const pmId = scaleTarget.pm_id;
      const msg = await invoke<string>('pm2_scale', { name, instances });
      uiStore.showToast(msg, 'success');
      recordActivity(`Scaled ${name}`, `${instances} instance(s)`, 'success', pmId, 'scale');
      showScaleModal = false;
      await loadProcesses(false);
    } catch (err: any) {
      uiStore.showToast(err || 'Failed to scale application', 'error');
    } finally {
      scaling = false;
    }
  }

  /** Compare the new poll with the previous one to surface crashes/restarts. */
  function detectProcessChanges(next: Pm2Process[]) {
    if (!hasProcessBaseline) {
      lastProcessSnapshot = new Map(
        next.map((proc) => [
          proc.pm_id,
          {
            name: proc.name,
            status: proc.status,
            restarts: proc.restarts,
            unstable: proc.unstable_restarts,
          },
        ])
      );
      hasProcessBaseline = true;
      return;
    }

    const now = Date.now();
    const nextRestartEvents = { ...restartEvents };

    for (const proc of next) {
      if (proc.is_module) continue;
      const old = lastProcessSnapshot.get(proc.pm_id);
      if (!old) continue;

      const suppressed =
        now < (suppressProcessEvents.get(proc.pm_id) ?? 0) ||
        now < suppressAllProcessEventsUntil;

      if (!suppressed && proc.restarts > old.restarts) {
        const delta = proc.restarts - old.restarts;
        const stamps = [
          ...(nextRestartEvents[proc.pm_id] || []).filter(
            (stamp) => now - stamp <= RESTART_WINDOW_MS
          ),
          ...Array.from({ length: Math.min(delta, 10) }, () => now),
        ];
        nextRestartEvents[proc.pm_id] = stamps;
        if (dismissedStorms.has(proc.pm_id)) {
          const nextDismissed = new Set(dismissedStorms);
          nextDismissed.delete(proc.pm_id);
          dismissedStorms = nextDismissed;
        }
        recordActivity(
          `Restarted ${proc.name}`,
          `${delta} restart${delta === 1 ? '' : 's'} recorded`,
          'warning',
          proc.pm_id,
          'restart'
        );
      }

      if (!suppressed && proc.unstable_restarts > old.unstable) {
        recordActivity(
          `Unstable restarts: ${proc.name}`,
          `${proc.unstable_restarts} unstable restart(s)`,
          'error',
          proc.pm_id,
          'unstable'
        );
      }

      if (!suppressed && proc.status !== old.status) {
        if (proc.status === 'errored') {
          recordActivity(
            `${proc.name} is errored`,
            `PID ${proc.pid ?? '—'}`,
            'error',
            proc.pm_id,
            'status'
          );
        } else if (proc.status === 'stopped') {
          recordActivity(
            `${proc.name} stopped`,
            `Previous state: ${old.status}`,
            'warning',
            proc.pm_id,
            'status'
          );
        } else if (proc.status === 'online' && old.status !== 'online') {
          recordActivity(
            `${proc.name} is online`,
            `PID ${proc.pid ?? '—'}`,
            'success',
            proc.pm_id,
            'status'
          );
        }
      }
    }

    restartEvents = nextRestartEvents;
    lastProcessSnapshot = new Map(
      next.map((proc) => [
        proc.pm_id,
        {
          name: proc.name,
          status: proc.status,
          restarts: proc.restarts,
          unstable: proc.unstable_restarts,
        },
      ])
    );
  }

  function copyToClipboard(text: string, identifier: string) {
    navigator.clipboard.writeText(text).then(() => {
      copiedCommand = identifier;
      setTimeout(() => {
        if (copiedCommand === identifier) copiedCommand = null;
      }, 2000);
    });
  }

  function copyValue(val: string, label: string) {
    navigator.clipboard.writeText(val).then(() => {
      copiedField = label;
      uiStore.showToast(`Copied ${label}`, 'info');
      setTimeout(() => {
        if (copiedField === label) copiedField = null;
      }, 2000);
    });
  }

  function copyCurrentLogs() {
    if (!rawLogText) return;
    navigator.clipboard.writeText(stripAnsi(rawLogText)).then(() => {
      copiedLogs = true;
      setTimeout(() => copiedLogs = false, 2000);
    });
  }

  function handleLogScroll() {
    const container = logContainerRef;
    if (!container) return;
    const atBottom =
      container.scrollHeight - container.scrollTop - container.clientHeight <= 24;
    logAtBottom = atBottom;
    // Pause following while the user reads older lines, and resume once they
    // scroll back to the newest output.
    logFollow = atBottom;
  }

  function jumpToLatest() {
    logFollow = true;
    logAtBottom = true;
    if (logContainerRef) {
      logContainerRef.scrollTop = logContainerRef.scrollHeight;
    }
  }

  function currentLogPath(): string {
    if (!selectedProcess) return '';
    return selectedLogType === 'err'
      ? selectedProcess.err_log_path
      : selectedProcess.out_log_path;
  }

  /** The already-measured overview row for the log file on screen, if the
   *  overview listed it (it only reports the largest files). */
  const currentLogFile = $derived.by(() => {
    const path = currentLogPath();
    if (!path || !logOverview) return null;
    const name = path.split('/').pop() || '';
    return logOverview.files.find((file) => file.name === name) ?? null;
  });

  async function openLogFolder() {
    const home = systemStatus?.pm2_home;
    const directory = logOverview?.directory || (home ? `${home}/logs` : '');
    if (!directory) {
      uiStore.showToast('The PM2 log folder is not known yet.', 'warning');
      return;
    }
    try {
      await invoke('open_folder', { path: directory });
    } catch (err: any) {
      uiStore.showToast(String(err) || 'Could not open the log folder', 'error');
    }
  }

  async function downloadLogFile() {
    const logPath = currentLogPath();
    if (!logPath) {
      uiStore.showToast('Select a process with a log file first.', 'warning');
      return;
    }
    exportingLog = true;
    try {
      const saved = await invoke<string>('pm2_export_log', { logPath });
      uiStore.showToast(`Saved log to ${saved}`, 'success');
    } catch (err: any) {
      uiStore.showToast(String(err) || 'Could not export the log file', 'error');
    } finally {
      exportingLog = false;
    }
  }

  async function loadLogOverview() {
    logOverviewLoading = true;
    try {
      logOverview = await invoke<Pm2LogOverview>('pm2_get_log_overview');
    } catch {
      logOverview = null;
    } finally {
      logOverviewLoading = false;
    }
  }

  /** Merge the live process list into the saved dump metadata. */
  function mergeSavedDumpState(list: Pm2SavedDumpApp[]): Pm2SavedDumpApp[] {
    return list.map((app) => {
      const appNamespace = app.namespace || 'default';
      const match = processes.find(
        (proc) =>
          (proc.name === app.name &&
            (proc.namespace || 'default') === appNamespace) ||
          (!!app.script_path && proc.script_path === app.script_path)
      );
      return {
        ...app,
        is_currently_running: match?.status === 'online',
        current_pm_id: match?.pm_id,
      };
    });
  }

  /** Cheap telemetry refresh: only the live process list. */
  async function loadProcesses(silent = true) {
    if (processesInFlight) return;
    processesInFlight = true;
    try {
      const procList = await invoke<Pm2Process[]>('pm2_list_processes');
      detectProcessChanges(procList);

      const nextHistory = { ...processHistory };
      const currentIds = new Set(procList.map((proc) => proc.pm_id));
      for (const proc of procList) {
        const previous = nextHistory[proc.pm_id] ?? { cpu: [], mem: [] };
        nextHistory[proc.pm_id] = {
          cpu: [...previous.cpu, proc.cpu].slice(-HISTORY_LIMIT),
          mem: [...previous.mem, proc.memory].slice(-HISTORY_LIMIT),
        };
      }
      for (const key of Object.keys(nextHistory)) {
        if (!currentIds.has(Number(key))) delete nextHistory[Number(key)];
      }
      processHistory = nextHistory;

      processes = procList;
      lastProcessUpdate = new Date();
      fleetError = null;
      if (procList.length > 0) {
        if (selectedProcessId === null || !procList.some((p) => p.pm_id === selectedProcessId)) {
          selectedProcessId = procList[0].pm_id;
        }
      } else {
        selectedProcessId = null;
      }
      if (savedDumpApps.length > 0) {
        savedDumpApps = mergeSavedDumpState(savedDumpApps);
      }
    } catch (err: any) {
      fleetError = err?.message || String(err);
      if (!silent) throw err;
    } finally {
      processesInFlight = false;
    }
  }

  /** Slower data: ecosystem files, startup service and saved dump. */
  async function loadAuxiliary() {
    logOverviewLoading = true;
    const [ecoList, startStatus, savedList, dump, measuredLogs] = await Promise.all([
      invoke<Pm2EcosystemFile[]>('pm2_list_ecosystem_files', { customDirs: null }).catch(() => null),
      invoke<Pm2StartupStatus>('pm2_get_startup_status').catch(() => null),
      invoke<Pm2SavedDumpApp[]>('pm2_get_saved_dump_apps').catch(() => null),
      invoke<Pm2DumpInfo>('pm2_get_dump_info').catch(() => null),
      invoke<Pm2LogOverview>('pm2_get_log_overview').catch(() => null)
    ]);
    // Keep the previous model when a call fails. Replacing a failed saved-dump
    // read with an empty list would make every live app look unsaved and invite
    // a "Save dump" that drops the saved-but-stopped apps.
    if (ecoList) ecosystemFiles = ecoList;
    if (startStatus) startupStatus = startStatus;
    if (savedList) {
      savedDumpApps = mergeSavedDumpState(savedList);
      savedDumpLoaded = true;
    }
    if (dump) dumpInfo = dump;
    if (measuredLogs) logOverview = measuredLogs;
    logOverviewLoading = false;

    if (ecoList && ecoList.length > 0 && !selectedEcosystemFile) {
      selectEcosystemFile(ecoList[0]);
    }
  }

  // Full load: status once, processes, then the slower ecosystem/dump data.
  async function loadData(silent = false) {
    if (!silent) refreshing = true;
    try {
      const status = await invoke<Pm2SystemStatus>('pm2_get_system_status');
      systemStatus = status;
      if (status.installed) {
        await loadProcesses(false);
        await loadAuxiliary();
      }
    } catch (err: any) {
      if (!silent) {
        uiStore.showToast(err.message || 'Failed to communicate with PM2', 'error');
      } else {
        fleetError = err?.message || String(err);
      }
    } finally {
      loading = false;
      refreshing = false;
    }
  }

  // Lifecycle Actions
  async function handleProcessAction(action: string, target: string | number, confirmed = false) {
    if (!confirmed && (action === 'stop' || action === 'restart') && target !== 'all') {
      const proc = processes.find((process) => process.pm_id === Number(target));
      if (proc) {
        const stopping = action === 'stop';
        uiStore.confirm(
          `${stopping ? 'Stop' : 'Restart'} "${proc.name}"?`,
          stopping
            ? `This stops ${proc.name} (ID #${proc.pm_id}) until it is started again. All of its instances will stop.`
            : `This briefly interrupts ${proc.name} (ID #${proc.pm_id}) while PM2 restarts it. Use Reload for zero downtime instead.`,
          () => handleProcessAction(action, target, true),
          stopping
        );
        return;
      }
    }

    // Silence poll-derived events for this app while the action settles; the
    // action itself is recorded explicitly below.
    const suppressUntil = Date.now() + 8000;
    if (target === 'all') {
      suppressAllProcessEventsUntil = suppressUntil;
    } else {
      suppressProcessEvents.set(Number(target), suppressUntil);
    }
    try {
      const msg = await invoke<string>('pm2_process_action', {
        action,
        target: target.toString()
      });
      uiStore.showToast(msg, 'success');

      const targetId = target === 'all' ? null : Number(target);
      const proc = targetId != null ? processes.find((p) => p.pm_id === targetId) : null;
      const labels: Record<string, string> = {
        start: 'Started',
        stop: 'Stopped',
        restart: 'Restarted',
        reload: 'Reloaded',
        delete: 'Deleted',
        reset: 'Reset restart counters for',
      };
      const tone: Pm2ActivityTone =
        action === 'delete' ? 'error' : action === 'stop' ? 'warning' : action === 'reset' ? 'info' : 'success';
      recordActivity(
        `${labels[action] || action} ${proc?.name || (target === 'all' ? 'all processes' : `#${target}`)}`,
        undefined,
        tone,
        targetId ?? undefined,
        'action'
      );
      await loadProcesses(false);
      if (activeTab === 'fleet' && showLogsDrawer && selectedInspectorTab === 'logs') {
        loadLogs();
      }
    } catch (err: any) {
      uiStore.showToast(err || `Failed to ${action} process`, 'error');
    }
  }

  async function handleSaveDump() {
    try {
      const msg = await invoke<string>('pm2_save_dump');
      uiStore.showToast(msg, 'success');
      recordActivity('Saved process dump', `${processes.length} app(s)`, 'success', undefined, 'dump');
      await loadAuxiliary();
    } catch (err: any) {
      uiStore.showToast(err || 'Failed to save PM2 dump', 'error');
    }
  }

  async function handleResurrect() {
    try {
      const msg = await invoke<string>('pm2_resurrect_dump');
      uiStore.showToast(msg, 'success');
      recordActivity('Resurrected saved dump', `${savedDumpApps.length} saved app(s)`, 'success', undefined, 'dump');
      suppressAllProcessEventsUntil = Date.now() + 8000;
      await loadProcesses(false);
      await loadAuxiliary();
    } catch (err: any) {
      uiStore.showToast(err || 'Failed to resurrect PM2 dump', 'error');
    }
  }

  async function handleStartSavedApp(app: Pm2SavedDumpApp) {
    try {
      const msg = await invoke<string>('pm2_start_saved_app', {
        name: app.name,
        scriptPath: app.script_path,
        namespace: app.namespace || 'default',
        cwd: app.cwd || null,
        execMode: app.exec_mode || null,
        instances: app.instances || null,
        watch: app.watch || null,
        maxMemoryRestart: app.max_memory_restart || null,
        args: app.args && app.args.length > 0 ? app.args : null,
        envVars: app.env_vars && Object.keys(app.env_vars).length > 0 ? app.env_vars : null
      });
      uiStore.showToast(msg, 'success');
      recordActivity(`Started saved app ${app.name}`, app.script_path, 'success', undefined, 'action');
      await loadProcesses(false);
      await loadAuxiliary();
    } catch (err: any) {
      uiStore.showToast(err || `Failed to start saved app ${app.name}`, 'error');
    }
  }

  async function handleDeleteSavedApp(app: Pm2SavedDumpApp) {
    try {
      const msg = await invoke<string>('pm2_delete_saved_app', {
        name: app.name,
        namespace: app.namespace || 'default'
      });
      uiStore.showToast(msg, 'success');
      recordActivity(`Removed ${app.name} from dump`, undefined, 'warning', undefined, 'dump');
      await loadAuxiliary();
    } catch (err: any) {
      uiStore.showToast(err || `Failed to delete ${app.name} from dump`, 'error');
    }
  }

  async function handleFlushLogs(target?: string | number) {
    const hasTarget = target !== undefined && target !== null && target !== '';
    try {
      const msg = await invoke<string>('pm2_flush_logs', {
        target: hasTarget ? target.toString() : null
      });
      uiStore.showToast(msg, 'success');
      recordActivity(
        'Flushed logs',
        hasTarget ? `Process #${target}` : 'All PM2 logs',
        'info',
        typeof target === 'number' ? target : undefined,
        'logs'
      );
      loadLogs();
      void loadLogOverview();
    } catch (err: any) {
      uiStore.showToast(err || 'Failed to flush logs', 'error');
    }
  }

  // ═════════════════════════════════════════════════════════════════════════
  // CONFIRMATION DIALOG PROMPTS (UX SAFETY)
  // ═════════════════════════════════════════════════════════════════════════
  function promptDeleteProcess(proc: Pm2Process) {
    uiStore.confirm(
      `Delete Process "${proc.name}"`,
      `Are you sure you want to stop and delete "${proc.name}" (ID #${proc.pm_id}, PID: ${proc.pid ?? 'None'}) from PM2? All running instances will be terminated.`,
      () => handleProcessAction('delete', proc.pm_id),
      true
    );
  }

  function promptFlushLogs(proc?: Pm2Process | null) {
    const targetName = proc ? `"${proc.name}" (ID #${proc.pm_id})` : 'all PM2 processes';
    const targetId = proc ? proc.pm_id : undefined;
    uiStore.confirm(
      proc ? 'Flush Application Logs' : 'Flush All PM2 Logs',
      `Are you sure you want to flush/clear the stdout & stderr log files for ${targetName}? Existing log history on disk will be emptied.`,
      () => handleFlushLogs(targetId),
      true
    );
  }

  function promptStopAll() {
    uiStore.confirm(
      'Stop Entire PM2 Fleet',
      'Are you sure you want to stop all active Node.js processes across this cluster?',
      () => handleProcessAction('stop', 'all'),
      true
    );
  }

  function promptReloadAll() {
    uiStore.confirm(
      'Reload Entire Cluster',
      'This will perform a zero-downtime reload across all running PM2 applications. Proceed?',
      () => handleProcessAction('reload', 'all'),
      false
    );
  }

  function promptResurrect() {
    const count = savedDumpApps.length;
    uiStore.confirm(
      'Resurrect Applications from Dump',
      `Restore ${count > 0 ? `${count} saved applications` : 'all applications'} from ~/.pm2/dump.pm2 into active PM2 memory?`,
      () => handleResurrect(),
      false
    );
  }

  function promptDeleteSavedApp(app: Pm2SavedDumpApp) {
    const label = app.namespace && app.namespace !== 'default'
      ? `${app.name} (${app.namespace})`
      : app.name;
    uiStore.confirm(
      `Remove "${label}" from Saved Dump`,
      `Are you sure you want to remove "${label}" from ~/.pm2/dump.pm2? It will no longer be restored automatically on system reboot.`,
      () => handleDeleteSavedApp(app),
      true
    );
  }

  async function setStartupEnabled(enable: boolean) {
    const service = startupStatus?.service_name;
    if (!service || !startupStatusKnown || !startupStatus?.unit_exists) return;
    startupActionBusy = true;
    try {
      // Shared privileged route: the helper re-validates the unit name and
      // protected-unit policy. Never touch the PM2 daemon itself.
      await invoke('unit_action', {
        name: `${service}.service`,
        action: enable ? 'enable' : 'disable',
        userMode: false,
      });
      startupStatus = await invoke<Pm2StartupStatus>('pm2_get_startup_status');
    } catch (err) {
      uiStore.handleError(err, `Failed to ${enable ? 'enable' : 'disable'} ${service}.service`);
    } finally {
      startupActionBusy = false;
    }
  }

  function promptSetStartupEnabled(enable: boolean) {
    const service = `${startupStatus?.service_name || 'pm2-<user>'}.service`;
    uiStore.confirm(
      enable ? 'Enable PM2 boot startup' : 'Disable PM2 boot startup',
      `This ${enable ? 'enables' : 'disables'} ${service} ${enable ? 'so PM2 starts automatically at boot' : 'so PM2 will no longer start at boot'}. A polkit prompt may appear.`,
      () => setStartupEnabled(enable),
      !enable
    );
  }

  // Logs stream handling for currently selected process
  async function loadLogs() {
    if (!systemStatus?.installed) return;
    const token = ++logLoadToken;
    logLoading = true;
    try {
      let logPath = '';
      if (!selectedProcess) {
        logPath = `${systemStatus.pm2_home}/pm2.log`;
      } else {
        logPath = selectedLogType === 'err' ? selectedProcess.err_log_path : selectedProcess.out_log_path;
      }

      if (logPath) {
        const content = await invoke<string>('pm2_read_logs', {
          logPath,
          lines: parseInt(logTailLines, 10) || 200
        });
        if (token !== logLoadToken) return;
        rawLogText = content;
        await tick();
        if (logContainerRef) {
          if (logFollow) {
            logContainerRef.scrollTop = logContainerRef.scrollHeight;
            logAtBottom = true;
          } else {
            logAtBottom =
              logContainerRef.scrollHeight -
                logContainerRef.scrollTop -
                logContainerRef.clientHeight <=
              24;
          }
        }
      } else {
        // Never leave another process's text under this app's header.
        rawLogText = selectedProcess
          ? `[No log file is configured for "${selectedProcess.name}".]`
          : '';
      }
    } catch (err: any) {
      if (token !== logLoadToken) return;
      rawLogText = `[Error reading logs: ${err}]`;
    } finally {
      if (token === logLoadToken) logLoading = false;
    }
  }

  // Select a process for the live logs drawer. The details drawer is explicit.
  function handleSelectProcess(id: number, openDetails = false) {
    selectedProcessId = id;
    if (openDetails) {
      showLogsDrawer = false;
      showProcessDrawer = true;
    } else {
      selectedInspectorTab = 'logs';
      showLogsDrawer = true;
      logFollow = true;
      logAtBottom = true;
      loadLogs();
      // The header shows the file's size and age, so re-measure it on open.
      void loadLogOverview();
    }
  }

  function openLogsForProcess(proc: Pm2Process) {
    statusFilter = 'all';
    searchQuery = '';
    namespaceFilter = 'all';
    logSearchQuery = '';
    logErrorsOnly = false;
    selectedProcessId = proc.pm_id;
    selectedInspectorTab = 'logs';
    activeTab = 'fleet';
    showProcessDrawer = false;
    showLogsDrawer = true;
    logFollow = true;
    logAtBottom = true;
    loadLogs();
    void loadLogOverview();
  }

  function openProcessContextMenu(event: MouseEvent, proc: Pm2Process) {
    event.preventDefault();
    event.stopPropagation();
    procContextMenu = {
      show: true,
      x: Math.min(event.clientX, window.innerWidth - 250),
      y: Math.min(event.clientY, window.innerHeight - 340),
      process: proc,
    };
  }

  function closeProcessContextMenu() {
    if (procContextMenu.show) {
      procContextMenu = { ...procContextMenu, show: false, process: null };
    }
  }

  // Launch custom process
  async function launchProcess() {
    if (!launchForm.script_path.trim()) {
      uiStore.showToast('Please specify a script or entry file path', 'warning');
      return;
    }

    inferLaunchHints();

    if (launchPathLooksLikeFolder) {
      uiStore.showToast(
        'That path looks like a folder. Select the entry file inside it, such as dist/main.js.',
        'warning'
      );
      return;
    }
    if (launchDuplicateError) {
      uiStore.showToast(launchDuplicateError, 'warning');
      return;
    }

    try {
      const envMap: Record<string, string> = {};
      for (const env of launchForm.env_vars) {
        if (env.key.trim()) envMap[env.key.trim()] = env.value;
      }

      const argsArr = launchForm.args.trim()
        ? launchForm.args.split(/\s+/).filter(Boolean)
        : null;

      const msg = await invoke<string>('pm2_start_custom_process', {
        options: {
          script_path: launchForm.script_path.trim(),
          name: launchForm.name.trim() || null,
          cwd: launchForm.cwd.trim() || null,
          instances: launchForm.exec_mode === 'cluster' ? launchForm.instances : null,
          exec_mode: launchForm.exec_mode,
          watch: launchForm.watch,
          max_memory_restart: launchForm.max_memory_restart.trim() || null,
          args: argsArr,
          env_vars: Object.keys(envMap).length > 0 ? envMap : null
        }
      });

      uiStore.showToast(msg, 'success');
      recordActivity(
        `Launched ${launchForm.name.trim() || launchForm.script_path.trim()}`,
        launchForm.script_path.trim(),
        'success',
        undefined,
        'action'
      );
      showLaunchModal = false;
      resetLaunchForm();
      await loadProcesses(false);
      await loadAuxiliary();
    } catch (err: any) {
      uiStore.showToast(err || 'Failed to start process', 'error');
    }
  }

  // File & Directory Browsing for Launch Modal
  async function browseScriptFile() {
    try {
      const selected = await open({
        multiple: false,
        directory: false,
        title: 'Select Node.js / PM2 Entrypoint Script',
        filters: [
          { name: 'JavaScript & TypeScript (*.js, *.ts, *.mjs, *.cjs)', extensions: ['js', 'mjs', 'cjs', 'ts', 'jsx', 'tsx'] },
          { name: 'Python & Shell Scripts (*.py, *.sh)', extensions: ['py', 'sh', 'bash'] },
          { name: 'JSON & Ecosystem Configs (*.json, *.yml)', extensions: ['json', 'yaml', 'yml'] },
          { name: 'All Files (*.*)', extensions: ['*'] }
        ]
      });
      if (selected && typeof selected === 'string') {
        launchForm.script_path = selected;
        inferLaunchHints();
      }
    } catch (e) {
      uiStore.showToast(`File selection error: ${e}`, 'error');
    }
  }

  async function browseWorkingDir() {
    try {
      const selected = await open({
        multiple: false,
        directory: true,
        title: 'Select Working Directory (CWD)'
      });
      if (selected && typeof selected === 'string') {
        launchForm.cwd = selected;
      }
    } catch (e) {
      uiStore.showToast(`Directory selection error: ${e}`, 'error');
    }
  }

  async function browseEcosystemDestination() {
    try {
      const selected = await open({
        multiple: false,
        directory: true,
        title: 'Select Destination Directory for Ecosystem Config'
      });
      if (selected && typeof selected === 'string') {
        newEcosystemPath = `${selected.replace(/\/+$/, '')}/ecosystem.config.js`;
      }
    } catch (e) {
      uiStore.showToast(`Directory selection error: ${e}`, 'error');
    }
  }

  function addEnvPreset(key: string, value: string) {
    const existing = launchForm.env_vars.find(e => e.key === key);
    if (existing) {
      existing.value = value;
      launchForm.env_vars = [...launchForm.env_vars];
    } else {
      launchForm.env_vars = [...launchForm.env_vars, { key, value }];
    }
  }

  function parseAndApplyBulkEnv() {
    if (!bulkEnvText.trim()) return;
    const lines = bulkEnvText.split('\n');
    for (const line of lines) {
      const trimmed = line.trim();
      if (!trimmed || trimmed.startsWith('#')) continue;
      const eqIdx = trimmed.indexOf('=');
      if (eqIdx > 0) {
        const key = trimmed.slice(0, eqIdx).trim();
        let val = trimmed.slice(eqIdx + 1).trim();
        if ((val.startsWith('"') && val.endsWith('"')) || (val.startsWith("'") && val.endsWith("'"))) {
          val = val.slice(1, -1);
        }
        if (key) {
          const existing = launchForm.env_vars.find(e => e.key === key);
          if (existing) {
            existing.value = val;
          } else {
            launchForm.env_vars.push({ key, value: val });
          }
        }
      }
    }
    launchForm.env_vars = [...launchForm.env_vars];
    bulkEnvText = '';
    showBulkEnvInput = false;
    uiStore.showToast('Environment variables imported', 'success');
  }

  function resetLaunchForm() {
    launchStep = 1;
    bulkEnvText = '';
    showBulkEnvInput = false;
    launchForm = {
      script_path: '',
      name: '',
      cwd: '',
      exec_mode: 'fork',
      instances: 1,
      watch: false,
      max_memory_restart: '500M',
      args: '',
      env_vars: [{ key: 'NODE_ENV', value: 'production' }]
    };
  }

  function addEnvRow() {
    launchForm.env_vars = [...launchForm.env_vars, { key: '', value: '' }];
  }

  function removeEnvRow(index: number) {
    launchForm.env_vars = launchForm.env_vars.filter((_, i) => i !== index);
  }

  // Ecosystem file handling
  async function applyEcosystemFile(file: Pm2EcosystemFile) {
    const token = ++ecosystemLoadToken;
    try {
      const content = await invoke<string>('pm2_read_ecosystem_file', { path: file.path });
      // A slower read from a previously-clicked file must not overwrite the
      // file the user selected last.
      if (token !== ecosystemLoadToken) return;
      // Only switch the editor after the content is in hand. Switching first
      // would leave the old file's text paired with the new file's path, and a
      // later save could write it to the wrong config.
      selectedEcosystemFile = file;
      ecosystemContent = content;
      originalEcosystemContent = content;
      ecosystemOnly = '';
      ecosystemEnv = '';
      ecosystemValidationError = '';
    } catch (err: any) {
      if (token !== ecosystemLoadToken) return;
      uiStore.showToast(`Failed to read ${file.name}: ${err}`, 'error');
    }
  }

  function selectEcosystemFile(file: Pm2EcosystemFile) {
    if (selectedEcosystemFile?.path === file.path) return;
    if (isEcosystemDirty) {
      uiStore.confirm(
        'Unsaved Ecosystem Changes',
        `${selectedEcosystemFile?.name ?? 'The current config'} has unsaved changes. Opening ${file.name} will discard them. Continue?`,
        () => applyEcosystemFile(file),
        true
      );
      return;
    }
    void applyEcosystemFile(file);
  }

  async function validateEcosystemContent(): Promise<boolean> {
    if (!selectedEcosystemFile) return false;
    ecosystemValidating = true;
    ecosystemValidationError = '';
    try {
      await invoke('pm2_validate_ecosystem', {
        path: selectedEcosystemFile.path,
        content: ecosystemContent,
      });
      return true;
    } catch (err: any) {
      ecosystemValidationError = String(err);
      return false;
    } finally {
      ecosystemValidating = false;
    }
  }

  async function saveEcosystemFile(): Promise<boolean> {
    const file = selectedEcosystemFile;
    if (!file) return false;
    const content = ecosystemContent;
    try {
      await invoke<string>('pm2_write_ecosystem_file', {
        path: file.path,
        content,
        createOnly: false,
      });
      // Do not clear the dirty state of a different file if the user managed
      // to switch while the write was in flight.
      if (selectedEcosystemFile?.path === file.path) {
        originalEcosystemContent = content;
        ecosystemValidationError = '';
      }
      uiStore.showToast(`Saved ${file.name}`, 'success');
      recordActivity(`Saved ${file.name}`, file.path, 'success', undefined, 'ecosystem');
      return true;
    } catch (err: any) {
      if (selectedEcosystemFile?.path === file.path) {
        ecosystemValidationError = String(err);
        showEcosystemDiffModal = false;
      }
      uiStore.showToast('The ecosystem file could not be saved. See the editor error.', 'error');
      return false;
    }
  }

  async function openSaveEcosystemModal() {
    if (!selectedEcosystemFile) return;
    if (!(await validateEcosystemContent())) {
      uiStore.showToast('Fix the syntax errors before saving.', 'error');
      return;
    }
    showEcosystemDiffModal = true;
  }

  async function startEcosystemFile() {
    if (!selectedEcosystemFile) return;
    if (isEcosystemDirty) {
      uiStore.confirm(
        'Save Before Starting',
        `${selectedEcosystemFile.name} has unsaved changes. Save them before PM2 starts this config?`,
        async () => {
          if (await saveEcosystemFile()) {
            await startEcosystemFile();
          }
        },
        false
      );
      return;
    }

    const only = ecosystemOnly
      .split(',')
      .map((name) => name.trim())
      .filter(Boolean)
      .join(',');
    const environment = ecosystemEnv.trim();
    try {
      const msg = await invoke<string>('pm2_start_ecosystem', {
        path: selectedEcosystemFile.path,
        only: only || null,
        envName: environment || null
      });
      ecosystemValidationError = '';
      uiStore.showToast(msg, 'success');
      const detail = [
        selectedEcosystemFile.path,
        only ? `--only ${only}` : '',
        environment ? `--env ${environment}` : ''
      ].filter(Boolean).join(' · ');
      recordActivity(
        `Started ecosystem ${selectedEcosystemFile.name}`,
        detail,
        'success',
        undefined,
        'ecosystem'
      );
      await loadProcesses(false);
      await loadAuxiliary();
    } catch (err: any) {
      const message = String(err);
      if (/syntax|invalid json|unsupported ecosystem/i.test(message)) {
        ecosystemValidationError = message;
      }
      uiStore.showToast(message || 'Failed to start ecosystem file', 'error');
    }
  }

  function generateTemplateContent(type: string): string {
    if (type === 'express') {
      return `module.exports = {
  apps: [
    {
      name: 'express-api',
      script: './src/server.js',
      instances: 'max',
      exec_mode: 'cluster',
      watch: false,
      max_memory_restart: '500M',
      env: {
        NODE_ENV: 'development',
        PORT: 3000
      },
      env_production: {
        NODE_ENV: 'production',
        PORT: 8080
      }
    }
  ]
};`;
    } else if (type === 'nest') {
      return `module.exports = {
  apps: [
    {
      name: 'nest-service',
      script: 'dist/main.js',
      instances: 2,
      exec_mode: 'cluster',
      env: {
        NODE_ENV: 'production'
      }
    }
  ]
};`;
    } else if (type === 'next') {
      return `module.exports = {
  apps: [
    {
      name: 'nextjs-web',
      script: 'node_modules/next/dist/bin/next',
      args: 'start -p 3000',
      instances: 'max',
      exec_mode: 'cluster',
      env: {
        NODE_ENV: 'production'
      }
    }
  ]
};`;
    } else {
      return `module.exports = {
  apps: [
    {
      name: 'background-worker',
      script: './worker.js',
      instances: 1,
      exec_mode: 'fork',
      restart_delay: 5000,
      env: {
        NODE_ENV: 'production'
      }
    }
  ]
};`;
    }
  }

  async function createNewEcosystemFile() {
    if (!newEcosystemPath.trim()) {
      uiStore.showToast('Please specify a valid path for ecosystem.config.js', 'warning');
      return;
    }

    try {
      const content = generateTemplateContent(newEcosystemTemplate);
      await invoke<string>('pm2_write_ecosystem_file', {
        path: newEcosystemPath.trim(),
        content,
        createOnly: true
      });
      uiStore.showToast('Ecosystem configuration created successfully', 'success');
      recordActivity('Created ecosystem config', newEcosystemPath.trim(), 'success', undefined, 'ecosystem');
      showNewEcosystemModal = false;
      await loadAuxiliary();
    } catch (err: any) {
      uiStore.showToast(err || 'Failed to create ecosystem file', 'error');
    }
  }

  onMount(() => {
    loadUiState();
    uiStateLoaded = true;
    loadActivity();
    loadData();

    // 3s Live Telemetry Refresh
    refreshTimer = setInterval(() => {
      if (uiStore.isThrottled) return;
      if (systemStatus?.installed && activeTab === 'fleet' && !processPollPaused) {
        // Only live telemetry; ecosystem scans and systemctl do not belong on
        // a three-second loop.
        loadProcesses(true);
      }
    }, 3000);

    // 2s Logs Auto-Stream Refresh
    logStreamTimer = setInterval(() => {
      if (uiStore.isThrottled) return;
      if (
        systemStatus?.installed &&
        activeTab === 'fleet' &&
        showLogsDrawer &&
        selectedInspectorTab === 'logs' &&
        logAutoRefresh
      ) {
        loadLogs();
      }
    }, logRefreshInterval * 1000);
  });

  onDestroy(() => {
    if (refreshTimer) clearInterval(refreshTimer);
    if (logStreamTimer) clearInterval(logStreamTimer);
  });
</script>

<div class="module-page">
  <Pm2HeaderStrip
    bind:activeTab
    bind:statusFilter
    bind:processPollPaused
    bind:showLaunchModal
    bind:showActivityDrawer
    {systemStatus}
    {processes}
    {ecosystemFiles}
    {savedDumpApps}
    {totalApps}
    {onlineApps}
    {stoppedApps}
    {erroredApps}
    {totalCpuPercent}
    {totalMemoryBytes}
    {dumpInfo}
    {dumpDrift}
    {lastProcessUpdate}
    {activityLog}
    {fleetError}
    {restartStorms}
    {refreshing}
    ontabchange={handlePm2TabChange}
    {loadData}
    {promptReloadAll}
    {promptStopAll}
    {handleProcessAction}
    {handleSaveDump}
    {promptResurrect}
    {promptFlushLogs}
    {viewStormProcess}
    {dismissStorm}
  />

  <!-- ═════════════════════════════════════════════════════════════════════════ -->
  <!-- 4. MAIN WORKSPACE BODY -->
  <!-- ═════════════════════════════════════════════════════════════════════════ -->
  <div class="pm2-workspace-body">
    {#if !loading && (!systemStatus || !systemStatus.installed)}
      <Pm2InstallHero {copiedCommand} {copyToClipboard} {loadData} {refreshing} />
    {:else if systemStatus?.installed}
      {#if activeTab === 'fleet'}
        <Pm2FleetView
          bind:activeTab
          {processes}
          {savedDumpApps}
          bind:searchQuery
          bind:processSortKey
          bind:processSortAsc
          bind:namespaceFilter
          bind:statusFilter
          bind:fleetView
          {filteredProcesses}
          {namespaceOptions}
          {selectedProcess}
          {processHistory}
          {dumpInfo}
          {dumpDrift}
          bind:showLaunchModal
          bind:showLogsDrawer
          bind:showProcessDrawer
          bind:selectedLogType
          bind:logTailLines
          bind:logSearchQuery
          bind:logErrorsOnly
          bind:logAutoRefresh
          {logRefreshInterval}
          bind:logFollow
          {logLoading}
          {parsedLogs}
          {currentLogFile}
          bind:logAtBottom
          bind:logContainerRef
          {copiedLogs}
          {exportingLog}
          {promptResurrect}
          {handleStartSavedApp}
          {handleSaveDump}
          {handleSelectProcess}
          {handleProcessAction}
          {openProcessContextMenu}
          {openLogsForProcess}
          {copyPm2Command}
          {openScaleModal}
          {promptFlushLogs}
          {promptDeleteProcess}
          {loadLogs}
          {jumpToLatest}
          {handleLogScroll}
          {openLogFolder}
          {downloadLogFile}
          {copyCurrentLogs}
          {toggleProcessSort}
        />
      {:else if activeTab === 'ecosystem'}
        <Pm2EcosystemView
          {ecosystemFiles}
          {selectedEcosystemFile}
          bind:showNewEcosystemModal
          {selectEcosystemFile}
          {isEcosystemDirty}
          {openSaveEcosystemModal}
          {ecosystemValidating}
          {startEcosystemFile}
          bind:ecosystemOnly
          bind:ecosystemEnv
          bind:ecosystemValidationError
          bind:ecosystemContent
        />
      {:else if activeTab === 'daemon'}
        <Pm2DaemonView
          {systemStatus}
          {startupStatus}
          {startupStatusKnown}
          {startupActionBusy}
          {logOverview}
          {logOverviewLoading}
          {savedDumpApps}
          {dumpInfo}
          {copiedCommand}
          {copyToClipboard}
          {promptSetStartupEnabled}
          {openLogFolder}
          {loadLogOverview}
          {promptFlushLogs}
          {handleSaveDump}
          {handleResurrect}
          {promptResurrect}
          {handleStartSavedApp}
          {handleProcessAction}
          {promptDeleteSavedApp}
        />
      {/if}
    {:else if loading}
      <div class="pm2-loading">
        <RotateCw size={22} class="spin" />
        <span>Connecting to PM2…</span>
      </div>
    {/if}
  </div>
</div>


<!-- ═════════════════════════════════════════════════════════════════════════ -->
<!-- SIDE DRAWER: APPLICATION DETAILS INSPECTOR -->
<!-- ═════════════════════════════════════════════════════════════════════════ -->
<Pm2ProcessDrawer
  {selectedProcess}
  {processHistory}
  bind:showProcessDrawer
  bind:drawerTab
  bind:envSearchQuery
  {filteredEnvVars}
  {systemStatus}
  {revealedEnvKeys}
  {handleProcessAction}
  {exposeViaNginx}
  {promptFlushLogs}
  {promptDeleteProcess}
  {copyValue}
  {envDisplayValue}
  {toggleEnvReveal}
/>

<Pm2ActivityDrawer bind:showActivityDrawer {activityLog} {clearActivity} {openActivityProcess} />

<Pm2LaunchModal
  bind:showLaunchModal
  bind:launchStep
  {launchForm}
  bind:bulkEnvText
  bind:showBulkEnvInput
  {detectedRuntime}
  {launchPathLooksLikeFolder}
  {launchDuplicateError}
  {livePm2Command}
  {copiedCommand}
  {copyToClipboard}
  {launchProcess}
  {browseScriptFile}
  {browseWorkingDir}
  {inferLaunchHints}
  {addEnvRow}
  {parseAndApplyBulkEnv}
  {addEnvPreset}
  {removeEnvRow}
/>

<Pm2ScaleModal
  bind:showScaleModal
  {scaleTarget}
  bind:scaleInstances
  {scaling}
  {submitScale}
/>

<Pm2NewEcosystemModal
  bind:showNewEcosystemModal
  bind:newEcosystemPath
  bind:newEcosystemTemplate
  {browseEcosystemDestination}
  {createNewEcosystemFile}
/>

<Pm2ProcessContextMenu
  {procContextMenu}
  {closeProcessContextMenu}
  {openLogsForProcess}
  {handleSelectProcess}
  {copyPm2Command}
  {exposeViaNginx}
  {handleProcessAction}
  {openScaleModal}
  {promptFlushLogs}
  {promptDeleteProcess}
/>

<svelte:window
  onclick={closeProcessContextMenu}
  oncontextmenu={() => {
    if (procContextMenu.show) closeProcessContextMenu();
  }}
  onfocus={() => {
    // Catch up immediately when the window becomes visible again.
    if (systemStatus?.installed && activeTab === 'fleet' && !processPollPaused) {
      loadProcesses(true);
    }
    if (
      systemStatus?.installed &&
      activeTab === 'fleet' &&
      showLogsDrawer &&
      selectedInspectorTab === 'logs' &&
      logAutoRefresh
    ) {
      loadLogs();
    }
  }}
  onkeydown={(event) => {
    if (event.key === 'Escape') closeProcessContextMenu();
  }}
  onblur={closeProcessContextMenu}
/>

{#if selectedEcosystemFile}
  <ConfigDiffModal
    bind:show={showEcosystemDiffModal}
    filePath={selectedEcosystemFile.path}
    title={`Review ${selectedEcosystemFile.name} Changes`}
    oldContent={originalEcosystemContent}
    newContent={ecosystemContent}
    warningMessage="Ensure module export syntax and process names are valid before saving."
    onconfirm={async () => {
      if (await saveEcosystemFile()) showEcosystemDiffModal = false;
    }}
    oncancel={() => showEcosystemDiffModal = false}
  />
{/if}

<style>
  .module-page {
    display: flex;
    flex-direction: column;
    gap: var(--page-content-gap);
    position: absolute;
    inset: 0;
    overflow: hidden;
    color: var(--color-text-primary);
    background: var(--color-bg-base);
    box-sizing: border-box;
  }
  .pm2-workspace-body {
    flex: 1;
    min-height: 0;
    overflow: hidden;
    display: flex;
    flex-direction: column;
  }
  .pm2-loading {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 10px;
    color: var(--color-text-muted);
    font-size: 12px;
  }
</style>
