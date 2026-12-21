<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import {
    HardDrive, Server, Activity, Terminal, ArrowUpRight,
    Zap, Layers, Package, Play, Square, RotateCcw, Database,
    FileText, Trash2, Search, Copy, Globe, Folder, Flame
  } from '@lucide/svelte';
  import ContextMenu, { type ContextMenuItem } from '../components/ui/ContextMenu.svelte';
  import { uiStore } from '../stores/ui.svelte.ts';
  import { open as openUrl } from '@tauri-apps/plugin-shell';
  import DashboardHeader from './dashboard/DashboardHeader.svelte';
  import DashboardMetrics from './dashboard/DashboardMetrics.svelte';
  import DashboardPanels from './dashboard/DashboardPanels.svelte';
  import AttentionModal from './dashboard/AttentionModal.svelte';
  import StorageDetailModal from './dashboard/StorageDetailModal.svelte';
  import WatchdogModal from './dashboard/WatchdogModal.svelte';
  import { formatCheckedAt, formatShortDate, formatStorageBytes } from './dashboard/dashboardFormat';
  import type {
    DashboardLogEntry,
    FootprintContextItem,
    GroupedLogEntry,
    NeedsAttentionItem,
    ProcessItem,
    ServiceDaemon,
    StorageContextItem,
  } from './dashboard/types';



  let osInfo = $state<any>(null);
  let systemStats = $state<any>(null);
  let diskUsage = $state<any[]>([]);
  let networkInterfaces = $state<any[]>([]);
  let appFootprint = $state<Record<'Flatpak' | 'RPM', { count: number; sizeBytes: number }> | null>(null);
  let appFootprintError = $state(false);

  // Initial Top Processes (Guarantees immediate rich rendering without empty layout flash)
  let topProcesses = $state<ProcessItem[]>([]);
  let processesLoaded = $state(false);
  let processesError = $state(false);

  const DEFAULT_WATCHDOG_SERVICES: ServiceDaemon[] = [
    { name: 'systemd-journald.service', label: 'Journal Logging', status: 'unknown', subState: 'checking' },
    { name: 'firewalld.service', label: 'Firewall Daemon', status: 'unknown', subState: 'checking' },
    { name: 'sshd.service', label: 'OpenSSH Server', status: 'unknown', subState: 'checking' },
    { name: 'NetworkManager.service', label: 'Network Manager', status: 'unknown', subState: 'checking' },
    { name: 'crond.service', label: 'Cron Scheduler', status: 'unknown', subState: 'checking' },
    { name: 'nginx.service', label: 'NGINX Web Server', status: 'unknown', subState: 'checking' }
  ];

  function getInitialWatchdogServices(): ServiceDaemon[] {
    try {
      const stored = localStorage.getItem('dashboard_watchdog_services');
      if (stored) {
        const parsed = JSON.parse(stored);
        // An empty list is a valid choice: the user unpinned every service and
        // does not want the defaults back on the next launch.
        if (Array.isArray(parsed)) {
          return parsed.map(svc => ({ ...svc, status: 'unknown', subState: 'checking' }));
        }
      }
    } catch {}
    return DEFAULT_WATCHDOG_SERVICES;
  }

  // Watchdog Services
  let watchdogServices = $state<ServiceDaemon[]>(getInitialWatchdogServices());
  let servicesLoaded = $state(false);
  let servicesError = $state(false);
  let showWatchdogModal = $state(false);
  let showAttentionModal = $state(false);
  let availableUnits = $state<Array<{ name: string; description: string; active_state: string }>>([]);
  let loadingUnits = $state(false);
  let watchdogSearchQuery = $state('');
  let draggedIndex = $state<number | null>(null);
  let dragOverIndex = $state<number | null>(null);

  function handleDragStart(e: DragEvent, index: number) {
    draggedIndex = index;
    if (e.dataTransfer) {
      e.dataTransfer.effectAllowed = 'move';
      e.dataTransfer.setData('text/plain', String(index));
    }
  }

  function handleDragOver(e: DragEvent, index: number) {
    e.preventDefault();
    if (draggedIndex === null || draggedIndex === index) return;
    dragOverIndex = index;
  }

  function handleDragLeave(index: number) {
    if (dragOverIndex === index) {
      dragOverIndex = null;
    }
  }

  function handleDrop(e: DragEvent, targetIndex: number) {
    e.preventDefault();
    if (draggedIndex === null || draggedIndex === targetIndex) {
      draggedIndex = null;
      dragOverIndex = null;
      return;
    }
    const updated = [...watchdogServices];
    const [movedItem] = updated.splice(draggedIndex, 1);
    updated.splice(targetIndex, 0, movedItem);
    saveWatchdogServices(updated);
    draggedIndex = null;
    dragOverIndex = null;
    uiStore.addToast(`Reordered watchdog: "${movedItem.label}" moved to position #${targetIndex + 1}`, 'info');
  }

  function handleDragEnd() {
    draggedIndex = null;
    dragOverIndex = null;
  }

  function moveWatchdogService(index: number, direction: -1 | 1) {
    const targetIndex = index + direction;
    if (targetIndex < 0 || targetIndex >= watchdogServices.length) return;
    const updated = [...watchdogServices];
    const [moved] = updated.splice(index, 1);
    updated.splice(targetIndex, 0, moved);
    saveWatchdogServices(updated);
  }

  function saveWatchdogServices(newList: ServiceDaemon[]) {
    watchdogServices = newList;
    try {
      localStorage.setItem('dashboard_watchdog_services', JSON.stringify(newList));
    } catch (e) {
      console.warn('Failed to persist watchdog services:', e);
    }
    fetchServicesWatchdog();
  }

  function togglePinService(name: string, defaultLabel?: string, active_state?: string) {
    const isPinned = watchdogServices.some(s => s.name === name);
    if (isPinned) {
      saveWatchdogServices(watchdogServices.filter(s => s.name !== name));
      uiStore.addToast(`Removed ${name} from Watchdog`, 'info');
    } else {
      const formattedLabel = defaultLabel || name.replace(/\.service$/, '').replace(/[-_]/g, ' ').replace(/\b\w/g, c => c.toUpperCase());
      const newService: ServiceDaemon = {
        name,
        label: formattedLabel,
        status: (active_state === 'active' ? 'active' : active_state === 'failed' ? 'failed' : 'unknown') as any,
        subState: active_state || 'checking'
      };
      saveWatchdogServices([newService, ...watchdogServices]);
      uiStore.addToast(`Pinned ${formattedLabel} to Watchdog`, 'success');
    }
  }

  function resetWatchdogDefaults() {
    saveWatchdogServices(DEFAULT_WATCHDOG_SERVICES);
    uiStore.addToast('Reset Watchdog to default core services', 'info');
  }

  function addPresetBundle(bundle: { name: string; label: string }[]) {
    const currentNames = new Set(watchdogServices.map(s => s.name));
    const toAdd: ServiceDaemon[] = [];
    for (const b of bundle) {
      if (!currentNames.has(b.name)) {
        toAdd.push({
          name: b.name,
          label: b.label,
          status: 'unknown',
          subState: 'checking'
        });
      }
    }
    if (toAdd.length > 0) {
      saveWatchdogServices([...watchdogServices, ...toAdd]);
      uiStore.addToast(`Added ${toAdd.length} services from preset`, 'success');
    } else {
      uiStore.addToast('All services in this preset are already pinned', 'info');
    }
  }

  async function loadAvailableUnitsForModal() {
    if (availableUnits.length > 0) return;
    loadingUnits = true;
    try {
      const units = await invoke<Array<any>>('list_all_units', { userMode: false });
      availableUnits = units
        .filter(u => u.name && u.name.endsWith('.service'))
        .map(u => ({
          name: u.name,
          description: u.description || '',
          active_state: u.active_state || 'unknown'
        }));
    } catch {
      availableUnits = [];
    } finally {
      loadingUnits = false;
    }
  }

  const filteredAvailableUnits = $derived.by(() => {
    const q = watchdogSearchQuery.trim().toLowerCase();
    if (!q) {
      return availableUnits.slice(0, 35);
    }
    return availableUnits.filter(u => 
      u.name.toLowerCase().includes(q) || (u.description && u.description.toLowerCase().includes(q))
    ).slice(0, 60);
  });

  let networkDetails = $state<any>(null);
  let gatewayPing = $state<string>('');
  let systemEvents = $state<any>(null);
  let systemEventsLoaded = $state(false);
  let systemEventsError = $state(false);
  let lastSystemUpdate = $state<string>('');
  let failedServicesCount = $state<number>(0);
  let failedServicesCountLoaded = $state(false);
  let recentLogStream = $state<Array<{ time: string; service: string; level: string; message: string }>>([]);
  let logsLoaded = $state(false);
  let logsError = $state(false);
  let systemStatsError = $state(false);
  let systemStatsLoaded = $state(false);
  let lastDashboardCheck = $state<Date | null>(null);
  /** Timestamp of the last SLOW tier fetch — the freshness of the data behind
   *  the attention items (logs, disk, temperature) */
  let lastSlowCheck = $state<Date | null>(null);
  /** True when the storage read failed — distinguishes "no data" from "error" */
  let diskUsageError = $state(false);
  /** True once the slow tier has answered for disks (success or failure) */
  let diskUsageLoaded = $state(false);
  let lastLogsCheck = $state<Date | null>(null);
  let lastServicesCheck = $state<Date | null>(null);
  let lastSecurityCheck = $state<Date | null>(null);

  // Service Action Execution State
  let serviceActionRunning = $state<string | null>(null);

  async function doServiceAction(serviceName: string, action: 'start' | 'stop' | 'restart') {
    serviceActionRunning = `${serviceName}-${action}`;
    try {
      await invoke('unit_action', { name: serviceName, action, userMode: false });
      const pastTense = action === 'start' ? 'started' : action === 'stop' ? 'stopped' : 'restarted';
      uiStore.addToast(`Service ${serviceName} ${pastTense} successfully`, 'success');
      await fetchServicesWatchdog();
    } catch (e) {
      uiStore.addToast(`Failed to ${action} ${serviceName}: ${e}`, 'error');
    } finally {
      serviceActionRunning = null;
    }
  }

  async function doAllServicesAction(action: 'start' | 'stop') {
    if (serviceActionRunning) return;

    const targets = displayServices.filter(svc =>
      action === 'start'
        ? svc.status !== 'active'
        : svc.status === 'active' && !isCriticalService(svc.name)
    );
    const skipped = action === 'stop'
      ? displayServices.filter(svc => svc.status === 'active' && isCriticalService(svc.name)).length
      : 0;

    if (targets.length === 0) {
      uiStore.addToast(`No services to ${action}`, 'info');
      return;
    }

    serviceActionRunning = 'bulk';
    const failures: string[] = [];
    try {
      for (const svc of targets) {
        try {
          await invoke('unit_action', { name: svc.name, action, userMode: false });
        } catch (e) {
          failures.push(`${svc.name}: ${e}`);
        }
      }

      const succeeded = targets.length - failures.length;
      const skippedNote = skipped > 0
        ? ` (${skipped} critical service${skipped === 1 ? '' : 's'} skipped)`
        : '';
      const verb = action === 'start' ? 'Started' : 'Stopped';

      if (failures.length === 0) {
        uiStore.addToast(`${verb} ${succeeded}/${targets.length} services${skippedNote}`, 'success');
      } else {
        const detail = failures.join('; ');
        uiStore.addToast(
          `${verb} ${succeeded}/${targets.length}; failed: ${detail}${skippedNote}`,
          'warning'
        );
      }

      await fetchServicesWatchdog();
    } finally {
      serviceActionRunning = null;
    }
  }

  function confirmAllServicesAction(action: 'start' | 'stop') {
    const targets = displayServices.filter(svc =>
      action === 'start'
        ? svc.status !== 'active'
        : svc.status === 'active' && !isCriticalService(svc.name)
    );
    if (targets.length === 0) {
      uiStore.addToast(action === 'stop' ? 'No running services to stop' : 'No services to start', 'info');
      return;
    }
    const message = action === 'stop'
      ? `Stop ${targets.length} running pinned service${targets.length === 1 ? '' : 's'}? Critical core services are skipped.`
      : `Start ${targets.length} pinned service${targets.length === 1 ? '' : 's'}?`;
    uiStore.confirm(
      action === 'stop' ? 'Stop All Services' : 'Start All Services',
      message,
      () => doAllServicesAction(action),
      action === 'stop'
    );
  }

  function confirmStopService(svc: ServiceDaemon) {
    if (isCriticalService(svc.name)) {
      uiStore.addToast(`Cannot stop core critical system service "${svc.name}"`, 'error');
      return;
    }
    uiStore.confirm(
      `Stop Service "${svc.label || svc.name}"?`,
      `Are you sure you want to stop "${svc.name}"? Active processes relying on this daemon will terminate immediately.`,
      () => doServiceAction(svc.name, 'stop'),
      true
    );
  }

  function confirmRestartService(svc: ServiceDaemon) {
    uiStore.confirm(
      `Restart Service "${svc.label || svc.name}"?`,
      `Are you sure you want to restart "${svc.name}"? Connections or sessions handled by this service may reset.`,
      () => doServiceAction(svc.name, 'restart'),
      false
    );
  }

  function confirmRestartFromLog(serviceName: string) {
    const unit = serviceName.endsWith('.service') ? serviceName : `${serviceName}.service`;
    uiStore.confirm(
      `Restart Service "${unit}"?`,
      `Are you sure you want to restart "${unit}"?`,
      () => doServiceAction(unit, 'restart'),
      false
    );
  }

  function confirmUnpinService(serviceName: string) {
    uiStore.confirm(
      `Unpin "${serviceName}"?`,
      `Remove "${serviceName}" from your Dashboard watchdog services grid? You can re-pin it anytime using the "+" button.`,
      () => togglePinService(serviceName),
      false
    );
  }

  function isCriticalService(name: string): boolean {
    const clean = name.replace(/\.service$/, '').toLowerCase();
    return ['dbus', 'dbus-broker', 'polkit', 'systemd-journald', 'systemd-logind', 'systemd-udevd', 'init'].includes(clean);
  }

  async function copyToClipboard(text: string, label = 'Copied to clipboard') {
    try {
      await navigator.clipboard.writeText(text);
      uiStore.addToast(label, 'info');
    } catch (e) {
      uiStore.addToast(`Could not copy to the clipboard: ${e}`, 'error');
    }
  }

  async function searchWeb(query: string) {
    if (!query.trim()) return;
    const url = `https://www.google.com/search?q=${encodeURIComponent(query.trim())}`;
    try {
      await openUrl(url);
      uiStore.addToast('Opening web search in default browser...', 'info');
    } catch {
      try {
        window.open(url, '_blank');
      } catch (e) {
        uiStore.addToast(`Failed to open web browser: ${e}`, 'error');
      }
    }
  }

  // ── Context menus ─────────────────────────────────────────────────────────
  // All five use the shared ContextMenu component: it owns positioning, boundary
  // clamping, focus, keyboard navigation and dismissal. Only the row-specific
  // data and actions live here.

  type MenuBadge = {
    text: string;
    variant: 'success' | 'info' | 'warning' | 'error' | 'muted';
  };

  /**
   * Where a menu should open. A context-menu event carries the pointer
   * position; a kebab activated from the keyboard emits a click with no
   * coordinates, so anchor that one to the button.
   */
  function menuPoint(e: MouseEvent): { x: number; y: number } {
    const fromKeyboard = e.type === 'click' && e.clientX === 0 && e.clientY === 0;
    const rect = fromKeyboard
      ? (e.currentTarget as HTMLElement | null)?.getBoundingClientRect()
      : null;
    return rect
      ? { x: rect.left, y: rect.bottom + 4 }
      : { x: e.clientX, y: e.clientY };
  }

  /**
   * Only one menu may be open at a time. Rows stop the click/contextmenu event
   * from reaching the window, so the shared menus cannot close each other
   * through their outside-click listener; do it explicitly.
   */
  function closeContextMenus() {
    serviceContextMenu.open = false;
    logContextMenu.open = false;
    processContextMenu.open = false;
    storageContextMenu.open = false;
    footprintContextMenu.open = false;
  }

  // 1. Service Watchdog
  let serviceContextMenu = $state<{
    open: boolean;
    x: number;
    y: number;
    svc: ServiceDaemon | null;
  }>({ open: false, x: 0, y: 0, svc: null });

  function handleServiceContextMenu(e: MouseEvent, svc: ServiceDaemon) {
    e.preventDefault();
    e.stopPropagation();
    closeContextMenus();
    serviceContextMenu = { ...menuPoint(e), open: true, svc };
  }

  const serviceMenuBadges = $derived.by<MenuBadge[]>(() => {
    const svc = serviceContextMenu.svc;
    if (!svc) return [];
    const badges: MenuBadge[] = [];
    if (isCriticalService(svc.name)) badges.push({ text: 'Core', variant: 'error' });
    badges.push({
      text: svc.status,
      variant: svc.status === 'active' ? 'success' : svc.status === 'failed' ? 'error' : 'muted',
    });
    return badges;
  });

  const serviceMenuItems = $derived.by<ContextMenuItem[]>(() => {
    const svc = serviceContextMenu.svc;
    if (!svc) return [];
    const busy = !!serviceActionRunning;
    const critical = isCriticalService(svc.name);
    return [
      {
        label: 'Restart Service',
        icon: RotateCcw,
        color: 'var(--color-warning)',
        disabled: busy,
        action: () => confirmRestartService(svc),
      },
      svc.status === 'active'
        ? {
            label: critical ? 'Stop Service (Locked)' : 'Stop Service',
            icon: Square,
            color: 'var(--color-error)',
            danger: true,
            disabled: critical || busy,
            action: () => confirmStopService(svc),
          }
        : {
            label: 'Start Service',
            icon: Play,
            color: 'var(--color-success)',
            disabled: busy,
            action: () => doServiceAction(svc.name, 'start'),
          },
      { label: '', divider: true },
      {
        label: 'Inspect in Service Manager',
        icon: ArrowUpRight,
        color: 'var(--color-accent)',
        action: () => {
          uiStore.serviceFilter = 'all';
          uiStore.serviceSearchQuery = svc.name.replace(/\.service$/, '');
          uiStore.navigateTo('service-manager');
        },
      },
      {
        label: 'View Logs in Journal',
        icon: FileText,
        color: 'var(--color-accent)',
        action: () => {
          uiStore.preAppliedJournalPriority = 'all';
          uiStore.preAppliedJournalSearch = svc.name;
          uiStore.navigateTo('journal-logs', 'journal');
        },
      },
      {
        label: 'Copy Unit Name / CLI Command',
        icon: Copy,
        action: () =>
          copyToClipboard(`systemctl status ${svc.name}`, 'Copied systemctl status command'),
      },
      { label: '', divider: true },
      {
        label: 'Unpin from Dashboard',
        icon: Trash2,
        danger: true,
        action: () => confirmUnpinService(svc.name),
      },
    ];
  });

  // 2. Journal line
  let logContextMenu = $state<{
    open: boolean;
    x: number;
    y: number;
    log: DashboardLogEntry | null;
  }>({ open: false, x: 0, y: 0, log: null });

  function handleLogContextMenu(e: MouseEvent, log: DashboardLogEntry) {
    e.preventDefault();
    e.stopPropagation();
    closeContextMenus();
    logContextMenu = { ...menuPoint(e), open: true, log };
  }

  const logMenuBadge = $derived.by<MenuBadge | undefined>(() => {
    const level = logContextMenu.log?.level;
    if (!level) return undefined;
    return {
      text: level,
      variant: level === 'Err' || level === 'Crit' ? 'error' : level === 'Warn' ? 'warning' : 'info',
    };
  });

  const logMenuItems = $derived.by<ContextMenuItem[]>(() => {
    const log = logContextMenu.log;
    if (!log) return [];
    const items: ContextMenuItem[] = [
      {
        label: `Filter Journal by '${log.service}'`,
        icon: FileText,
        color: 'var(--color-accent)',
        action: () => {
          uiStore.preAppliedJournalPriority = 'all';
          uiStore.preAppliedJournalSearch = log.service;
          uiStore.navigateTo('journal-logs', 'journal');
        },
      },
      {
        label: 'Copy Log Message',
        icon: Copy,
        action: () => copyToClipboard(log.message, 'Copied log message'),
      },
      {
        label: 'Copy Full Log Entry',
        icon: Copy,
        action: () =>
          copyToClipboard(
            `[${log.time}] [${log.service}] [${log.level}] ${log.message}`,
            'Copied full log line'
          ),
      },
    ];

    if (log.service && log.service !== 'kernel' && log.service !== 'system') {
      items.push(
        { label: '', divider: true },
        {
          label: `Inspect '${log.service}' in Service Manager`,
          icon: ArrowUpRight,
          color: 'var(--color-accent)',
          action: () => {
            uiStore.serviceFilter = 'all';
            uiStore.serviceSearchQuery = log.service.replace(/\.service$/, '');
            uiStore.navigateTo('service-manager');
          },
        },
        {
          label: `Restart '${log.service}'`,
          icon: RotateCcw,
          color: 'var(--color-warning)',
          action: () => confirmRestartFromLog(log.service),
        }
      );
    }

    items.push(
      { label: '', divider: true },
      {
        label: 'Search Error on Web',
        icon: Globe,
        color: 'var(--color-text-secondary)',
        action: () => searchWeb(`${log.service} ${log.message}`.trim()),
      }
    );
    return items;
  });

  // 3. Top process
  let processContextMenu = $state<{
    open: boolean;
    x: number;
    y: number;
    proc: ProcessItem | null;
  }>({ open: false, x: 0, y: 0, proc: null });

  function handleProcessContextMenu(e: MouseEvent, proc: ProcessItem) {
    e.preventDefault();
    e.stopPropagation();
    closeContextMenus();
    processContextMenu = { ...menuPoint(e), open: true, proc };
  }

  const processMenuBadges = $derived.by<MenuBadge[]>(() => {
    const proc = processContextMenu.proc;
    return proc
      ? [
          { text: `PID ${proc.pid}`, variant: 'info' },
          { text: proc.user, variant: 'muted' },
        ]
      : [];
  });

  const processMenuSubtitle = $derived.by(() => {
    const proc = processContextMenu.proc;
    if (!proc) return '';
    const ram = (proc.mem_percent ?? proc.memory_percent ?? 0).toFixed(1);
    return `${(proc.cpu_percent || 0).toFixed(1)}% CPU · ${ram}% RAM`;
  });

  const processMenuItems = $derived.by<ContextMenuItem[]>(() => {
    const proc = processContextMenu.proc;
    if (!proc) return [];
    return [
      {
        label: 'Inspect in System Monitor',
        icon: ArrowUpRight,
        color: 'var(--color-accent)',
        action: () => {
          uiStore.processSearchQuery = proc.name;
          uiStore.navigateTo('system-monitor', 'processes');
        },
      },
      {
        label: 'View Logs in Journal',
        icon: FileText,
        color: 'var(--color-accent)',
        action: () => {
          uiStore.preAppliedJournalPriority = 'all';
          uiStore.preAppliedJournalSearch = proc.name;
          uiStore.navigateTo('journal-logs', 'journal');
          uiStore.addToast(`Jumped to Journal logs for ${proc.name}`, 'info');
        },
      },
      {
        label: 'Search Process on Web',
        icon: Globe,
        color: 'var(--color-text-secondary)',
        action: () => searchWeb(`${proc.name} linux process`),
      },
      { label: '', divider: true },
      {
        label: `Copy PID (${proc.pid})`,
        icon: Copy,
        action: () => copyToClipboard(proc.pid.toString(), `Copied PID ${proc.pid}`),
      },
      {
        label: 'Copy Command Line',
        icon: Terminal,
        action: () => copyToClipboard(proc.cmdline || proc.name, 'Copied command line'),
      },
      {
        label: `Copy \`ps -fp ${proc.pid}\``,
        icon: Copy,
        action: () => copyToClipboard(`ps -fp ${proc.pid}`, 'Copied CLI inspection command'),
      },
      { label: '', divider: true },
      {
        label: 'Terminate (SIGTERM)',
        icon: Square,
        danger: true,
        action: () => confirmKillProcess(proc, 15),
      },
      {
        label: 'Force Kill (SIGKILL)',
        icon: Flame,
        danger: true,
        action: () => confirmKillProcess(proc, 9),
      },
    ];
  });

  function confirmKillProcess(proc: ProcessItem, signal: number = 15) {
    if (proc.pid <= 100) {
      uiStore.addToast(`Cannot terminate system PID ${proc.pid} (protected process).`, 'error');
      return;
    }
    if (proc.owned === false) {
      uiStore.addToast(
        `PID ${proc.pid} belongs to ${proc.user}; administrator rights are required to signal it.`,
        'error'
      );
      return;
    }
    const isForce = signal === 9;
    const signalName = isForce ? 'SIGKILL (Force Kill)' : 'SIGTERM (Safe Terminate)';
    uiStore.confirm(
      `${isForce ? 'Force Kill' : 'Terminate'} Process "${proc.name}" (PID ${proc.pid})?`,
      `Are you sure you want to send ${signalName} to process "${proc.name}" (PID ${proc.pid}, user: ${proc.user})? Unsaved progress in this process will be terminated.`,
      async () => {
        try {
          const res = await invoke<string>('kill_process', { pid: proc.pid, signal });
          uiStore.addToast(res || `Process ${proc.name} (PID ${proc.pid}) terminated`, 'success');
          await fetchFastData();
        } catch (e) {
          uiStore.addToast(`Failed to terminate process: ${e}`, 'error');
        }
      },
      isForce
    );
  }

  // 4. Storage & disks
  let storageContextMenu = $state<{
    open: boolean;
    x: number;
    y: number;
    item: StorageContextItem | null;
  }>({ open: false, x: 0, y: 0, item: null });

  function handleStorageContextMenu(e: MouseEvent, item: StorageContextItem) {
    e.preventDefault();
    e.stopPropagation();
    closeContextMenus();
    storageContextMenu = { ...menuPoint(e), open: true, item };
  }

  const storageMenuBadge = $derived.by<MenuBadge | undefined>(() => {
    const fsType = storageContextMenu.item?.fs_type;
    return fsType ? { text: fsType.toUpperCase(), variant: 'info' } : undefined;
  });

  const storageMenuSubtitle = $derived.by(() => {
    const item = storageContextMenu.item;
    if (!item) return '';
    const pct = item.total_gb > 0 ? ((item.used_gb / item.total_gb) * 100).toFixed(1) : '0.0';
    return `${formatStorageBytes(item.used_gb)} used of ${formatStorageBytes(item.total_gb)} (${pct}%)`;
  });

  const storageMenuItems = $derived.by<ContextMenuItem[]>(() => {
    const item = storageContextMenu.item;
    if (!item) return [];
    const mount = item.mount;
    const items: ContextMenuItem[] = [
      {
        label: 'Inspect Storage Path Breakdown',
        icon: Search,
        color: 'var(--color-accent)',
        action: () =>
          openStoragePathModal(
            mount || item.device,
            item.device,
            item.used_gb,
            item.total_gb,
            item.fs_type
          ),
      },
      { label: '', divider: true },
      {
        label: `Copy Device Node (${item.device})`,
        icon: Copy,
        action: () => copyToClipboard(item.device, `Copied device node ${item.device}`),
      },
    ];

    if (mount) {
      items.push({
        label: `Copy Mount Point (${mount})`,
        icon: Folder,
        action: () => copyToClipboard(mount, `Copied mount point ${mount}`),
      });
    }

    const cmd = mount ? `df -h ${mount}` : `lsblk -f ${item.device}`;
    items.push({
      label: `Copy \`${cmd}\``,
      icon: Terminal,
      action: () => copyToClipboard(cmd, `Copied command ${cmd}`),
    });
    return items;
  });

  // 5. App & disk footprint
  let footprintContextMenu = $state<{
    open: boolean;
    x: number;
    y: number;
    item: FootprintContextItem | null;
  }>({ open: false, x: 0, y: 0, item: null });

  function handleFootprintContextMenu(e: MouseEvent, item: FootprintContextItem) {
    e.preventDefault();
    e.stopPropagation();
    closeContextMenus();
    footprintContextMenu = { ...menuPoint(e), open: true, item };
  }

  const footprintMenuBadge = $derived.by<MenuBadge | undefined>(() =>
    footprintContextMenu.item
      ? { text: footprintContextMenu.item.size, variant: 'info' }
      : undefined
  );

  const footprintMenuItems = $derived.by<ContextMenuItem[]>(() => {
    const item = footprintContextMenu.item;
    if (!item) return [];
    if (item.type === 'flatpak') {
      return [
        {
          label: 'Open Flatpak Apps in App Manager',
          icon: Package,
          color: 'var(--color-accent)',
          action: () => uiStore.navigateTo('app-manager', 'Flatpak'),
        },
        {
          label: 'Scan for Unused / Duplicate Flatpaks',
          icon: Zap,
          color: 'var(--color-warning)',
          action: () => uiStore.navigateTo('app-manager', 'Duplicates'),
        },
        {
          label: 'Copy `flatpak list` Command',
          icon: Terminal,
          action: () =>
            copyToClipboard(
              'flatpak list --app --columns=name,size,application',
              'Copied flatpak list command'
            ),
        },
      ];
    }
    return [
      {
        label: 'Open Native RPM Packages',
        icon: Package,
        color: 'var(--color-warning)',
        action: () => uiStore.navigateTo('app-manager', 'RPM'),
      },
      {
        label: 'Manage DNF / RPM Repositories',
        icon: Database,
        color: 'var(--color-accent)',
        action: () => uiStore.navigateTo('repo-manager'),
      },
      {
        label: 'Copy Largest RPMs Query Command',
        icon: Terminal,
        action: () =>
          copyToClipboard(
            'rpm -qa --qf "%{SIZE} %{NAME}\\n" | sort -rn | head -20',
            'Copied RPM size query command'
          ),
      },
    ];
  });

  let cpuHistory = $state<number[]>([]);
  let ramHistory = $state<number[]>([]);
  /** How many samples the metric sparklines keep */
  const SPARK_POINTS = 30;

  let cpuTemp = $state<string>('');
  let cpuTempAvailable = $state(false);
  let currentRxRate = $state<string>('0.0 KB/s');
  let currentTxRate = $state<string>('0.0 KB/s');
  let prevTrafficTime = $state(0);
  let prevTotalRx = $state(0);
  let prevTotalTx = $state(0);
  let trafficAvailable = $state(false);
  let trafficPolls = $state(0);

  function formatNetRate(bytesPerSec: number): string {
    if (!bytesPerSec || bytesPerSec <= 0) return '0.0 KB/s';
    if (bytesPerSec < 1024) return `${bytesPerSec.toFixed(0)} B/s`;
    if (bytesPerSec < 1024 * 1024) return `${(bytesPerSec / 1024).toFixed(1)} KB/s`;
    return `${(bytesPerSec / (1024 * 1024)).toFixed(1)} MB/s`;
  }

  let cpuTempNumeric = $derived.by(() => {
    if (cpuTemp) {
      const match = cpuTemp.match(/(\d+(\.\d+)?)/);
      if (match) {
        const val = parseFloat(match[1]);
        if (!isNaN(val)) return val;
      }
    }
    return null;
  });

  let securityReport = $state<any>(null);
  let loadingSecurity = $state(false);
  let securityError = $state(false);
  let mutedIds = $state<string[]>([]);

  $effect(() => {
    try {
      const raw = localStorage.getItem('security_muted_findings');
      if (raw) mutedIds = JSON.parse(raw);
    } catch {}
  });

  let effectiveDashboardScore = $derived.by(() => {
    if (!securityReport) return null;
    if (!mutedIds || mutedIds.length === 0) return securityReport.score;
    const activeFindings = securityReport.findings.filter((f: any) => !mutedIds.includes(f.id));
    if (activeFindings.length === 0) return 100;
    const hasUnmutedCritical = activeFindings.some((f: any) => f.severity === 'Critical' && !f.is_resolved);
    let totalCur = 0;
    let totalMax = 0;
    for (const cs of securityReport.category_scores) {
      const catFindings = activeFindings.filter((f: any) => f.category === cs.category);
      const catPassed = catFindings.filter((f: any) => f.is_resolved).length;
      if (catFindings.length > 0) {
        const catPct = Math.round((catPassed / catFindings.length) * 100);
        totalCur += (catPct * cs.max_score) / 100;
        totalMax += cs.max_score;
      }
    }
    const rawScore = totalMax > 0 ? Math.round((totalCur / totalMax) * 100) : 100;
    return hasUnmutedCritical ? Math.min(rawScore, 60) : rawScore;
  });

  async function fetchSecurityReport(forceRefresh: boolean | MouseEvent = false) {
    loadingSecurity = true;
    securityError = false;
    const shouldForce = typeof forceRefresh === 'boolean' ? forceRefresh : false;
    try {
      securityReport = await invoke('security_run_audit', { forceRefresh: shouldForce });
      lastSecurityCheck = new Date();
    } catch (e) {
      securityError = true;
      console.error("Error fetching security report:", e);
    } finally {
      loadingSecurity = false;
    }
  }

  async function fetchSystemEvents() {
    try {
      systemEvents = await invoke('get_system_events');
      systemEventsLoaded = true;
      systemEventsError = false;
    } catch (e) {
      systemEventsError = true;
      console.error("Error fetching system events:", e);
    } finally {
      systemEventsLoaded = true;
    }
  }

  async function fetchNetworkDetails() {
    try {
      networkDetails = await invoke('get_network_details');
      updateGatewayPing();
    } catch (e) {
      console.error("Error fetching network details:", e);
    }
  }

  async function updateGatewayPing() {
    if (networkDetails && networkDetails.gateway) {
      invoke<string>('ping_gateway', { ip: networkDetails.gateway })
        .then(latency => {
          gatewayPing = latency;
        })
        .catch(() => {
          gatewayPing = 'timeout';
        });
    }
  }

  async function fetchRecentLogs() {
    logsError = false;
    try {
      // The backend returns a page object with compact, pre-parsed entries
      // (newest first). The card only shows the 5 newest warnings/errors,
      // so there is no point pulling a larger set.
      const page = await invoke<any>('get_journal_logs', { priority: 4, maxEntries: 20 });
      const entries: any[] = Array.isArray(page) ? page : (page?.entries ?? []);
      if (entries.length > 0) {
        recentLogStream = entries.slice(0, 20).map(obj => {
          const ts = obj.__REALTIME_TIMESTAMP
            ? new Date(parseInt(obj.__REALTIME_TIMESTAMP) / 1000).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit', second: '2-digit' })
            : '—';
          const svc = obj.SYSLOG_IDENTIFIER || obj._COMM || obj._SYSTEMD_UNIT || 'systemd';
          const prio = Number(obj.PRIORITY ?? 6);
          const level = Number.isNaN(prio) ? 'Info' : prio <= 3 ? 'Err' : prio === 4 ? 'Warn' : 'Info';
          return { time: ts, service: svc, level, message: obj.MESSAGE || '' };
        });
      } else {
        recentLogStream = [];
      }
    } catch {
      recentLogStream = [];
      logsError = true;
    } finally {
      logsLoaded = true;
      lastLogsCheck = new Date();
    }
  }

  let selectedStorageDetail = $state<{
    title: string;
    device: string;
    mount?: string;
    fs_type?: string;
    total_gb: number;
    used_gb: number;
    free_gb: number;
    percent: number;
  } | null>(null);

  function openStoragePathModal(
    mount: string,
    device: string,
    used_gb: number,
    total_gb: number,
    fs_type?: string
  ) {
    const free = Math.max(0, total_gb - used_gb);
    selectedStorageDetail = {
      title: `Storage Path — ${mount}`,
      device,
      mount,
      fs_type,
      total_gb,
      used_gb,
      free_gb: free,
      percent: (used_gb / (total_gb || 1)) * 100
    };
  }

  async function fetchServicesWatchdog() {
    try {
      const names = watchdogServices.map(s => s.name);
      const statuses = await invoke<Array<{ name: string; active_state: string; sub_state: string }>>(
        'get_services_status',
        { names, userMode: false }
      );
      if (Array.isArray(statuses) && statuses.length > 0) {
        watchdogServices = watchdogServices.map(svc => {
          const match = statuses.find(s => s.name === svc.name || s.name === svc.name.replace('.service', ''));
          if (match) {
            return {
              ...svc,
              status: match.active_state === 'active' ? 'active' : match.active_state === 'failed' ? 'failed' : match.active_state === 'inactive' ? 'inactive' : 'unknown',
              subState: match.sub_state || match.active_state
            };
          }
          return svc;
        });
      }
      servicesLoaded = true;
      servicesError = false;
      lastServicesCheck = new Date();
    } catch (e) {
      servicesError = true;
      watchdogServices = watchdogServices.map(svc => ({ ...svc, status: 'unknown', subState: 'unavailable' }));
      servicesLoaded = true;
      lastServicesCheck = new Date();
      console.warn("Could not fetch units watchdog:", e);
    }
  }

  async function fetchTopProcesses() {
    try {
      const procList = await invoke<ProcessItem[]>('get_process_list');
      topProcesses = Array.isArray(procList) ? procList
        .filter(p => p.name && p.name !== 'systemd' && p.pid !== 1)
        .sort((a, b) => (b.cpu_percent || 0) - (a.cpu_percent || 0))
        .slice(0, 5) : [];
      processesLoaded = true;
      processesError = false;
    } catch (e) {
      processesError = true;
      topProcesses = [];
      console.warn("Could not fetch top processes:", e);
    }
  }

  /**
   * Fast tier — cheap, high-frequency telemetry that drives the metric tiles.
   * Runs every 2 s: two cheap reads only.
   */
  async function fetchFastData() {
    if (fastFetching) return;
    fastFetching = true;
    try {
      const [stats, traffic] = await Promise.all([
        invoke('get_system_stats'),
        invoke<Array<{ interface: string; rx_bytes: number; tx_bytes: number }>>('get_network_traffic').catch(() => [])
      ]);

      systemStats = stats;
      systemStatsError = false;
      systemStatsLoaded = true;
      lastDashboardCheck = new Date();

      // Calculate real live network throughput
      trafficAvailable = Array.isArray(traffic) && traffic.length > 0;
      if (trafficAvailable) {
        trafficPolls += 1;
        const now = Date.now();
        let totalRx = 0;
        let totalTx = 0;
        for (const item of traffic) {
          if (item.interface !== 'lo' && !item.interface.startsWith('vir') && !item.interface.startsWith('docker')) {
            totalRx += item.rx_bytes;
            totalTx += item.tx_bytes;
          }
        }

        if (prevTrafficTime > 0 && now > prevTrafficTime) {
          const dt = (now - prevTrafficTime) / 1000;
          const rxRate = Math.max(0, (totalRx - prevTotalRx) / dt);
          const txRate = Math.max(0, (totalTx - prevTotalTx) / dt);

          currentRxRate = formatNetRate(rxRate);
          currentTxRate = formatNetRate(txRate);
        }
        prevTrafficTime = now;
        prevTotalRx = totalRx;
        prevTotalTx = totalTx;
      }

      // Update sparkline histories (rolling window — slice(-(N-1)) keeps the
      // last N points; slice(1) would pin the array at a single element and
      // the sparkline would never draw)
      if (systemStats) {
        cpuHistory = [...cpuHistory.slice(-(SPARK_POINTS - 1)), Math.round(systemStats.cpu_percent || 0)];
        ramHistory = [...ramHistory.slice(-(SPARK_POINTS - 1)), Math.round(systemStats.ram_percent || 0)];
      }
    } catch (e) {
      systemStatsError = true;
      systemStatsLoaded = true;
      trafficAvailable = false;
      console.error("Dashboard fetch error:", e);
    } finally {
      fastFetching = false;
    }
  }

  /**
   * Slow tier — expensive data (journal, services, processes, disks).
   * Runs every 10 s so we are not re-running journalctl every 2 seconds.
   */
  async function fetchSlowData() {
    if (slowFetching) return;
    slowFetching = true;
    try {
      await Promise.all([
        fetchRecentLogs(),
        fetchServicesWatchdog(),
        fetchTopProcesses(),
      ]);
      try {
        // Each read is isolated: one failing command (e.g. df) must not discard
        // the rest of the slow tier.
        const [os, disks, ifaces, lastUpdate, failedSvc, temp] = await Promise.all([
          invoke('get_os_info').catch(() => null),
          invoke('get_disk_usage').catch(() => null),
          invoke<any[]>('get_network_interfaces').catch(() => null),
          invoke<string>('get_last_system_update').catch(() => ''),
          invoke<number>('get_failed_services_count').then(count => {
            failedServicesCountLoaded = true;
            return count;
          }).catch(() => {
            failedServicesCountLoaded = false;
            return 0;
          }),
          invoke<number | null>('get_cpu_temperature').catch(() => null)
        ]);

        if (os) osInfo = os;
        if (ifaces) networkInterfaces = ifaces;
        if (lastUpdate) lastSystemUpdate = lastUpdate;
        failedServicesCount = failedSvc;

        if (disks) {
          diskUsage = disks as any[];
          diskUsageError = false;
        } else {
          diskUsageError = true;
        }
        diskUsageLoaded = true;

        // Names of the failed units — lets the attention card link straight to
        // the journal entries of the unit that broke.
        invoke<string[]>('get_failed_services')
          .then(units => { failedServiceUnits = units || []; })
          .catch(() => { failedServiceUnits = []; });

        if (temp !== null && temp !== undefined && !isNaN(temp)) {
          cpuTemp = `${Math.round(temp)}°C`;
          cpuTempAvailable = true;
        } else {
          cpuTemp = '';
          cpuTempAvailable = false;
        }

        lastSlowCheck = new Date();

        await Promise.all([fetchNetworkDetails(), fetchSystemEvents()]);
      } catch (e) {
        console.error("Dashboard slow fetch error:", e);
      }
    } finally {
      slowFetching = false;
    }
  }

  /** Manual refresh — both tiers. */
  async function fetchData() {
    if (refreshing) return;
    refreshing = true;
    try {
      await Promise.all([fetchFastData(), fetchSlowData()]);
    } finally {
      refreshing = false;
    }
  }

  async function fetchAppFootprint() {
    try {
      const apps = await invoke<Array<{ source: string; package_id: string | null }>>('list_desktop_apps');
      const packageIds = {
        Flatpak: [...new Set(apps.filter(app => app.source === 'Flatpak' && app.package_id).map(app => app.package_id!))],
        RPM: [...new Set(apps.filter(app => app.source === 'RPM' && app.package_id).map(app => app.package_id!))]
      };
      const summaries = await Promise.all((['Flatpak', 'RPM'] as const).map(async source => {
        const items = packageIds[source].map(packageId => ({ package_id: packageId, source }));
        // One batched metadata call per source instead of one IPC call (and
        // one rpm/flatpak spawn) per application.
        const metas = items.length > 0
          ? await invoke<Array<{ size_bytes: number }>>('get_app_metas', { items }).catch(() => [])
          : [];
        return [source, {
          count: packageIds[source].length,
          sizeBytes: metas.reduce((total, meta) => total + (meta?.size_bytes ?? 0), 0)
        }] as const;
      }));
      appFootprint = Object.fromEntries(summaries) as typeof appFootprint;
      appFootprintError = false;
    } catch (error) {
      appFootprintError = true;
      console.warn('Could not fetch application footprint:', error);
    }
  }

  // ── Refresh tiers ─────────────────────────────────────────────────────────
  // Fast tier: cheap telemetry (CPU / RAM / network) — every 2 s
  // Slow tier: expensive reads (journal, services, processes, disks) — every 10 s
  let pollInterval: any = null;
  let slowInterval: any = null;
  /** When false the dashboard freezes on the last known values */
  let liveUpdates = $state(true);
  /** True while a manual refresh is in flight */
  let refreshing = $state(false);
  /** In-flight guards: a faster tick must not stack another IPC round */
  let fastFetching = false;
  let slowFetching = false;

  function stopPolling() {
    if (pollInterval) {
      clearInterval(pollInterval);
      pollInterval = null;
    }
    if (slowInterval) {
      clearInterval(slowInterval);
      slowInterval = null;
    }
  }

  function startPolling() {
    if (pollInterval || slowInterval || uiStore.isThrottled || !liveUpdates) return;
    pollInterval = setInterval(fetchFastData, 2000);
    slowInterval = setInterval(fetchSlowData, 10000);
  }

  function toggleLiveUpdates() {
    liveUpdates = !liveUpdates;
    if (liveUpdates) {
      // catch up immediately instead of waiting for the next tick
      fetchFastData();
      fetchSlowData();
    }
  }

  $effect(() => {
    if (uiStore.isThrottled || !liveUpdates) {
      stopPolling();
    } else {
      startPolling();
    }
  });

  // The poll must not outlive the page
  onDestroy(() => stopPolling());

  onMount(() => {
    fetchData();
    fetchAppFootprint();
    // Stagger heavy security audit after initial telemetry renders
    setTimeout(() => {
      fetchSecurityReport();
    }, 250);
    startPolling();
  });

    // ── REDESIGNED DASHBOARD DERIVED STATES ──
  let detailsCollapsed = $state(true);
  let detailsSectionRef = $state<HTMLDivElement | null>(null);
  let storageSpotlight = $state(false);

  /**
   * The Disk tile measures space usage, so it drills into the storage
   * breakdown on this page — all mounts with their capacity bars — instead of
   * leaving the user on a hardware inventory where nothing is expanded.
   */
  function openStorageOverview() {
    detailsCollapsed = false;
    storageSpotlight = true;
    // The details card may still be hidden by the attention modal that is
    // closing at the same time, so scroll once that has settled.
    setTimeout(() => {
      detailsSectionRef?.scrollIntoView({ behavior: 'smooth', block: 'start' });
      // Move focus with the view, otherwise keyboard and screen-reader users
      // stay on the tile with no idea what just opened below it.
      detailsSectionRef
        ?.querySelector<HTMLElement>('.card-title-header')
        ?.focus({ preventScroll: true });
    }, 160);
    setTimeout(() => (storageSpotlight = false), 1900);
  }

  // Header subtitle uses values from the live system response.
  let headerSubtitle = $derived.by(() => {
    // Which machine am I on? — the single most useful fact at a glance
    let host = '';
    if (osInfo?.hostname) {
      host = osInfo.hostname.trim();
    }

    let distro = osInfo ? 'System' : 'System details';
    if (osInfo) {
      const cleanName = (osInfo.name || 'Fedora').replace(/Linux/i, '').replace(/\([^)]*\)/g, '').trim();
      const ver = (osInfo.os_version || '').trim();
      if (ver && !cleanName.includes(ver)) {
        distro = `${cleanName} ${ver}`.trim();
      } else {
        distro = cleanName || 'Fedora';
      }
    }

    let kernel = '';
    if (osInfo?.kernel_version) {
      const kMatch = osInfo.kernel_version.match(/^(\d+\.\d+(\.\d+)?)/);
      kernel = `Kernel ${kMatch ? kMatch[1] : osInfo.kernel_version.split('-')[0]}`;
    }

    let uptime = '';
    if (systemStats?.uptime_seconds !== undefined && systemStats?.uptime_seconds !== null) {
      const sec = systemStats.uptime_seconds;
      if (sec >= 3600) {
        uptime = `up ${(sec / 3600).toFixed(1)} h`;
      } else {
        uptime = `up ${Math.floor(sec / 60)} m`;
      }
    }

    if (!osInfo && !systemStats) return systemStatsError ? 'System details unavailable' : 'System details loading…';
    return [host, distro, kernel, uptime].filter(Boolean).join(' · ');
  });

  /** Full system facts live in the tooltip so the header stays on one line. */
  let headerSubtitleTooltip = $derived.by(() => {
    const parts = [headerSubtitle];
    if (lastSystemUpdate) parts.push(`Last package sync: ${formatShortDate(lastSystemUpdate)}`);
    if (osInfo?.kernel_version) parts.push(osInfo.kernel_version);
    return parts.join('\n');
  });

  // Root disk partition (matches DiskMount: { mount, device, fs_type, total_gb, used_gb, free_gb, percent })
  let rootDisk = $derived.by(() => {
    if (!diskUsage || diskUsage.length === 0) return null;
    return diskUsage.find((d: any) => d.mount === '/') || null;
  });

  // 2. Computed Needs Attention List:
  // - security score < 80 (< 50 critical, 50-79 warning)
  // - critical log errors > 0 (critical)
  // - CPU temp > 80°C (> 85 critical, 81-85 warning)
  // - failed services (critical)
  // - disk > 85% (> 92% critical, 86-92% warning)
  /**
   * Open the Journal Logs pre-filtered for a specific problem.
   * The Journal Viewer consumes these as one-shot deep links.
   */
  function openLogsFor(filter: {
    search?: string;
    unit?: string;
    priority?: string;
    boot?: boolean;
  }) {
    uiStore.preAppliedJournalSearch = filter.search ?? '';
    uiStore.preAppliedJournalUnit = filter.unit ?? '';
    uiStore.preAppliedJournalPriority = filter.priority ?? 'all';
    uiStore.preAppliedJournalBoot = !!filter.boot;
    uiStore.navigateTo('journal-logs', 'journal');
  }

  /** Names of the systemd units currently in a failed state (for exact log filters) */
  let failedServiceUnits = $state<string[]>([]);

  let needsAttentionList = $derived.by<NeedsAttentionItem[]>(() => {    const items: NeedsAttentionItem[] = [];

    // Security score
    if (securityReport && effectiveDashboardScore < 80) {
      const isCrit = effectiveDashboardScore < 50;
      items.push({
        id: 'security-score',
        severity: isCrit ? 'critical' : 'warning',
        label: 'Security Posture Audit',
        value: `${effectiveDashboardScore}/100 score (${isCrit ? 'Critical Risk' : 'Warnings Detected'})`,
        checkedAt: formatCheckedAt(lastSecurityCheck),
        actionLabel: 'Review findings',
        guidance: isCrit
          ? 'Open the critical findings in Security Auditor and apply their recommended fixes.'
          : 'Open the flagged findings in Security Auditor and resolve the warnings you can.',
        action: () => {
          uiStore.securitySeverityFilter = isCrit ? 'Critical' : 'Warning';
          uiStore.navigateTo('security-auditor');
        }
      });
    }

    // Critical log errors
    const critLogs = recentLogStream.filter(l => l.level === 'Err');
    const systemErrorCount = systemEventsLoaded && !systemEventsError
      ? systemEvents?.error_count
      : logsLoaded && !logsError ? critLogs.length : null;
    const logErrCount = systemErrorCount ?? 0;
    if (logErrCount > 0) {
      items.push({
        id: 'critical-logs',
        severity: 'critical',
        label: systemEventsLoaded && !systemEventsError ? 'Journal Errors Since Boot' : 'Recent Journal Errors',
        value: `${logErrCount} error${logErrCount > 1 ? 's' : ''} recorded`,
        checkedAt: formatCheckedAt(lastSlowCheck),
        actionLabel: 'Triage errors',
        guidance: 'Start with the newest errors; repeated messages usually point to one failing service or driver.',
        action: () => openLogsFor({ priority: '3', boot: true })
      });
    }

    // CPU temp
    if (cpuTempAvailable && cpuTempNumeric !== null && cpuTempNumeric > 80) {
      const isCrit = cpuTempNumeric > 85;
      items.push({
        id: 'cpu-temp',
        severity: isCrit ? 'critical' : 'warning',
        label: 'CPU Thermal Alert',
        value: `${Math.round(cpuTempNumeric)}°C (Thermal threshold exceeded)`,
        checkedAt: formatCheckedAt(lastSlowCheck),
        actionLabel: 'Inspect thermal load',
        guidance: 'Check which processes are using the CPU and review the temperature history in System Monitor.',
        // the kernel reports throttling as "Thermal throttled"
        logFilter: { search: 'thermal' },
        action: () => uiStore.navigateTo('system-monitor', 'overview')
      });
    }

    // Failed services
    const failedWatchdog = watchdogServices.filter(s => s.status === 'failed');
    const totalFailed = Math.max(
      servicesLoaded && !servicesError ? failedWatchdog.length : 0,
      failedServicesCountLoaded ? failedServicesCount : 0
    );
    if (totalFailed > 0) {
      // when exactly one unit failed we can filter the journal exactly
      const failedUnit =
        failedServiceUnits.length === 1
          ? failedServiceUnits[0]
          : failedWatchdog.length === 1
            ? failedWatchdog[0].name
            : '';
      items.push({
        id: 'failed-services',
        severity: 'critical',
        label: 'System Services Failed',
        value: failedUnit
          ? `${failedUnit} — ${totalFailed} service${totalFailed > 1 ? 's' : ''} in failed state`
          : `${totalFailed} service${totalFailed > 1 ? 's' : ''} in failed state`,
        checkedAt: formatCheckedAt(lastServicesCheck),
        actionLabel: failedUnit ? 'Open failed service' : 'Open failed services',
        guidance: failedUnit
          ? `Open ${failedUnit} in Service Manager to see why it failed, then restart it.`
          : 'Open the failed units in Service Manager, check their status, then restart the broken ones.',
        logFilter: { unit: failedUnit, priority: '3' },
        action: () => {
          uiStore.serviceFilter = 'failed';
          uiStore.serviceSearchQuery = failedUnit ? failedUnit.replace(/\.service$/, '') : '';
          uiStore.navigateTo('service-manager', 'services');
        }
      });
    }

    // Disk usage > 85%
    if (rootDisk && !systemStatsError) {
      const diskPct = rootDisk.percent ?? 0;
      if (diskPct > 85) {
        const isCrit = diskPct > 92;
        items.push({
          id: 'disk-full',
          severity: isCrit ? 'critical' : 'warning',
          label: `Root Partition Storage (${rootDisk.mount || '/'})`,
          value: `${diskPct.toFixed(0)}% utilized (${(rootDisk.free_gb ?? 0).toFixed(1)} GB free)`,
          checkedAt: formatCheckedAt(lastSlowCheck),
          actionLabel: 'Review storage',
          guidance: 'Open the storage breakdown, find the fullest mount, and remove old packages, logs, or caches from it.',
          // the kernel reports this as "No space left on device"
          logFilter: { search: 'no space' },
          action: () => openStorageOverview()
        });
      }
    }

    // Sort by severity (critical first, then warning)
    return items.sort((a, b) => {
      if (a.severity === 'critical' && b.severity !== 'critical') return -1;
      if (a.severity !== 'critical' && b.severity === 'critical') return 1;
      return 0;
    });
  });

  /**
   * Single source of truth for the attention surfaces. The banner, the card and
   * the modal all read this one snapshot, so the headline item, the count and
   * the severity can never disagree with each other.
   */
  let attentionSummary = $derived.by(() => {
    const list = needsAttentionList;
    return {
      list,
      top: list[0] ?? null,
      count: list.length,
      severity: (list.some(i => i.severity === 'critical') ? 'critical' : 'warning') as 'critical' | 'warning'
    };
  });

  // Failed units among the services this card actually lists. The system-wide
  // count belongs to Needs Attention; showing it here produced a "1 failed"
  // badge with no failed row in sight.
  let failedPinnedCount = $derived(watchdogServices.filter(s => s.status === 'failed').length);

  // Show all pinned services, with failed services first.
  let displayServices = $derived.by<ServiceDaemon[]>(() => {
    const list = [...watchdogServices];
    list.sort((a, b) => {
      if (a.status === 'failed' && b.status !== 'failed') return -1;
      if (a.status !== 'failed' && b.status === 'failed') return 1;
      return 0;
    });
    return list;
  });

  // 4. Display Events: warnings and errors ONLY, max 5 rows. No Info entries.
  // Consecutive repeats of the same service + level + message collapse into the
  // newest occurrence (the stream is newest first), which carries the count.
  let displayEvents = $derived.by<GroupedLogEntry[]>(() => {
    const rows: GroupedLogEntry[] = [];
    for (const entry of recentLogStream) {
      if (entry.level !== 'Err' && entry.level !== 'Warn') continue;
      const previous = rows[rows.length - 1];
      if (
        previous &&
        previous.service === entry.service &&
        previous.level === entry.level &&
        previous.message === entry.message
      ) {
        previous.count += 1;
        continue;
      }
      rows.push({ ...entry, count: 1 });
    }
    return rows.slice(0, 5);
  });

  // 5. Display Top Processes: top 3 by CPU
  let displayTopProcesses = $derived.by<ProcessItem[]>(() => {
    return [...topProcesses]
      .sort((a, b) => (b.cpu_percent || 0) - (a.cpu_percent || 0))
      .slice(0, 3);
  });

  let checksPending = $derived((!securityReport && !securityError) || (!logsLoaded && !systemEventsLoaded) || !servicesLoaded || !systemStatsLoaded);
  // A missing CPU sensor is normal on VMs and must not paint the whole
  // dashboard as unavailable; the storage read only counts once it has answered.
  let checksUnavailable = $derived(
    securityError ||
      (logsError && systemEventsError) ||
      servicesError ||
      systemStatsError ||
      (diskUsageLoaded && !rootDisk)
  );

</script>

<div class="dashboard-page">
  <DashboardHeader
    {headerSubtitle}
    {headerSubtitleTooltip}
    {lastDashboardCheck}
    {lastSystemUpdate}
    {systemStatsError}
    {liveUpdates}
    {refreshing}
    {toggleLiveUpdates}
    {fetchData}
  />

  <div class="dashboard-content">
    <DashboardMetrics
      bind:showAttentionModal
      {attentionSummary}
      {systemStats}
      {systemStatsError}
      {cpuTemp}
      {cpuTempAvailable}
      {cpuHistory}
      {ramHistory}
      {rootDisk}
      {gatewayPing}
      {networkInterfaces}
      {trafficAvailable}
      {trafficPolls}
      {currentRxRate}
      {currentTxRate}
      {openStorageOverview}
    />

    <DashboardPanels
      bind:showWatchdogModal
      bind:detailsCollapsed
      bind:detailsSectionRef
      {attentionSummary}
      {checksPending}
      {checksUnavailable}
      {failedPinnedCount}
      {displayServices}
      {servicesLoaded}
      {servicesError}
      {serviceActionRunning}
      {confirmAllServicesAction}
      {loadAvailableUnitsForModal}
      {handleServiceContextMenu}
      {logsLoaded}
      {logsError}
      {displayEvents}
      {handleLogContextMenu}
      {processesError}
      {processesLoaded}
      {displayTopProcesses}
      {handleProcessContextMenu}
      {storageSpotlight}
      {diskUsage}
      {diskUsageError}
      {openStoragePathModal}
      {handleStorageContextMenu}
      {appFootprint}
      {appFootprintError}
      {handleFootprintContextMenu}
    />
  </div>
</div>

<AttentionModal bind:showAttentionModal {attentionSummary} {openLogsFor} />

<StorageDetailModal bind:selectedStorageDetail />

<WatchdogModal
  bind:showWatchdogModal
  {watchdogServices}
  {availableUnits}
  {filteredAvailableUnits}
  {loadingUnits}
  bind:watchdogSearchQuery
  {draggedIndex}
  {dragOverIndex}
  {handleDragStart}
  {handleDragOver}
  {handleDragLeave}
  {handleDrop}
  {handleDragEnd}
  {togglePinService}
  {resetWatchdogDefaults}
  {addPresetBundle}
  {moveWatchdogService}
/>

<!-- ══ Context menus (shared: positioning, focus, keyboard, dismissal) ══ -->
<ContextMenu
  bind:isOpen={serviceContextMenu.open}
  x={serviceContextMenu.x}
  y={serviceContextMenu.y}
  icon={Server}
  title={serviceContextMenu.svc?.name ?? ''}
  badges={serviceMenuBadges}
  items={serviceMenuItems}
  minWidth="250px"
/>

<ContextMenu
  bind:isOpen={logContextMenu.open}
  x={logContextMenu.x}
  y={logContextMenu.y}
  icon={FileText}
  title={logContextMenu.log ? `[${logContextMenu.log.time}] [${logContextMenu.log.service}]` : ''}
  badge={logMenuBadge}
  items={logMenuItems}
  minWidth="280px"
/>

<ContextMenu
  bind:isOpen={processContextMenu.open}
  x={processContextMenu.x}
  y={processContextMenu.y}
  icon={Activity}
  title={processContextMenu.proc?.name ?? ''}
  subtitle={processMenuSubtitle}
  badges={processMenuBadges}
  items={processMenuItems}
  minWidth="270px"
/>

<ContextMenu
  bind:isOpen={storageContextMenu.open}
  x={storageContextMenu.x}
  y={storageContextMenu.y}
  icon={HardDrive}
  title={storageContextMenu.item?.title ?? ''}
  subtitle={storageMenuSubtitle}
  badge={storageMenuBadge}
  items={storageMenuItems}
  minWidth="270px"
/>

<ContextMenu
  bind:isOpen={footprintContextMenu.open}
  x={footprintContextMenu.x}
  y={footprintContextMenu.y}
  icon={Layers}
  title={footprintContextMenu.item?.title ?? ''}
  badge={footprintMenuBadge}
  items={footprintMenuItems}
  minWidth="280px"
/>

<!-- Escape closes the topmost modal; the context menus handle their own. -->
<svelte:window
  onkeydown={(e) => {
    if (e.key !== 'Escape') return;
    if (selectedStorageDetail) selectedStorageDetail = null;
    else if (showAttentionModal) showAttentionModal = false;
    else if (showWatchdogModal) showWatchdogModal = false;
  }}
/>

<style>
  .dashboard-page {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
    width: 100%;
    max-width: 100%;
    overflow: hidden;
    box-sizing: border-box;
    background: var(--color-bg-base);
  }

  .dashboard-content {
    flex: 1;
    min-height: 0;
    width: 100%;
    max-width: 100%;
    overflow-y: auto;
    overflow-x: hidden;
    padding: 16px 24px 24px 24px;
    display: flex;
    flex-direction: column;
    gap: 11px;
    box-sizing: border-box;
  }

  @media (max-width: 1050px) {
    .dashboard-content { padding: 14px 16px 20px; }
  }
  @media (max-width: 620px) {
    .dashboard-content { padding: 12px; gap: 8px; }
  }
</style>
