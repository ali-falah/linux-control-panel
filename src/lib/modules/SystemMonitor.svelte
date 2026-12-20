<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { onMount, onDestroy } from 'svelte';
  import { Activity, Copy, Pause, Play, RefreshCw, Skull, TerminalSquare } from '@lucide/svelte';
  import ContextMenu, { type ContextMenuItem } from '../components/ui/ContextMenu.svelte';
  import { uiStore } from '../stores/ui.svelte.ts';
  import { statusStore } from '../stores/status.svelte.ts';
  import PageHeader from '../components/PageHeader.svelte';
  import Button from '../components/ui/Button.svelte';
  import TabGroup from '../components/ui/TabGroup.svelte';
  import type { FilterOption } from '../components/ui/FilterChips.svelte';
  import {
    PROCESS_PRIORITY_MAX,
    PROCESS_PRIORITY_MIN,
    isValidProcessPriority,
  } from '../utils/processPriority';
  import {
    smartHealthGate,
    type SmartHealthReport,
  } from '../utils/smartHealth';
  import { HIGH_CPU_THRESHOLD, PROCESS_PERMISSION_HINT } from './system-monitor/constants';
  import ConnectionDetailsDrawer from './system-monitor/ConnectionDetailsDrawer.svelte';
  import NetworkView from './system-monitor/NetworkView.svelte';
  import ProcessInspectorDrawer from './system-monitor/ProcessInspectorDrawer.svelte';
  import ProcessesView from './system-monitor/ProcessesView.svelte';
  import ResourcesView from './system-monitor/ResourcesView.svelte';
  import type {
    ConnectionFilter,
    ConnectionSortKey,
    MonitorTab,
    ProcessFilter,
    ProcessSortKey,
  } from './system-monitor/types';

  function normalizeTab(value: string | null): MonitorTab {
    if (value === 'processes' || value === 'network') return value;
    return 'resources';
  }

  let currentTab = $state<MonitorTab>(normalizeTab(uiStore.targetSubTab));
  let currentUser = $state('unknown');

  // Overview Stats
  let stats = $state<any>(null);
  let smartReport = $state<SmartHealthReport | null>(null);
  let smartHealthLoaded = $state(false);
  let smartHealthLoading = $state(false);
  let smartFetchGeneration = 0;
  let cpuTemp = $state<number | null>(null);
  let cpuHistory = $state<number[]>(Array(40).fill(0));
  let ramHistory = $state<number[]>(Array(40).fill(0));
  let swapHistory = $state<number[]>(Array(40).fill(0));

  // Disk I/O
  let diskIoStats = $state<any[]>([]);
  let lastDiskIoTime = $state<number>(0);
  let lastDiskIoData = $state<any[]>([]);
  let diskIoSpeeds = $state<Record<string, { readSpeed: number, writeSpeed: number }>>({});
  let diskIoHistory = $state<Record<string, number[]>>({});

  // Network Live Traffic
  let networkTraffic = $state<any[]>([]);
  let lastNetworkTime = $state<number>(0);
  let lastNetworkData = $state<any[]>([]);
  let networkSpeeds = $state<Record<string, { rxSpeed: number, txSpeed: number }>>({});
  let networkInterfaces = $state<any[]>([]);

  // Active Connections
  let activeConnections = $state<any[]>([]);

  // Processes & Tree State
  let processes = $state<any[]>([]);
  let processSearch = $state(uiStore.processSearchQuery || '');

  $effect(() => {
    const target = uiStore.targetSubTab;
    if (
      target === 'processes' ||
      target === 'network' ||
      target === 'resources' ||
      target === 'overview'
    ) {
      currentTab = target === 'overview' ? 'resources' : target;
      // The tab request is one-shot; a later visit starts on the default tab.
      uiStore.targetSubTab = null;
    }
    if (uiStore.processSearchQuery !== undefined && uiStore.processSearchQuery !== null) {
      processSearch = uiStore.processSearchQuery;
      if (uiStore.processSearchQuery !== '') {
        currentTab = 'processes';
      }
    }
  });

  let isRefreshing = $state(false);
  let isPaused = $state(false);
  let lastUpdated = $state<Date | null>(null);
  let networkError = $state<string | null>(null);
  let processFilter = $state<ProcessFilter>('all');
  let connSortKey = $state<ConnectionSortKey | null>(null);
  let connSortAsc = $state<boolean>(true);
  let expandedTreePids = $state<Set<number>>(new Set([1]));

  // Polls can overlap when a scan is slow; one in flight per domain is enough.
  let statsInFlight = false;
  let processInFlight = false;
  let networkInFlight = false;

  // Process Inspector Drawer State
  let isProcessDrawerOpen = $state(false);
  let inspectedProcess = $state<any | null>(null);
  // Processes inspected before a parent/child jump, newest last.
  let inspectorTrail = $state<any[]>([]);
  let copiedCmd = $state(false);

  let inspectedParentProcess = $derived.by(() => {
    if (!inspectedProcess || !inspectedProcess.ppid) return null;
    return processes.find(p => p.pid === inspectedProcess.ppid) || null;
  });

  let inspectedChildProcesses = $derived.by(() => {
    if (!inspectedProcess) return [];
    return processes.filter(p => p.ppid === inspectedProcess.pid && p.pid !== inspectedProcess.pid);
  });

  function toggleTreeExpand(pid: number, e?: MouseEvent) {
    if (e) e.stopPropagation();
    const next = new Set(expandedTreePids);
    if (next.has(pid)) {
      next.delete(pid);
    } else {
      next.add(pid);
    }
    expandedTreePids = next;
  }

  function expandAllTree() {
    const allPids = new Set<number>();
    for (const p of processes) {
      allPids.add(p.pid);
    }
    expandedTreePids = allPids;
  }

  function collapseAllTree() {
    expandedTreePids = new Set();
  }

  let inspectedProcessPriority = $state(0);
  let renicing = $state(false);

  function openProcessInspector(proc: any, e?: MouseEvent, trail: any[] = []) {
    if (e) e.stopPropagation();
    inspectedProcess = proc;
    inspectedProcessPriority = 0;
    inspectorTrail = trail;
    isProcessDrawerOpen = true;
  }

  // Used when the inspector follows a parent/child link so the previous
  // process stays reachable through a breadcrumb and Back button.
  function navigateInspector(proc: any) {
    const trail = inspectedProcess ? [...inspectorTrail, inspectedProcess] : inspectorTrail;
    openProcessInspector(proc, undefined, trail);
  }

  function inspectorBack() {
    const previous = inspectorTrail[inspectorTrail.length - 1];
    if (previous) openProcessInspector(previous, undefined, inspectorTrail.slice(0, -1));
  }

  // Single permission rule for both signals and priority, shared by the row
  // menu and the inspector. `owned` comes from the backend (uid ownership);
  // PIDs <= 100 are protected there too. Rows without `owned` keep the legacy
  // behaviour and let the backend refuse.
  function canManageProcess(proc: any) {
    return !!proc && proc.owned !== false && proc.pid > 100;
  }

  function canSignalPid(pid?: number | null) {
    if (!pid || pid <= 100) return false;
    const target = processes.find((process) => process.pid === pid);
    return !target || canManageProcess(target);
  }

  async function applyRenice() {
    if (!inspectedProcess) return;
    if (!canManageProcess(inspectedProcess)) {
      uiStore.addToast(PROCESS_PERMISSION_HINT, 'error');
      return;
    }
    const priority = Number(inspectedProcessPriority);
    if (!isValidProcessPriority(priority)) {
      uiStore.addToast(
        `Priority must be an integer between ${PROCESS_PRIORITY_MIN} and ${PROCESS_PRIORITY_MAX}.`,
        'error'
      );
      return;
    }
    renicing = true;
    try {
      await invoke('renice_process', { pid: inspectedProcess.pid, priority });
      uiStore.addToast(`Adjusted priority for ${inspectedProcess.name} (PID ${inspectedProcess.pid}) to ${inspectedProcessPriority}`, 'success');
      statusStore.setLastCommand(`renice -n ${inspectedProcessPriority} -p ${inspectedProcess.pid}`, 0, true);
    } catch (e: any) {
      uiStore.addToast(e.toString(), 'error');
      statusStore.setLastCommand(`renice -n ${inspectedProcessPriority} -p ${inspectedProcess.pid}`, 1, false);
    } finally {
      renicing = false;
    }
  }

  let copiedPid = $state<number | null>(null);

  async function copyPid(pid: number) {
    try {
      await navigator.clipboard.writeText(pid.toString());
      copiedPid = pid;
      uiStore.addToast(`Copied PID ${pid} to clipboard`, 'info', 1500);
      setTimeout(() => {
        if (copiedPid === pid) copiedPid = null;
      }, 1800);
    } catch (err) {
      uiStore.handleError(err, 'Failed to copy PID');
    }
  }

  async function copyProcessCmdline(text: string) {
    try {
      await navigator.clipboard.writeText(text);
      copiedCmd = true;
      setTimeout(() => { copiedCmd = false; }, 2000);
      uiStore.addToast('Full command line copied to clipboard', 'info', 2000);
    } catch (err) {
      uiStore.handleError(err, 'Failed to copy command');
    }
  }

  async function sendProcessSignal(pid: number, signal: number, name: string) {
    if (pid <= 100) {
      uiStore.addToast(`PID ${pid} is a critical system process and cannot be signaled.`, 'warning');
      return;
    }
    const target = processes.find((process) => process.pid === pid);
    if (target && !canManageProcess(target)) {
      uiStore.addToast(PROCESS_PERMISSION_HINT, 'warning');
      return;
    }
    const deliver = async () => {
      try {
        const res: string = await invoke('kill_process', { pid, signal });
        uiStore.addToast(res, 'info');
        if (inspectedProcess && inspectedProcess.pid === pid && (signal === 15 || signal === 9)) {
          isProcessDrawerOpen = false;
        }
        forceRefresh();
      } catch (err) {
        uiStore.handleError(err, `Failed to send signal to PID ${pid}`);
      }
    };
    // Every termination path confirms here, whatever called it. Safe signals
    // (SIGHUP/SIGSTOP/SIGCONT) keep their current immediate behaviour.
    if (signal === 15 || signal === 9) {
      const details = target
        ? [target.user ? `user ${target.user}` : '', target.ppid ? `PPID ${target.ppid}` : '']
          .filter(Boolean)
          .join(', ')
        : '';
      const subject = `${name}${details ? ` (PID ${pid}, ${details})` : ` (PID ${pid})`}`;
      if (signal === 15) {
        uiStore.confirm(
          'Soft Terminate Process (SIGTERM)',
          `Send SIGTERM to ${subject}? The process is asked to terminate and may lose unsaved work.`,
          () => deliver(),
          true
        );
      } else {
        uiStore.confirm(
          'Force Kill Process (SIGKILL)',
          `Send SIGKILL to ${subject}? The process is terminated immediately and cannot save data.`,
          () => deliver(),
          true
        );
      }
      return;
    }
    await deliver();
  }

  function killProcessTree(parentPid: number, parentName: string) {
    const parent = processes.find((process) => process.pid === parentPid);
    if (parent && !canManageProcess(parent)) {
      uiStore.addToast(PROCESS_PERMISSION_HINT, 'warning');
      return;
    }
    const children = processes.filter(
      (process) => process.ppid === parentPid && process.pid !== parentPid && canManageProcess(process)
    );
    const totalCount = children.length + 1;
    uiStore.confirm(
      `Terminate Process Tree`,
      `Kill ${parentName} (PID ${parentPid}) and all ${children.length} child processes (${totalCount} processes total)?`,
      async () => {
        for (const child of children) {
          if (child.pid > 100) {
            try {
              await invoke('kill_process', { pid: child.pid, signal: 15 });
            } catch (_) {}
          }
        }
        if (parentPid > 100) {
          try {
            await invoke('kill_process', { pid: parentPid, signal: 15 });
            uiStore.addToast(`Terminated process tree (${totalCount} processes)`, 'success');
          } catch (e: any) {
            uiStore.handleError(e, `Failed to terminate PID ${parentPid}`);
          }
        }
        isProcessDrawerOpen = false;
        forceRefresh();
      },
      true
    );
  }

  // Context Menu State for Active Connections
  let contextMenu = $state<{
    x: number;
    y: number;
    open: boolean;
    conn: any | null;
  }>({ x: 0, y: 0, open: false, conn: null });

  // Context Menu State for Process Tree
  let procContextMenu = $state<{
    x: number;
    y: number;
    open: boolean;
    proc: any | null;
  }>({ x: 0, y: 0, open: false, proc: null });

  // Side Drawer details State
  let isDrawerOpen = $state(false);
  let selectedConnection = $state<any | null>(null);
  let detailedProcess = $state<any | null>(null);
  let loadingProcessDetails = $state(false);

  // Positioning, viewport clamping, keyboard navigation and dismissal are
  // owned by the shared ContextMenu component.
  function handleConnectionContextMenu(e: MouseEvent, conn: any) {
    e.preventDefault();
    e.stopPropagation();
    procContextMenu.open = false;
    contextMenu = { x: e.clientX, y: e.clientY, open: true, conn };
  }

  function handleProcContextMenu(e: MouseEvent, proc: any) {
    e.preventDefault();
    e.stopPropagation();
    contextMenu.open = false;
    procContextMenu = { x: e.clientX, y: e.clientY, open: true, proc };
  }

  let connectionMenuItems = $derived.by((): ContextMenuItem[] => {
    const conn = contextMenu.conn;
    if (!conn) return [];
    return [
      {
        label: 'Show Details',
        icon: TerminalSquare,
        action: () => openConnectionDetails(conn),
      },
      ...(conn.pid
        ? [
            { label: '', divider: true },
            {
              label: 'Kill Process',
              icon: Skull,
              color: 'var(--color-error)',
              danger: true,
              disabled: !canSignalPid(conn.pid),
              title: canSignalPid(conn.pid) ? 'Terminate the owning process' : PROCESS_PERMISSION_HINT,
              action: () => killProcess(conn.pid, conn.process_name),
            },
          ]
        : []),
    ];
  });

  let procMenuItems = $derived.by((): ContextMenuItem[] => {
    const p = procContextMenu.proc;
    if (!p) return [];
    const manageable = canManageProcess(p);
    return [
      {
        label: 'Inspect Details',
        icon: Activity,
        color: 'var(--color-accent)',
        action: () => openProcessInspector(p),
      },
      {
        label: 'Copy Name',
        icon: Copy,
        action: () => {
          void navigator.clipboard.writeText(p.name);
          uiStore.addToast(`Copied process name: ${p.name}`, 'info');
        },
      },
      {
        label: 'View Unit Logs in Journalctl',
        icon: TerminalSquare,
        color: 'var(--color-info)',
        action: () => {
          uiStore.jumpToJournalService(p.name);
          uiStore.setActiveTab('journal-logs');
        },
      },
      { label: '', divider: true },
      {
        label: 'Send SIGTERM (Terminate)',
        icon: Skull,
        color: 'var(--color-warning)',
        danger: true,
        disabled: !manageable,
        title: manageable ? 'Ask the process to terminate (SIGTERM)' : PROCESS_PERMISSION_HINT,
        action: () => { void sendProcessSignal(p.pid, 15, p.name); },
      },
      {
        label: 'Send SIGKILL (Force Kill)',
        icon: Skull,
        color: 'var(--color-error)',
        danger: true,
        disabled: !manageable,
        title: manageable ? 'Force the process to stop immediately (SIGKILL)' : PROCESS_PERMISSION_HINT,
        action: () => { void sendProcessSignal(p.pid, 9, p.name); },
      },
    ];
  });

  function handleConnectionKill(proc: any) {
    isDrawerOpen = false;
    killProcess(proc.pid, proc.name);
  }

  async function openConnectionDetails(conn: any) {
    selectedConnection = conn;
    isDrawerOpen = true;
    detailedProcess = null;
    if (conn.pid) {
      loadingProcessDetails = true;
      try {
        detailedProcess = await invoke<any | null>('get_process_details', { pid: conn.pid });
      } catch (err) {
        console.error("Error loading process details:", err);
      } finally {
        loadingProcessDetails = false;
      }
    }
  }

  // Timers
  let statsTimer: any;
  let topTimer: any;
  let networkTimer: any;
  let interfacesTimer: any;
  let processesTimer: any;

  function clearTimers() {
    clearInterval(statsTimer);
    clearInterval(topTimer);
    clearInterval(networkTimer);
    clearInterval(interfacesTimer);
    clearInterval(processesTimer);
  }

  // Enhanced monitoring state
  let consumerMetric = $state<'cpu' | 'mem'>('cpu');
  let connFilter = $state<ConnectionFilter>('all');
  let connSearch = $state('');

  // Top Consumers Derived
  let topConsumers = $derived.by(() => {
    if (!processes || processes.length === 0) return [];
    const sorted = [...processes].sort((a, b) =>
      consumerMetric === 'cpu'
        ? (b.cpu_percent || 0) - (a.cpu_percent || 0)
        : (b.mem_rss_mb || 0) - (a.mem_rss_mb || 0)
    );
    return sorted.slice(0, 5);
  });

  function openProcessByPid(pid: number) {
    processFilter = 'all';
    processSearch = String(pid);
    currentTab = 'processes';
  }

  function openAllProcesses() {
    processFilter = 'all';
    processSearch = '';
    currentTab = 'processes';
  }

  // Filtered Connections Derived
  let filteredConnections = $derived.by(() => {
    if (!activeConnections) return [];
    let list = activeConnections;

    if (connFilter === 'listen') {
      list = list.filter(c => c.state && c.state.toLowerCase().includes('listen'));
    } else if (connFilter === 'estab') {
      list = list.filter(c => c.state && (c.state.toLowerCase().includes('estab') || c.state.toLowerCase().includes('connected')));
    } else if (connFilter === 'external') {
      // The backend classifies the parsed remote host, including IPv6.
      list = list.filter(c => c.remote_is_external);
    }

    if (connSearch.trim()) {
      const q = connSearch.toLowerCase();
      list = list.filter(c =>
        (c.local_address && c.local_address.toLowerCase().includes(q)) ||
        (c.remote_address && c.remote_address.toLowerCase().includes(q)) ||
        (c.process_name && c.process_name.toLowerCase().includes(q)) ||
        (c.pid && c.pid.toString().includes(q)) ||
        (c.protocol && c.protocol.toLowerCase().includes(q))
      );
    }

    if (connSortKey) {
      const direction = connSortAsc ? 1 : -1;
      list = list.slice().sort((a, b) => {
        let result = 0;
        switch (connSortKey) {
          case 'protocol':
            result = (a.protocol || '').localeCompare(b.protocol || '');
            break;
          case 'local':
            result =
              (a.local_host || '').localeCompare(b.local_host || '') ||
              (a.local_port ?? 0) - (b.local_port ?? 0);
            break;
          case 'remote':
            result =
              (a.remote_host || '').localeCompare(b.remote_host || '') ||
              (a.remote_port ?? 0) - (b.remote_port ?? 0);
            break;
          case 'state':
            result = (a.state || '').localeCompare(b.state || '');
            break;
          case 'pid':
            result = (a.pid ?? 0) - (b.pid ?? 0);
            break;
          case 'process':
            result = (a.process_name || '').localeCompare(b.process_name || '');
            break;
        }
        if (result === 0) result = (a.local_address || '').localeCompare(b.local_address || '');
        return result * direction;
      });
    }
    return list;
  });

  let connListenCount = $derived(activeConnections.filter(c => c.state && c.state.toLowerCase().includes('listen')).length);
  let connEstabCount = $derived(activeConnections.filter(c => c.state && (c.state.toLowerCase().includes('estab') || c.state.toLowerCase().includes('connected'))).length);
  let connExternalCount = $derived(activeConnections.filter(c => c.remote_is_external).length);

  let connFilterOptions = $derived.by(
    (): FilterOption<ConnectionFilter>[] => [
      { id: 'all', label: 'All', count: activeConnections.length },
      { id: 'listen', label: 'Listen', count: connListenCount || undefined },
      { id: 'estab', label: 'Estab', count: connEstabCount || undefined },
      { id: 'external', label: 'External', count: connExternalCount || undefined }
    ]
  );

  function toggleConnSort(key: ConnectionSortKey) {
    if (connSortKey === key) {
      connSortAsc = !connSortAsc;
    } else {
      connSortKey = key;
      connSortAsc = true;
    }
  }

  // Processes matching the filter; the tree builder runs on this subset.
  let filteredProcesses = $derived.by(() => {
    switch (processFilter) {
      case 'mine':
        return processes.filter((process) => process.owned !== false);
      case 'system':
        return processes.filter((process) => process.owned === false);
      case 'high-cpu':
        return processes.filter((process) => process.cpu_percent >= HIGH_CPU_THRESHOLD);
      default:
        return processes;
    }
  });

  let processFilterOptions = $derived.by(
    (): FilterOption<ProcessFilter>[] => {
      const mine = processes.filter((p) => p.owned !== false).length;
      const system = processes.filter((p) => p.owned === false).length;
      const highCpu = processes.filter((p) => p.cpu_percent >= HIGH_CPU_THRESHOLD).length;
      return [
        { id: 'all', label: 'All', count: processes.length },
        { id: 'mine', label: 'Mine', count: mine || undefined },
        { id: 'system', label: 'System', count: system || undefined },
        {
          id: 'high-cpu',
          label: 'High CPU',
          count: highCpu || undefined,
          title: `Processes using at least ${HIGH_CPU_THRESHOLD}% CPU (${highCpu} found)`,
        }
      ];
    }
  );

  let statsError = $state<string | null>(null);

  async function pollStats() {
    if (statsInFlight) return;
    statsInFlight = true;
    try {
      const [sysStats, temp] = await Promise.all([
        invoke('get_system_stats'),
        invoke('get_cpu_temperature')
      ]);
      const next = sysStats as any;
      stats = next;
      cpuTemp = temp as number | null;
      statsError = null;
      lastUpdated = new Date();
      cpuHistory = [...cpuHistory.slice(1), next.cpu_percent];
      ramHistory = [...ramHistory.slice(1), next.ram_percent];
      swapHistory = [...swapHistory.slice(1), next.swap_percent];
    } catch (e) {
      statsError = e instanceof Error ? e.message : String(e);
    } finally {
      statsInFlight = false;
    }
    await fetchDiskIo();
  }

  async function pollInterfaces() {
    try {
      networkInterfaces = await invoke('get_network_interfaces');
    } catch (e) {
      // Interfaces change rarely; keep the last known list.
      console.warn('Could not refresh network interfaces', e);
    }
  }

  async function pollNetwork() {
    if (networkInFlight) return;
    networkInFlight = true;
    try {
      const results = await Promise.allSettled([
        fetchNetworkTraffic(),
        fetchActiveConnections()
      ]);
      const failed = results.find((result) => result.status === 'rejected');
      if (failed && failed.status === 'rejected') {
        networkError = failed.reason instanceof Error
          ? failed.reason.message
          : String(failed.reason);
      } else {
        networkError = null;
      }
      lastUpdated = new Date();
    } finally {
      networkInFlight = false;
    }
  }

  async function pollProcesses() {
    if (processInFlight) return;
    processInFlight = true;
    try {
      processes = await invoke('get_process_list');
      if (procSortSnapshot.size === 0) captureProcSortValues();
      lastUpdated = new Date();
    } catch (e) {
      // Keep the last list; a transient scan failure should not blank the table.
      console.warn('Could not refresh the process list', e);
    } finally {
      processInFlight = false;
    }
  }

  async function fetchDiskIo() {
    try {
      const newDiskIo: any[] = await invoke('get_disk_io_stats');
      const now = performance.now();
      if (lastDiskIoTime > 0 && lastDiskIoData.length > 0) {
        const deltaSec = (now - lastDiskIoTime) / 1000;
        let speeds: Record<string, { readSpeed: number, writeSpeed: number }> = {};
        for (const current of newDiskIo) {
          const prev = lastDiskIoData.find(d => d.device === current.device);
          if (prev) {
            const readSpeed = Math.max(0, (current.read_bytes - prev.read_bytes) / deltaSec);
            const writeSpeed = Math.max(0, (current.write_bytes - prev.write_bytes) / deltaSec);
            speeds[current.device] = { readSpeed, writeSpeed };
            
            const combinedSpeed = readSpeed + writeSpeed;
            if (!diskIoHistory[current.device]) {
              diskIoHistory[current.device] = Array(40).fill(0);
            }
            diskIoHistory[current.device] = [...diskIoHistory[current.device].slice(1), combinedSpeed];
          }
        }
        diskIoSpeeds = speeds;
      }
      lastDiskIoData = newDiskIo;
      lastDiskIoTime = now;
      diskIoStats = newDiskIo;
    } catch (e) {
      console.error(e);
    }
  }

  async function fetchNetworkTraffic() {
    const newTraffic: any[] = await invoke('get_network_traffic');
    const now = performance.now();
    if (lastNetworkTime > 0 && lastNetworkData.length > 0) {
      const deltaSec = (now - lastNetworkTime) / 1000;
      let speeds: Record<string, { rxSpeed: number, txSpeed: number }> = {};
      for (const current of newTraffic) {
        const prev = lastNetworkData.find(t => t.interface === current.interface);
        if (prev) {
          const rxDiff = current.rx_bytes - prev.rx_bytes;
          const txDiff = current.tx_bytes - prev.tx_bytes;
          speeds[current.interface] = {
            rxSpeed: Math.max(0, rxDiff / deltaSec),
            txSpeed: Math.max(0, txDiff / deltaSec)
          };
        }
      }
      networkSpeeds = speeds;
    }
    lastNetworkData = newTraffic;
    lastNetworkTime = now;
    networkTraffic = newTraffic;
  }

  async function fetchActiveConnections() {
    activeConnections = await invoke('get_active_connections');
  }

  function restartTimers() {
    clearTimers();
    if (isPaused || uiStore.isThrottled) return;
    if (currentTab === 'resources') {
      // Stats are cheap; the process list is only needed for Top Consumers and
      // is scanned less often.
      pollStats();
      pollProcesses();
      statsTimer = setInterval(pollStats, 2000);
      topTimer = setInterval(pollProcesses, 6000);
    } else if (currentTab === 'network') {
      pollInterfaces();
      pollNetwork();
      interfacesTimer = setInterval(pollInterfaces, 15000);
      networkTimer = setInterval(pollNetwork, 3000);
    } else if (currentTab === 'processes') {
      pollProcesses();
      processesTimer = setInterval(pollProcesses, 3000);
    }
  }

  function handleVisibilityChange() {
    if (uiStore.isThrottled) {
      clearTimers();
    } else {
      restartTimers();
    }
  }

  $effect(() => {
    // React to tab switch, pause toggle, or window focus/visibility changes
    const _throttled = uiStore.isThrottled;
    const _tab = currentTab;
    const _paused = isPaused;
    restartTimers();
  });

  $effect(() => {
    const adminOn = statusStore.adminMode.on;
    const decision = smartHealthGate(adminOn, smartHealthLoaded);
    smartHealthLoaded = decision.loaded;
    if (!adminOn) {
      // Invalidate any in-flight request and hide stale results.
      smartFetchGeneration += 1;
      smartHealthLoading = false;
      smartReport = null;
      return;
    }
    if (decision.fetch) {
      void loadSmartHealth();
    }
  });

  async function loadSmartHealth() {
    const generation = ++smartFetchGeneration;
    smartHealthLoading = true;
    try {
      const report = await invoke<SmartHealthReport>('get_smart_health');
      if (generation !== smartFetchGeneration || !statusStore.adminMode.on) return;
      smartReport = report;
    } catch {
      if (generation !== smartFetchGeneration || !statusStore.adminMode.on) return;
      smartReport = {
        disks: [],
        errors: [{ disk_path: 'SMART scan', error: 'SMART health could not be loaded' }],
      };
    } finally {
      if (generation === smartFetchGeneration) smartHealthLoading = false;
    }
  }

  onMount(async () => {
    document.addEventListener('visibilitychange', handleVisibilityChange);
    try {
      currentUser = await invoke('get_current_user');
      const history: any[] = await invoke('get_system_stats_history');
      if (history && history.length > 0) {
        const padHistory = (values: number[]) =>
          values.length < 40
            ? [...Array(40 - values.length).fill(0), ...values]
            : values.slice(-40);
        cpuHistory = padHistory(history.map((sample) => sample.cpu_percent));
        ramHistory = padHistory(history.map((sample) => sample.ram_percent));
        swapHistory = padHistory(history.map((sample) => sample.swap_percent));
      }
    } catch(e) {
      console.error(e);
    }
  });

  onDestroy(() => {
    clearTimers();
    document.removeEventListener('visibilitychange', handleVisibilityChange);
  });

  // Filter out unused network interfaces
  const activeInterfaces = $derived(
    networkTraffic.filter(iface => {
      if (iface.interface === 'lo') return false;
      const meta = networkInterfaces.find(ni => ni.name === iface.interface);
      if (!meta) {
        const speeds = networkSpeeds[iface.interface];
        return speeds && (speeds.rxSpeed > 0 || speeds.txSpeed > 0);
      }
      return meta.is_up && (meta.ip4 || meta.ip6 || (networkSpeeds[iface.interface] && (networkSpeeds[iface.interface].rxSpeed > 0 || networkSpeeds[iface.interface].txSpeed > 0)));
    })
  );

  // Idle interfaces (virtual NICs, bridges) are dropped so the card row stays
  // short; when nothing is moving we fall back to the full list rather than
  // showing an empty strip.
  const busyInterfaces = $derived(
    activeInterfaces.filter((iface) => {
      const speeds = networkSpeeds[iface.interface];
      return !!speeds && (speeds.rxSpeed > 0 || speeds.txSpeed > 0);
    })
  );
  const shownInterfaces = $derived(busyInterfaces.length > 0 ? busyInterfaces : activeInterfaces);

  function killProcess(pid: number, name: string, signal: number = 15) {
    const signalLabel = signal === 9 ? 'SIGKILL (Force Kill)' : (signal === 1 ? 'SIGHUP (Reload)' : 'SIGTERM (Terminate)');
    uiStore.confirm(
      `Confirm Signal ${signalLabel}`,
      `Send ${signalLabel} to process ${name} (PID ${pid})?`,
      async () => {
        try {
          const res = await invoke('kill_process', { pid, signal });
          statusStore.setLastCommand(`kill -${signal} ${pid}`, 0, true);
          uiStore.addToast(res as string, 'success');
          pollProcesses();
        } catch (e: any) {
          statusStore.setLastCommand(`kill -${signal} ${pid}`, 1, false);
          uiStore.addToast(e.toString(), 'error');
        }
      },
      signal === 9
    );
  }

  // Process Sorting State
  let procSortKey = $state<ProcessSortKey>('pid');
  let procSortAsc = $state<boolean>(true);
  // Sort values are captured when a column is chosen. Live polling then keeps
  // rows in place instead of moving them under the cursor as CPU/MEM change.
  let procSortSnapshot = $state<Map<number, string | number>>(new Map());

  function processSortValue(proc: any, key: ProcessSortKey): string | number {
    switch (key) {
      case 'pid': return proc.pid;
      case 'name': return proc.name || '';
      case 'user': return proc.user || '';
      case 'cpu': return proc.cpu_percent || 0;
      case 'mem': return proc.mem_percent || 0;
      case 'rss': return proc.mem_rss_mb || 0;
    }
  }

  function captureProcSortValues() {
    procSortSnapshot = new Map(
      processes.map((proc) => [proc.pid, processSortValue(proc, procSortKey)])
    );
  }

  function toggleProcSort(key: ProcessSortKey) {
    if (procSortKey === key) {
      procSortAsc = !procSortAsc;
    } else {
      procSortKey = key;
      procSortAsc = key === 'pid' || key === 'name' || key === 'user';
    }
    captureProcSortValues();
  }

  // Build parent-child process hierarchy for Tree View
  let treeVisibleProcesses = $derived.by(() => {
    const search = processSearch.toLowerCase().trim();
    // Filtering happens before the tree is built: a hidden parent simply makes
    // its visible children roots instead of leaving them unreachable.
    const source = filteredProcesses;

    // Map of all processes
    const map = new Map<number, any>();
    for (const p of source) {
      map.set(p.pid, p);
    }

    // Tree-aware sorting function. Values frozen at sort-selection time keep
    // the order stable across live refreshes; new PIDs use their current value.
    function sortProcs(arr: any[]) {
      return arr.slice().sort((a, b) => {
        const aValue = procSortSnapshot.get(a.pid) ?? processSortValue(a, procSortKey);
        const bValue = procSortSnapshot.get(b.pid) ?? processSortValue(b, procSortKey);
        const cmp = typeof aValue === 'string' || typeof bValue === 'string'
          ? String(aValue).localeCompare(String(bValue))
          : (aValue as number) - (bValue as number);
        return (procSortAsc ? cmp : -cmp) || a.pid - b.pid;
      });
    }

    // Map parent PID -> list of child processes
    const childrenMap = new Map<number, any[]>();
    let roots: any[] = [];

    for (const p of source) {
      const parentId = p.ppid;
      if (parentId && map.has(parentId) && parentId !== p.pid) {
        if (!childrenMap.has(parentId)) childrenMap.set(parentId, []);
        childrenMap.get(parentId)!.push(p);
      } else {
        roots.push(p);
      }
    }

    roots = sortProcs(roots);

    // If searching, identify matching PIDs and their ancestor chain
    let matchingPids = new Set<number>();
    let matchingAncestorPids = new Set<number>();

    if (search) {
      for (const p of source) {
        const matches = p.name.toLowerCase().includes(search) ||
          p.pid.toString().includes(search) ||
          (p.cmdline && p.cmdline.toLowerCase().includes(search)) ||
          (p.user && p.user.toLowerCase().includes(search));
        
        if (matches) {
          matchingPids.add(p.pid);
          let curr = p;
          while (curr.ppid && map.has(curr.ppid) && curr.ppid !== curr.pid) {
            matchingAncestorPids.add(curr.ppid);
            curr = map.get(curr.ppid)!;
          }
        }
      }
    }

    const result: Array<{ 
      process: any; 
      depth: number; 
      hasChildren: boolean; 
      childrenCount: number; 
      isExpanded: boolean;
    }> = [];

    function walk(proc: any, depth: number) {
      if (search && !matchingPids.has(proc.pid) && !matchingAncestorPids.has(proc.pid)) {
        return;
      }

      const rawChildren = childrenMap.get(proc.pid) || [];
      const children = sortProcs(rawChildren);
      const hasChildren = children.length > 0;
      const isExpanded = search ? (matchingAncestorPids.has(proc.pid) || expandedTreePids.has(proc.pid)) : expandedTreePids.has(proc.pid);

      result.push({ 
        process: proc, 
        depth, 
        hasChildren, 
        childrenCount: children.length, 
        isExpanded 
      });

      if (hasChildren && isExpanded) {
        for (const child of children) {
          walk(child, depth + 1);
        }
      }
    }

    for (const root of roots) {
      walk(root, 0);
    }

    return result;
  });

  // Virtual Scrolling State for Process Table
  let procScrollTop = $state(0);
  let procContainerHeight = $state(600);
  const PROC_OVERSCAN = 15;

  // Rows contain two lines (name + command). These heights match the table
  // density CSS; the row sets its own height so the virtualizer stays in sync.
  let procRowHeight = $derived(
    uiStore.tableDensity === 'compact' ? 34 : (uiStore.tableDensity === 'spacious' ? 57 : 44)
  );
  let totalProcCount = $derived(treeVisibleProcesses.length);

  let procStartIndex = $derived.by(() => {
    if (totalProcCount <= 40) return 0;
    const raw = Math.floor(procScrollTop / procRowHeight) - PROC_OVERSCAN;
    return Math.max(0, Math.min(raw, Math.max(0, totalProcCount - 1)));
  });

  let procVisibleCount = $derived.by(() => {
    if (totalProcCount <= 40) return totalProcCount;
    return Math.ceil(procContainerHeight / procRowHeight) + 2 * PROC_OVERSCAN;
  });

  let procEndIndex = $derived(
    totalProcCount <= 40
      ? totalProcCount
      : Math.min(totalProcCount, procStartIndex + procVisibleCount)
  );

  let visibleProcesses = $derived(
    totalProcCount <= 40
      ? treeVisibleProcesses
      : treeVisibleProcesses.slice(procStartIndex, procEndIndex)
  );

  let procTopPadding = $derived(totalProcCount <= 40 ? 0 : procStartIndex * procRowHeight);
  let procBottomPadding = $derived(totalProcCount <= 40 ? 0 : Math.max(0, (totalProcCount - procEndIndex) * procRowHeight));

  function handleProcessScroll(e: Event) {
    const target = e.currentTarget as HTMLElement;
    if (target) {
      procScrollTop = target.scrollTop;
      procContainerHeight = target.clientHeight || 600;
    }
  }

  async function forceRefresh() {
    // the header button spins/pulses off this flag — without it the refresh
    // looked like a dead click
    isRefreshing = true;
    try {
      if (currentTab === 'resources') {
        await Promise.all([pollStats(), pollProcesses()]);
        if (statusStore.adminMode.on) {
          void loadSmartHealth();
        }
      } else if (currentTab === 'network') {
        await Promise.all([pollInterfaces(), pollNetwork()]);
      } else {
        await pollProcesses();
      }
    } finally {
      isRefreshing = false;
    }
  }
</script>

<div class="module-page">
  <PageHeader title="Monitoring" subtitle="Real-time system health and process management.">
    <TabGroup size="sm"
      tabs={[
        { id: 'resources', label: 'Resources' },
        { id: 'network', label: 'Network', count: activeConnections.length },
        { id: 'processes', label: 'Processes', count: processes.length }
      ]}
      bind:activeTab={currentTab}
      style="margin-right: 8px;"
    />
    <span class="live-status" title="Polling state and the last successful update">
      <span class="live-dot" class:paused={isPaused}></span>
      {isPaused ? 'Paused' : 'Live'}
      {#if lastUpdated}
        <span class="live-time">· {lastUpdated.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit', second: '2-digit' })}</span>
      {/if}
    </span>
    <div style="display:flex; gap: 8px;">
      <Button size="sm" onclick={() => isPaused = !isPaused} variant={isPaused ? 'primary' : 'ghost'}>
        {#if isPaused}
          <Play size={14} style="margin-right: 4px;" /> Resume
        {:else}
          <Pause size={14} style="margin-right: 4px;" /> Pause
        {/if}
      </Button>
      <button class="header-refresh-btn" onclick={forceRefresh} disabled={isRefreshing}>
        <RefreshCw size={14} class={isRefreshing ? 'animate-spin-slow' : ''} />
        Refresh
      </button>
    </div>
  </PageHeader>

  <div class="page-content">
    {#if currentTab === 'resources'}
      <ResourcesView
        {stats}
        {statsError}
        {cpuTemp}
        {cpuHistory}
        {ramHistory}
        {swapHistory}
        bind:consumerMetric
        {topConsumers}
        {diskIoStats}
        {diskIoSpeeds}
        {diskIoHistory}
        adminModeOn={statusStore.adminMode.on}
        {smartHealthLoading}
        {smartReport}
        onretry={() => pollStats()}
        onopenallprocesses={openAllProcesses}
        onopenprocessbypid={openProcessByPid}
      />
    {/if}

    {#if currentTab === 'network'}
      <NetworkView
        {networkError}
        {shownInterfaces}
        {networkInterfaces}
        {networkSpeeds}
        {filteredConnections}
        bind:connFilter
        {connFilterOptions}
        bind:connSearch
        {connSortKey}
        {connSortAsc}
        onretry={() => pollNetwork()}
        onsort={toggleConnSort}
        onopenconnection={openConnectionDetails}
        oncontextmenu={handleConnectionContextMenu}
        {canSignalPid}
        onkillprocess={killProcess}
      />
    {/if}

    {#if currentTab === 'processes'}
      <ProcessesView
        bind:processSearch
        bind:processFilter
        {processFilterOptions}
        {visibleProcesses}
        treeVisibleCount={treeVisibleProcesses.length}
        filteredProcessCount={filteredProcesses.length}
        loadedProcessCount={processes.length}
        {procSortKey}
        {procSortAsc}
        {procTopPadding}
        {procBottomPadding}
        {procRowHeight}
        {currentUser}
        {copiedPid}
        onsort={toggleProcSort}
        onexpandall={expandAllTree}
        oncollapseall={collapseAllTree}
        onprocessscroll={handleProcessScroll}
        ontoggletree={toggleTreeExpand}
        oncontextmenu={handleProcContextMenu}
        oninspect={openProcessInspector}
        oncopy_pid={copyPid}
        canmanageprocess={canManageProcess}
        onsignal={sendProcessSignal}
      />
    {/if}
  </div>
</div>

<ContextMenu
  bind:isOpen={contextMenu.open}
  x={contextMenu.x}
  y={contextMenu.y}
  title={contextMenu.conn?.process_name || 'Connection'}
  subtitle={contextMenu.conn ? `${(contextMenu.conn.protocol || '').toUpperCase()} · ${contextMenu.conn.local_address || ''}` : ''}
  items={connectionMenuItems}
/>

<ContextMenu
  bind:isOpen={procContextMenu.open}
  x={procContextMenu.x}
  y={procContextMenu.y}
  title={procContextMenu.proc?.name || 'Process'}
  badge={procContextMenu.proc
    ? { text: `PID ${procContextMenu.proc.pid}`, variant: 'info' }
    : undefined}
  minWidth="230px"
  items={procMenuItems}
/>

<ConnectionDetailsDrawer
  bind:isOpen={isDrawerOpen}
  {selectedConnection}
  {detailedProcess}
  {loadingProcessDetails}
  onkill={handleConnectionKill}
/>

<ProcessInspectorDrawer
  bind:isOpen={isProcessDrawerOpen}
  process={inspectedProcess}
  trail={inspectorTrail}
  parentProcess={inspectedParentProcess}
  childProcesses={inspectedChildProcesses}
  {copiedCmd}
  bind:priority={inspectedProcessPriority}
  {renicing}
  onback={inspectorBack}
  onnavigate={navigateInspector}
  onkilltree={killProcessTree}
  canmanageprocess={canManageProcess}
  onsignal={sendProcessSignal}
  onapplyrenice={applyRenice}
  oncopycmd={copyProcessCmdline}
/>

<style>/* Base Layout */ .module-page {
    display: flex;
    flex-direction: column;
    height: 100%;
    width: 100%;
    overflow: hidden;
  }.page-content {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 2px 8px 6px 8px;
    overflow: hidden;
  }.live-status {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    margin-right: 10px;
    font-size: 11px;
    color: var(--color-text-muted);
    white-space: nowrap;
  }
  .live-dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--color-success);
    box-shadow: 0 0 0 3px rgba(34, 197, 94, 0.12);
  }
  .live-dot.paused {
    background: var(--color-warning);
    box-shadow: 0 0 0 3px rgba(245, 158, 11, 0.12);
  }
  .live-time {
    font-family: var(--font-mono);
  }
  @media (max-width: 1100px) {
    .live-status {
      display: none;
    }
  }
  :global(.monitor-load-error) {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: 8px 12px;
    background: var(--color-error-muted);
    border: 1px solid var(--color-border);
    border-left: 3px solid var(--color-error);
    border-radius: 8px;
    color: var(--color-error);
    font-size: 12px;
  }
  :global(.monitor-panel) {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
  }
  :global(.panel-scroll) {
    flex: 1;
    /* No inner scrollbar: the column above owns scrolling, and an overflow box
       has a min-content size of 0, which would collapse the grid row. */
    overflow: visible;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
</style>
