<script lang="ts">
  import { untrack } from 'svelte';
  import type { LucideIcon } from '@lucide/svelte';
  import SearchBar from '../components/ui/SearchBar.svelte';
  import FilterChips from '../components/ui/FilterChips.svelte';
  import Button from '../components/ui/Button.svelte';

  import { invoke } from '@tauri-apps/api/core';
  import {
    Settings, RefreshCw, Play, Square, RotateCcw,
    FileText, ShieldBan, ShieldCheck, Rocket, Server, Activity, GitFork,
    Copy, Edit3, Lock, Unlock, Clock
  } from '@lucide/svelte';
  import { uiStore } from '../stores/ui.svelte.ts';
  import { statusStore } from '../stores/status.svelte.ts';
  import PageHeader from '../components/PageHeader.svelte';
  import SideDrawer from '../components/SideDrawer.svelte';
  import ContextMenu from '../components/ui/ContextMenu.svelte';
  import ServiceManagerModals from './service-manager/ServiceManagerModals.svelte';
  import ServiceDrawer from './service-manager/ServiceDrawer.svelte';
  import ServicesTable from './service-manager/ServicesTable.svelte';
  import ServicesControls from './service-manager/ServicesControls.svelte';
  import RecoveryBanner from './service-manager/RecoveryBanner.svelte';
  import ServiceLoadingMatrix from './service-manager/ServiceLoadingMatrix.svelte';
  import AutostartView from './service-manager/AutostartView.svelte';
  import BootAnalyzerView from './service-manager/BootAnalyzerView.svelte';
  import type { AutostartEntry, BlameEntry, BootTimeBreakdown, CriticalChainEntry, ServiceAction, ServiceUnit } from './service-manager/types';
  import { loadRecoveryWarning, persistRecoveryWarning, reduceRecoveryWarning } from '../utils/serviceRecovery';
  import {
    bootEnableState, SERVICE_ACTION_LABELS
  } from '../utils/serviceUnits';

  let recoveryWarning = $state<string | null>(
    typeof localStorage !== 'undefined' ? loadRecoveryWarning(localStorage) : null
  );

  function setRecoveryWarning(next: string | null) {
    recoveryWarning = next;
    if (typeof localStorage !== 'undefined') persistRecoveryWarning(localStorage, next);
  }

  let reloadRetrying = $state(false);

  async function retryDaemonReload() {
    if (reloadRetrying) return;
    reloadRetrying = true;
    try {
      await invoke<string>('unit_daemon_reload');
      setRecoveryWarning(
        reduceRecoveryWarning(recoveryWarning, { kind: 'recovery-succeeded' })
      );
      uiStore.addToast('systemd daemon reloaded successfully', 'success');
    } catch (e) {
      setRecoveryWarning(
        reduceRecoveryWarning(recoveryWarning, { kind: 'recovery-failed', error: e })
      );
      uiStore.addToast(`daemon-reload retry failed: ${e}`, 'error');
    } finally {
      reloadRetrying = false;
    }
  }
  import {
    Plus
  } from '@lucide/svelte';

  // ─── Tab ──────────────────────────────────────────────────────────────────
  type MainTab = 'services' | 'autostart' | 'boot_analyzer';
  let mainTab = $state<MainTab>(
    (uiStore.targetSubTab === 'boot_analyzer' || uiStore.targetSubTab === 'autostart')
      ? uiStore.targetSubTab
      : 'services'
  );

  // ─── Service Manager state ─────────────────────────────────────────────────
  let showCreateUnitModal = $state(false);
  let autostartModalEntry = $state<AutostartEntry | null | undefined>(undefined);

  let units = $state<ServiceUnit[]>([]);
  let loading = $state(false);
  let filter = $state(uiStore.serviceSearchQuery || '');
  let statusFilter = $state<'active' | 'failed' | 'all'>(
    uiStore.serviceFilter === 'failed' ? 'failed' : 'all'
  );
  const statusCounts = $derived({
    all: units.length,
    active: units.filter(u => u.active_state === 'active').length,
    failed: units.filter(u => u.active_state === 'failed').length,
  });

  $effect(() => {
    // Service Manager deep links are one-shot: apply the pending navigation
    // state, then consume it. Leaving it in the store makes the effect
    // override the user's own tab/filter/search choices on every change.
    const pendingSubTab = uiStore.targetSubTab;
    if (pendingSubTab === 'services' || pendingSubTab === 'autostart' || pendingSubTab === 'boot_analyzer') {
      mainTab = pendingSubTab;
      uiStore.targetSubTab = null;
    }

    const pendingSearch = uiStore.serviceSearchQuery;
    if (pendingSearch !== null) {
      filter = pendingSearch;
      mainTab = 'services';
      uiStore.serviceSearchQuery = null;
    }

    const pendingFilter = uiStore.serviceFilter;
    if (pendingFilter) {
      statusFilter =
        pendingFilter === 'failed' ? 'failed' :
        pendingFilter === 'active' ? 'active' : 'all';
      mainTab = 'services';
      uiStore.serviceFilter = null;
    }
  });

  let selectedUnit = $state<ServiceUnit | null>(null);
  let panelScope = $state(false);
  let highlightedUnit = $state<string | null>(null);
  let activePanel = $state<'logs' | 'editor' | 'dependencies' | null>(null);
  let panelOpen = $state(false);
  let actionInProgress = $state<string | null>(null);

  // Context Menu State for Services
  let contextMenu = $state<{
    x: number;
    y: number;
    show: boolean;
    unit: ServiceUnit | null;
  }>({ x: 0, y: 0, show: false, unit: null });

  function handleServiceContextMenu(e: MouseEvent, unit: ServiceUnit) {
    e.preventDefault();
    e.stopPropagation();
    contextMenu = { x: e.clientX, y: e.clientY, show: true, unit };
  }

  function serviceContextItems(unit: ServiceUnit): Array<{
    label: string;
    icon?: LucideIcon;
    action?: () => void;
    danger?: boolean;
    disabled?: boolean;
    divider?: boolean;
    color?: string;
  }> {
    const items = [];
    items.push({
      label: 'Restart Service',
      icon: RotateCcw,
      color: 'var(--color-warning)',
      disabled: !!actionInProgress,
      action: () => confirmDoAction(unit, 'restart'),
    });
    if (unit.active_state !== 'active') {
      items.push({
        label: 'Start Service',
        icon: Play,
        color: 'var(--color-success)',
        disabled: !!actionInProgress,
        action: () => confirmDoAction(unit, 'start'),
      });
    } else {
      const locked = unit.protection_level === 'critical';
      items.push({
        label: locked ? 'Stop Service (Locked)' : 'Stop Service',
        icon: Square,
        danger: true,
        disabled: locked || !!actionInProgress,
        action: () => confirmDoAction(unit, 'stop'),
      });
    }
    const masked = unit.unit_file_state === 'masked' || unit.unit_file_state === 'masked-runtime';
    const bootState = bootEnableState(unit.unit_file_state);
    if (bootState === 'unavailable') {
      items.push({
        label: masked ? 'Unmask First to Enable at Boot' : 'Boot Autostart Unavailable',
        icon: ShieldBan,
        color: 'var(--color-text-muted)',
        disabled: true,
      });
    } else if (bootState === 'enabled-runtime') {
      items.push({
        label: 'Enabled for This Boot Only',
        icon: Clock,
        color: 'var(--color-info)',
        disabled: true,
      });
    } else {
      const bootLocked = bootState === 'enabled' && unit.is_protected;
      items.push({
        label: bootLocked ? 'Disable at Boot (Locked)' : (bootState === 'enabled' ? 'Disable at Boot' : 'Enable at Boot'),
        icon: ShieldCheck,
        color: bootLocked ? 'var(--color-text-muted)' : 'var(--color-accent)',
        disabled: bootLocked || !!actionInProgress,
        action: () => confirmDoAction(unit, bootState === 'enabled' ? 'disable' : 'enable'),
      });
    }
    items.push({
      label: 'View Service Logs (Journalctl)',
      icon: Activity,
      color: 'var(--color-info)',
      action: () => { uiStore.jumpToJournalService(unit.name); uiStore.setActiveTab('journal-logs'); },
    });
    items.push({ label: '', divider: true });
    items.push({
      label: 'Edit Unit Override',
      icon: Edit3,
      action: () => openEditor(unit),
    });
    items.push({
      label: 'Inspect Dependencies',
      icon: GitFork,
      action: () => openDependencies(unit),
    });
    items.push({
      label: masked ? 'Unmask Service' : (unit.is_protected ? 'Mask Service (Locked)' : 'Mask Service Unit'),
      icon: masked ? Unlock : Lock,
      color: masked ? 'var(--color-success)' : 'var(--color-warning)',
      danger: !masked,
      disabled: (!masked && unit.is_protected) || !!actionInProgress,
      action: () => confirmDoAction(unit, masked ? 'unmask' : 'mask'),
    });
    items.push({
      label: 'Copy Unit Name',
      icon: Copy,
      action: () => {
        navigator.clipboard.writeText(unit.name);
        uiStore.addToast(`Copied unit name: ${unit.name}`, 'info');
      },
    });
    return items;
  }

  function serviceContextBadges(unit: ServiceUnit): Array<{
    text: string;
    variant: 'success' | 'error' | 'warning' | 'muted';
  }> {
    const badges: Array<{ text: string; variant: 'success' | 'error' | 'warning' | 'muted' }> = [];
    if (unit.is_protected) {
      badges.push({
        text: unit.protection_level === 'critical' ? 'Core' : 'Protected',
        variant: unit.protection_level === 'critical' ? 'error' : 'warning',
      });
    }
    badges.push({
      text: unit.active_state,
      variant:
        unit.active_state === 'active'
          ? 'success'
          : unit.active_state === 'failed'
            ? 'error'
            : 'muted',
    });
    return badges;
  }

  // Service Dependencies State

  // System vs User scope
  let userScope = $state(false);

  // Boot Analyzer state
  let blameEntries = $state<BlameEntry[]>([]);
  let bootTimes = $state<BootTimeBreakdown | null>(null);
  let criticalChain = $state<CriticalChainEntry[]>([]);
  let loadingBlame = $state(false);
  let blameViewMode = $state<'blame' | 'critical-chain'>('blame');
  let blameFilter = $state<'all' | 'services' | 'slow' | 'critical'>('all');
  let blameHideDevices = $state(false);
  const blameFilters = [
    { id: 'all', label: 'All' },
    { id: 'services', label: '.service units' },
    { id: 'slow', label: 'Slow ≥2s' },
    { id: 'critical', label: 'Slowest ≥5s' },
  ] as const;
  const visibleBlameEntries = $derived(
    blameHideDevices ? blameEntries.filter(b => b.unit_type !== 'device') : blameEntries
  );
  const blameFilterCounts = $derived({
    all: visibleBlameEntries.length,
    services: visibleBlameEntries.filter(b => b.is_service).length,
    slow: visibleBlameEntries.filter(b => b.time_ms >= 2000).length,
    critical: visibleBlameEntries.filter(b => b.time_ms >= 5000).length,
  });
  let blameSearch = $state('');

  // Boot Logs Drawer State
  let bootLogsUnit = $state<string | null>(null);
  let bootLogsOpen = $state(false);
  let bootLogsLoading = $state(false);
  let bootLogsContent = $state('');

  const filteredBlame = $derived.by(() => {
    let list = visibleBlameEntries;
    if (blameFilter === 'services') {
      list = list.filter(b => b.is_service);
    } else if (blameFilter === 'slow') {
      list = list.filter(b => b.time_ms >= 2000);
    } else if (blameFilter === 'critical') {
      list = list.filter(b => b.time_ms >= 5000);
    }

    if (blameSearch.trim()) {
      const q = blameSearch.toLowerCase().trim();
      list = list.filter(b => b.name.toLowerCase().includes(q));
    }
    return list;
  });

  let blamePage = $state(1);
  const blameItemsPerPage = 30;
  let blameSortKey = $state<'time' | 'unit'>('time');
  let blameSortAsc = $state(false);
  const sortedBlame = $derived.by(() => {
    const list = [...filteredBlame];
    const dir = blameSortAsc ? 1 : -1;
    list.sort((a, b) =>
      blameSortKey === 'time'
        ? (a.time_ms - b.time_ms) * dir
        : a.name.localeCompare(b.name) * dir,
    );
    return list;
  });
  const blameTotalPages = $derived(Math.ceil(sortedBlame.length / blameItemsPerPage) || 1);
  const paginatedBlame = $derived(sortedBlame.slice((blamePage - 1) * blameItemsPerPage, blamePage * blameItemsPerPage));

  function sortBlame(key: 'time' | 'unit') {
    if (blameSortKey === key) {
      blameSortAsc = !blameSortAsc;
    } else {
      blameSortKey = key;
      blameSortAsc = key === 'unit';
    }
    blamePage = 1;
  }

  $effect(() => {
    blameSearch;
    blameFilter;
    blameHideDevices;
    blamePage = 1;
  });
  $effect(() => {
    if (blamePage > blameTotalPages) blamePage = blameTotalPages;
  });

  const filteredUnits = $derived(
    units.filter(u => {
      if (statusFilter === 'active' && u.active_state !== 'active') return false;
      if (statusFilter === 'failed' && u.active_state !== 'failed') return false;
      const q = filter.toLowerCase();
      return !q || u.name.toLowerCase().includes(q) || u.description.toLowerCase().includes(q);
    })
  );

  let currentPage = $state(1);
  const itemsPerPage = 30;
  let serviceSortKey = $state<'name' | 'state' | 'file'>('name');
  let serviceSortAsc = $state(true);
  const sortedUnits = $derived.by(() => {
    const list = [...filteredUnits];
    const dir = serviceSortAsc ? 1 : -1;
    const value = (unit: ServiceUnit) =>
      serviceSortKey === 'name'
        ? unit.name
        : serviceSortKey === 'state'
          ? unit.active_state
          : unit.unit_file_state;
    list.sort((a, b) => String(value(a)).localeCompare(String(value(b))) * dir);
    return list;
  });
  const totalPages = $derived(Math.ceil(sortedUnits.length / itemsPerPage) || 1);
  const paginatedUnits = $derived(sortedUnits.slice((currentPage - 1) * itemsPerPage, currentPage * itemsPerPage));

  function sortServices(key: 'name' | 'state' | 'file') {
    if (serviceSortKey === key) {
      serviceSortAsc = !serviceSortAsc;
    } else {
      serviceSortKey = key;
      serviceSortAsc = true;
    }
    currentPage = 1;
  }

  $effect(() => { filter; statusFilter; currentPage = 1; });
  $effect(() => {
    if (currentPage > totalPages) currentPage = totalPages;
  });

  async function load() {
    highlightedUnit = null;
    loading = true;
    statusStore.setBusy(`Loading ${userScope ? 'user' : 'system'} service units…`);
    try {
      units = await invoke<ServiceUnit[]>('list_all_units', { filter: null, userMode: userScope });
      statusStore.setLastCommand(`systemctl ${userScope ? '--user' : ''} list-units`, 0, true);
    } catch (e) {
      uiStore.addToast(`Failed to load units: ${e}`, 'error');
      statusStore.setLastCommand(`systemctl ${userScope ? '--user' : ''} list-units`, 1, false);
    } finally {
      loading = false;
      statusStore.clearBusy();
    }
  }

  function confirmDoAction(unit: ServiceUnit, action: ServiceAction) {
    if (!userScope && (action === 'stop' || action === 'restart' || action === 'mask' || action === 'disable')) {
      const label = SERVICE_ACTION_LABELS[action];
      const warning = unit.is_protected
        ? `\n\nWARNING: ${unit.name} is a protected ${unit.protection_level === 'critical' ? 'core' : 'infrastructure'} system service. This action can cause instability or loss of functionality.`
        : '';
      uiStore.confirm(
        `Confirm ${label}`,
        `Are you sure you want to ${action} ${unit.name}?${warning}`,
        () => doAction(unit, action),
        true
      );
    } else {
      doAction(unit, action);
    }
  }

  async function doAction(unit: ServiceUnit, action: ServiceAction) {
    actionInProgress = `${unit.name}-${action}`;
    statusStore.setBusy(`${action} ${unit.name}…`);

    // Store backup for rollback on error
    const prevActive = unit.active_state;
    const prevSub = unit.sub_state;
    const prevFileState = unit.unit_file_state;

    // Optimistic UI state update
    if (action === 'start') {
      unit.active_state = 'activating';
      unit.sub_state = 'starting';
    } else if (action === 'stop') {
      unit.active_state = 'deactivating';
      unit.sub_state = 'stopping';
    } else if (action === 'restart') {
      unit.active_state = 'activating';
      unit.sub_state = 'restarting';
    } else if (action === 'enable') {
      unit.unit_file_state = 'enabled';
    } else if (action === 'disable') {
      unit.unit_file_state = 'disabled';
    } else if (action === 'mask') {
      unit.unit_file_state = 'masked';
    } else if (action === 'unmask') {
      unit.unit_file_state = 'disabled';
    }

    try {
      await invoke<string>('unit_action', { name: unit.name, action, userMode: userScope });
      uiStore.addToast(`${unit.name}: ${action} succeeded`, 'success');
      statusStore.setLastCommand(`systemctl ${userScope ? '--user' : ''} ${action} ${unit.name}`, 0, true);

      // Fast single-unit sync via get_services_status (~15ms)
      try {
        const statuses = await invoke<Array<{ name: string; active_state: string; sub_state: string; unit_file_state: string }>>(
          'get_services_status', 
          { names: [unit.name], userMode: userScope }
        );
        if (statuses && statuses.length > 0) {
          unit.active_state = statuses[0].active_state || (action === 'start' ? 'active' : 'inactive');
          unit.sub_state = statuses[0].sub_state || (action === 'start' ? 'running' : 'dead');
          if (statuses[0].unit_file_state && statuses[0].unit_file_state !== 'unknown') {
            unit.unit_file_state = statuses[0].unit_file_state;
          }
        } else {
          if (action === 'start' || action === 'restart') {
            unit.active_state = 'active';
            unit.sub_state = 'running';
          } else if (action === 'stop') {
            unit.active_state = 'inactive';
            unit.sub_state = 'dead';
          }
        }
      } catch {
        if (action === 'start' || action === 'restart') {
          unit.active_state = 'active';
          unit.sub_state = 'running';
        } else if (action === 'stop') {
          unit.active_state = 'inactive';
          unit.sub_state = 'dead';
        }
      }
    } catch (e) {
      unit.active_state = prevActive;
      unit.sub_state = prevSub;
      unit.unit_file_state = prevFileState;
      uiStore.addToast(`${action} failed: ${e}`, 'error');
      statusStore.setLastCommand(`systemctl ${userScope ? '--user' : ''} ${action} ${unit.name}`, 1, false);
    } finally {
      actionInProgress = null;
      statusStore.clearBusy();
    }
  }

  function openPanel(unit: ServiceUnit, panel: 'logs' | 'editor' | 'dependencies') {
    panelScope = userScope;
    selectedUnit = unit;
    activePanel = panel;
    panelOpen = true;
  }

  function openLogs(unit: ServiceUnit) { openPanel(unit, 'logs'); }
  function openEditor(unit: ServiceUnit) { openPanel(unit, 'editor'); }
  function openDependencies(unit: ServiceUnit) { openPanel(unit, 'dependencies'); }

  let isRefreshing = $state(false);

  async function handleRefresh() {
    if (isRefreshing) return;
    isRefreshing = true;
    try {
      if (mainTab === 'services') {
        await load();
      } else if (mainTab === 'autostart') {
        await loadAutostart();
      } else {
        await loadBlame(true);
      }
    } finally {
      isRefreshing = false;
    }
  }

  async function loadBlame(force = false) {
    if (untrack(() => blameEntries.length) === 0 || force) {
      loadingBlame = true;
    }
    if (force) {
      statusStore.setBusy('Refreshing boot latency and critical chain…');
    }

    try {
      // 1. Fetch boot breakdown times first (14ms ultra fast - renders KPI cards immediately)
      invoke<BootTimeBreakdown>('get_boot_times', { force })
        .then(res => {
          bootTimes = res;
        })
        .catch(e => console.warn('get_boot_times error:', e));

      // 2. Fetch ranked blame entries (fast ~1s)
      const blamePromise = invoke<BlameEntry[]>('get_boot_blame', { force })
        .then(res => {
          blameEntries = res;
          statusStore.setLastCommand('systemd-analyze blame', 0, true);
          if (force) {
            uiStore.addToast(`Boot latency refreshed (${res.length} units)`, 'success');
          }
        })
        .catch(e => {
          console.error('get_boot_blame error:', e);
          if (blameEntries.length === 0) {
            uiStore.addToast(`Boot latency: ${e}`, 'warning');
          }
        });

      // 3. Fetch critical chain in parallel background
      const chainPromise = invoke<CriticalChainEntry[]>('get_boot_critical_chain', { force })
        .then(res => {
          criticalChain = res;
        })
        .catch(e => console.warn('get_boot_critical_chain error:', e));

      await Promise.allSettled([blamePromise, chainPromise]);
    } finally {
      loadingBlame = false;
      if (force) statusStore.clearBusy();
    }
  }

  async function openBootLogs(unitName: string) {
    bootLogsUnit = unitName;
    bootLogsOpen = true;
    bootLogsLoading = true;
    bootLogsContent = '';
    try {
      bootLogsContent = await invoke<string>('get_service_logs', { name: unitName, lines: 150, userMode: false, boot: true });
      statusStore.setLastCommand(`journalctl -b -u ${unitName} -n 150`, 0, true);
    } catch (e) {
      bootLogsContent = `Failed to load logs: ${e}`;
    } finally {
      bootLogsLoading = false;
    }
  }

  function jumpToService(unitName: string) {
    mainTab = 'services';
    statusFilter = 'all';
    filter = unitName;
    highlightedUnit = unitName;
  }

  $effect(() => {
    if (!panelOpen) {
      if (activePanel !== null) activePanel = null;
      if (selectedUnit !== null) selectedUnit = null;
    }
  });
  $effect(() => {
    if (mainTab !== 'services') panelOpen = false;
  });

  // ─── XDG Autostart state ───────────────────────────────────────────────────
  let autostartEntries = $state<AutostartEntry[]>([]);
  let autostartLoading = $state(false);
  let autostartFilter = $state('');
  let togglingId = $state<string | null>(null);

  const filteredAutostart = $derived(
    autostartEntries.filter(e => {
      const q = autostartFilter.toLowerCase();
      return !q || e.name.toLowerCase().includes(q) || e.exec.toLowerCase().includes(q);
    })
  );
  let autostartCurrentPage = $state(1);
  let autostartSortKey = $state<'name' | 'exec' | 'comment' | 'enabled'>('name');
  let autostartSortAsc = $state(true);
  const autostartItemsPerPage = 30;
  const sortedAutostart = $derived.by(() => {
    const list = [...filteredAutostart];
    list.sort((a, b) => {
      const dir = autostartSortAsc ? 1 : -1;
      if (autostartSortKey === 'enabled') {
        return (Number(a.enabled) - Number(b.enabled)) * dir;
      }
      return String(a[autostartSortKey] ?? '').localeCompare(String(b[autostartSortKey] ?? '')) * dir;
    });
    return list;
  });
  const autostartTotalPages = $derived(Math.ceil(sortedAutostart.length / autostartItemsPerPage) || 1);
  const paginatedAutostart = $derived(sortedAutostart.slice((autostartCurrentPage - 1) * autostartItemsPerPage, autostartCurrentPage * autostartItemsPerPage));

  function sortAutostart(key: 'name' | 'exec' | 'comment' | 'enabled') {
    if (autostartSortKey === key) {
      autostartSortAsc = !autostartSortAsc;
    } else {
      autostartSortKey = key;
      autostartSortAsc = true;
    }
    autostartCurrentPage = 1;
  }

  $effect(() => { autostartFilter; autostartCurrentPage = 1; });
  $effect(() => {
    if (autostartCurrentPage > autostartTotalPages) autostartCurrentPage = autostartTotalPages;
  });

  async function handleUnitCreated(name: string) {
    await load();
    jumpToService(name);
  }

  async function loadAutostart() {
    autostartLoading = true;
    statusStore.setBusy('Loading XDG autostart entries…');
    try {
      autostartEntries = (await invoke<AutostartEntry[]>('list_autostart_entries'))
        .sort((a, b) => a.name.localeCompare(b.name));
      statusStore.setLastCommand('ls ~/.config/autostart', 0, true);
    } catch (e) {
      uiStore.addToast(`Failed to load autostart entries: ${e}`, 'error');
      statusStore.setLastCommand('ls ~/.config/autostart', 1, false);
    } finally {
      autostartLoading = false;
      statusStore.clearBusy();
    }
  }

  async function toggleAutostart(entry: AutostartEntry) {
    togglingId = entry.file_path;
    const newEnabled = !entry.enabled;
    try {
      await invoke('toggle_autostart', { filePath: entry.file_path, enabled: newEnabled });
      entry.enabled = newEnabled;
      autostartEntries = [...autostartEntries];
      uiStore.addToast(`Autostart "${entry.name}" ${newEnabled ? 'enabled' : 'disabled'}`, 'success');
      statusStore.setLastCommand(`sed -i 's/Hidden=.*/Hidden=${!newEnabled}/' ${entry.file_path}`, 0, true);
    } catch (e) {
      uiStore.addToast(`Failed to toggle autostart: ${e}`, 'error');
      statusStore.setLastCommand(`sed -i 's/Hidden=.*/Hidden=${!newEnabled}/' ${entry.file_path}`, 1, false);
    } finally {
      togglingId = null;
    }
  }

  // ─── Autostart Add / Edit Modal State & Actions ────────────────────────────
  function deleteAutostart(entry: AutostartEntry) {
    uiStore.confirm(
      'Delete Autostart Entry',
      `Are you sure you want to remove "${entry.name}" from autostart? This will permanently delete its .desktop configuration file.`,
      async () => {
        try {
          await invoke('delete_autostart_entry', { filePath: entry.file_path });
          uiStore.addToast(`Autostart "${entry.name}" deleted`, 'success');
          await loadAutostart();
        } catch (e) {
          uiStore.addToast(`Failed to delete autostart entry: ${e}`, 'error');
        }
      },
      true
    );
  }

  // ─── Init ──────────────────────────────────────────────────────────────────

  $effect(() => {
    if (mainTab !== 'services') {
      highlightedUnit = null;
    }
    if (mainTab === 'services') {
      load();
    } else if (mainTab === 'autostart') {
      loadAutostart();
    } else if (mainTab === 'boot_analyzer') {
      loadBlame();
    }
  });
</script>

{#snippet refreshButton()}
  <button
    type="button"
    class="header-refresh-btn"
    class:refreshing={isRefreshing || loading || autostartLoading || loadingBlame}
    disabled={isRefreshing || loading || autostartLoading || loadingBlame}
    onclick={handleRefresh}
    title={(isRefreshing || loading || autostartLoading || loadingBlame) ? "Refreshing data…" : "Refresh"}
  >
    <RefreshCw size={12} class={(isRefreshing || loading || autostartLoading || loadingBlame) ? 'spin-refresh' : ''} />
    <span>{(isRefreshing || loading || autostartLoading || loadingBlame) ? 'Refreshing…' : 'Refresh'}</span>
  </button>
{/snippet}

<div class="module-page">
  <PageHeader title="Service Manager" subtitle="Browse, control, and inspect systemd service units">
    <div class="service-header-actions">
      <div class="header-tab-bar">
        <button class="header-tab-btn" class:active={mainTab === 'services'} onclick={() => mainTab = 'services'}>
          <Settings size={11} /> Services
          <span class="header-tab-count">{units.length}</span>
        </button>
        <button class="header-tab-btn" class:active={mainTab === 'autostart'} onclick={() => mainTab = 'autostart'}>
          <Rocket size={11} /> Autostart
          <span class="header-tab-count">{autostartEntries.length}</span>
        </button>
        <button class="header-tab-btn" class:active={mainTab === 'boot_analyzer'} onclick={() => mainTab = 'boot_analyzer'}>
          <Activity size={11} /> Boot Analyzer
          <span class="header-tab-count">{blameEntries.length}</span>
        </button>
      </div>
    </div>
  </PageHeader>

  <RecoveryBanner warning={recoveryWarning} retrying={reloadRetrying} onretry={retryDaemonReload} />

  {#if mainTab === 'services'}
    <ServicesControls
      bind:userScope
      bind:filter
      filteredCount={filteredUnits.length}
      totalCount={units.length}
      bind:statusFilter
      {statusCounts}
      refreshing={isRefreshing || loading || autostartLoading || loadingBlame}
      onrefresh={handleRefresh}
      onnewservice={() => showCreateUnitModal = true}
    />
  {:else if mainTab === 'autostart'}
    <div class="controls-row">
      <SearchBar 
        bind:value={autostartFilter} 
        count={filteredAutostart.length} 
        total={autostartEntries.length} 
        placeholder="Filter autostart entries…" 
        ariaLabel="Filter autostart entries"
        style="min-width:260px; max-width:380px; margin:0;" 
      />
      <div class="header-spacer"></div>
      {@render refreshButton()}
      <Button
        variant="primary"
        size="sm"
        onclick={() => autostartModalEntry = null}
        title="Add new autostart application"
      >
        <Plus size={14} />
        <span>Add Autostart</span>
      </Button>
    </div>
  {:else if mainTab === 'boot_analyzer'}
    <div class="controls-row">
      <div style="display:flex; align-items:center; gap:8px;">
        <!-- View switch -->
        <div class="filter-pills">
          <button 
            class="pill-btn {blameViewMode === 'blame' ? 'active' : ''}" 
            onclick={() => blameViewMode = 'blame'}
            title="Ranked Blame List"
          >
            Ranked Blame
          </button>
          <button 
            class="pill-btn {blameViewMode === 'critical-chain' ? 'active' : ''}" 
            onclick={() => blameViewMode = 'critical-chain'}
            title="Critical Chain Dependency Hierarchy"
          >
            Critical Chain
          </button>
        </div>

        {#if blameViewMode === 'blame'}
          <!-- Filter pills -->
          <FilterChips
            options={blameFilters.map(option => ({ ...option, count: blameFilterCounts[option.id] }))}
            bind:value={blameFilter}
            label="Filter boot units"
          />
          <button
            class="pill-btn {blameHideDevices ? 'active' : ''}"
            aria-pressed={blameHideDevices}
            onclick={() => blameHideDevices = !blameHideDevices}
            title="Hide device units from the ranked boot list"
          >
            Hide devices
          </button>
        {/if}
      </div>

      <div class="header-spacer"></div>

      {#if blameViewMode === 'blame'}
        <SearchBar 
          bind:value={blameSearch} 
          count={filteredBlame.length} 
          total={blameEntries.length} 
          placeholder="Filter boot units…" 
          ariaLabel="Filter boot units"
          style="min-width:240px; max-width:340px; margin:0;" 
        />
      {/if}
      {@render refreshButton()}
    </div>
  {/if}

  {#if mainTab === 'services'}
    <!-- Side panel: Logs, Editor, or Dependencies -->
    <ServiceDrawer
      bind:open={panelOpen}
      unit={selectedUnit}
      panel={activePanel}
      scope={panelScope}
      recoveryWarning={recoveryWarning}
      onwarning={setRecoveryWarning}
      onretry={retryDaemonReload}
    />

    <!-- Service List -->
    <div class="card" style="padding:0; display:flex; flex-direction:column; flex:1; min-height:0; overflow:hidden;">
      <div style="flex:1; display:flex; flex-direction:column; min-height:0; overflow:hidden;">
        {#if loading && units.length === 0}
          <ServiceLoadingMatrix
            title="Querying Systemd Unit Registry"
            subtitle="Synchronizing service states, unit configurations, and security guardrails…"
            icon={Server}
          />
      {:else if filteredUnits.length === 0}
        <div class="empty-state" style="padding: 64px 32px;">
          <div style="width:64px; height:64px; border-radius:50%; background:var(--color-bg-raised); display:flex; align-items:center; justify-content:center; margin:0 auto 16px;">
            <Settings size={32} class="empty-state-icon" style="margin:0" />
          </div>
          <span style="font-size:16px; font-weight:600; color:var(--color-text-primary)">No results found</span>
          <span style="color:var(--color-text-muted); margin-top:8px;">Try adjusting your search criteria.</span>
        </div>
      {:else}
        <ServicesTable
          units={paginatedUnits}
          {selectedUnit}
          {highlightedUnit}
          {actionInProgress}
          sortKey={serviceSortKey}
          sortAsc={serviceSortAsc}
          onsort={sortServices}
          onunitcontextmenu={handleServiceContextMenu}
          onaction={confirmDoAction}
          onopenlogs={openLogs}
          onopendependencies={openDependencies}
          onopeneditor={openEditor}
        />
      {/if}
      </div>
      {#if !loading && filteredUnits.length > 0 && totalPages > 1}
        <div style="display:flex; justify-content:center; align-items:center; gap:16px; padding:12px; border-top:1px solid var(--color-border); flex-shrink:0;">
          <Button variant="outline" style="padding:4px 10px; font-size:12px;" disabled={currentPage === 1} onclick={() => currentPage--}>Previous</Button>
          <span style="font-size:12px; color:var(--color-text-secondary);">Page {currentPage} of {totalPages}</span>
          <Button variant="outline" style="padding:4px 10px; font-size:12px;" disabled={currentPage === totalPages} onclick={() => currentPage++}>Next</Button>
        </div>
      {/if}
    </div>

  <!-- ── XDG Autostart Tab ─────────────────────────────────────────────────── -->
  {:else if mainTab === 'autostart'}
    <AutostartView
      loading={autostartLoading}
      entries={paginatedAutostart}
      filteredCount={filteredAutostart.length}
      bind:currentPage={autostartCurrentPage}
      totalPages={autostartTotalPages}
      sortKey={autostartSortKey}
      sortAsc={autostartSortAsc}
      {togglingId}
      onsort={sortAutostart}
      ontoggle={toggleAutostart}
      onedit={(entry) => autostartModalEntry = entry}
      ondelete={deleteAutostart}
    />
  {:else if mainTab === 'boot_analyzer'}
    <BootAnalyzerView
      {bootTimes}
      {loadingBlame}
      blameCount={blameEntries.length}
      {blameViewMode}
      {filteredBlame}
      {paginatedBlame}
      {blameTotalPages}
      bind:blamePage
      {blameSortKey}
      {blameSortAsc}
      {criticalChain}
      onsortblame={sortBlame}
      onjumpservice={jumpToService}
      onopenbootlogs={openBootLogs}
    />
  {/if}
</div>

<!-- Boot Logs Drawer -->
<SideDrawer
  bind:isOpen={bootLogsOpen}
  title={`Boot Startup Journal — ${bootLogsUnit || ''}`}
  width="640px"
>
  {#snippet headerActions()}
    {#if bootLogsUnit}
      <Button variant="outline" class="btn-sm" onclick={() => uiStore.jumpToJournalService(bootLogsUnit!)}>
        <FileText size={13} /> Full Journal ↗
      </Button>
    {/if}
  {/snippet}

  {#if bootLogsLoading}
    <div style="padding:32px; text-align:center; color:var(--color-text-muted);">
      <RefreshCw size={20} class="animate-spin-slow" /> Loading boot logs…
    </div>
  {:else}
    <div style="height:calc(100vh - 120px); overflow:auto; background:var(--color-bg-base); padding:12px; border-radius:6px; border:1px solid var(--color-border);">
      <pre style="margin:0; font-family:var(--font-mono); font-size:11.5px; color:var(--color-text-primary); white-space:pre-wrap; line-height:1.4;">{bootLogsContent || 'No boot log events recorded for this unit.'}</pre>
    </div>
  {/if}
</SideDrawer>

{#if contextMenu.unit}
  <ContextMenu
    bind:isOpen={contextMenu.show}
    x={contextMenu.x}
    y={contextMenu.y}
    title={contextMenu.unit.name}
    subtitle={contextMenu.unit.is_protected
      ? (contextMenu.unit.protection_reason || 'Protected system service')
      : ''}
    badges={serviceContextBadges(contextMenu.unit)}
    items={serviceContextItems(contextMenu.unit)}
    onclose={() => { contextMenu.show = false; }}
  />
{/if}

<ServiceManagerModals
  bind:createOpen={showCreateUnitModal}
  bind:autostartEntry={autostartModalEntry}
  userScope={userScope}
  oncreated={handleUnitCreated}
  onautostartsaved={loadAutostart}
/>

<style>/* ── Right-hand push for the shared controls row ──────────────────────── */ .header-spacer {
    flex: 1;
  }

/* Header controls optimization */ .service-header-actions {
    display: flex;
    align-items: center;
    gap: 8px;
  }.header-tab-bar {
    display: inline-flex;
    align-items: center;
    background: var(--color-tab-bar-bg, rgba(0, 0, 0, 0.2));
    border: 1px solid var(--color-border);
    border-radius: 6px;
    padding: 2px;
    gap: 2px;
  }.header-tab-btn {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    height: 24px;
    padding: 0 10px;
    font-size: 11px;
    font-weight: 500;
    white-space: nowrap;
    border-radius: 5px;
    border: none;
    background: transparent;
    color: var(--color-text-muted);
    cursor: pointer;
    transition: all 0.15s ease;
  }.header-tab-btn:hover {
    color: var(--color-text-primary);
  }.header-tab-btn.active {
    background: var(--color-accent);
    color: var(--color-text-on-accent);
    font-weight: 600;
  }.header-tab-count {
    font-size: 9px;
    font-weight: 600;
    padding: 1px 5px;
    border-radius: 8px;
    background: color-mix(in srgb, currentColor 18%, transparent);
    color: inherit;
  }.header-tab-btn.active .header-tab-count {
    background: color-mix(in srgb, currentColor 22%, transparent);
    color: inherit;
  }.filter-pills {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    background: var(--color-tab-bar-bg);
    border: 1px solid var(--color-border);
    padding: 3px;
    border-radius: 8px;
  }.pill-btn {
    border: none;
    background: transparent;
    padding: 4px 10px;
    font-size: 11.5px;
    font-weight: 600;
    color: var(--color-text-muted);
    border-radius: 6px;
    cursor: pointer;
    transition: all 0.15s ease;
  }.pill-btn:hover {
    color: var(--color-text-primary);
  }.pill-btn.active {
    background: var(--color-accent);
    color: var(--color-text-on-accent);
    font-weight: 700;
  }
  .header-tab-btn:focus-visible {
    outline: 2px solid var(--color-accent);
    outline-offset: 1px;
  }
@media (max-width: 1100px) {
    .service-header-actions {
      flex-wrap: wrap;
      justify-content: flex-end;
    }
  }  .empty-state {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    text-align: center;
    color: var(--color-text-muted);
    font-size: 12px;
  }
  :global(.empty-state-icon) { color: var(--color-text-muted); margin-bottom: 8px; }



</style>
