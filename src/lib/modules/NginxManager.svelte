<script lang="ts">
  import SearchBar from '../components/ui/SearchBar.svelte';
  import FilterChips from '../components/ui/FilterChips.svelte';
  import Select from '../components/ui/Select.svelte';
  import TabGroup from '../components/ui/TabGroup.svelte';
  import { untrack } from 'svelte';
  import { tableFeatures } from '../actions/tableFeatures';
  import Button from '../components/ui/Button.svelte';
  import Input from '../components/ui/Input.svelte';
  import Card from '../components/ui/Card.svelte';
  import Badge from '../components/ui/Badge.svelte';
  import Table from '../components/ui/Table.svelte';
  import Toggle from '../components/ui/Toggle.svelte';
  import DatePicker from '../components/ui/DatePicker.svelte';
  import ContextMenu from '../components/ui/ContextMenu.svelte';
  import EmptyState from '../components/ui/EmptyState.svelte';

  import { invoke } from '@tauri-apps/api/core';
  import { open as openDialog } from '@tauri-apps/plugin-dialog';
  import { 
    Server, Activity, Globe, FileCode, FolderOpen, FileText, Shield, 
    Play, Square, RotateCcw, RefreshCw, CheckCircle, XCircle, AlertTriangle, ShieldAlert,
    Plus, Trash2, Eye, EyeOff, Upload, FolderPlus, Edit3, Download, Copy, ListFilter, 
    ChevronRight, ChevronDown, Lock, Clock, ArchiveRestore, Save, BarChart2, 
    TerminalSquare, Filter, Search, Sparkles, Bot, Zap, TrendingUp, Radio, HardDrive, Compass, Layers, PieChart, ArrowUpRight, WrapText
  } from '@lucide/svelte';
  import type { LucideIcon } from '@lucide/svelte';
  import { uiStore } from '../stores/ui.svelte.ts';
  import { statusStore } from '../stores/status.svelte.ts';
  import { aiStore } from '../stores/aiStore.svelte.ts';
  import PageHeader from '../components/PageHeader.svelte';
  import SideDrawer from '../components/SideDrawer.svelte';
  import KebabMenu from '../components/KebabMenu.svelte';
  import ConfigDiffModal from '../components/ConfigDiffModal.svelte';
  import { portal } from '../actions/portal.ts';

    import NginxOverviewTab from './nginx/NginxOverviewTab.svelte';
  import NginxSitesTab from './nginx/NginxSitesTab.svelte';
  import NginxEditorTab from './nginx/NginxEditorTab.svelte';
  import NginxWwwTab from './nginx/NginxWwwTab.svelte';
  import NginxLogsTab from './nginx/NginxLogsTab.svelte';
  import NginxAnalyticsTab from './nginx/NginxAnalyticsTab.svelte';
  import NginxSslTab from './nginx/NginxSslTab.svelte';
  import { extractLocalProxyPort, extractPm2Port } from './pm2/pm2Format';
  import type {
    NewSiteConfig,
    NginxBackup,
    NginxConfigFile,
    NginxDiffLine,
    NginxInstallInfo,
    NginxLogAnalytics,
    NginxServiceAction,
    NginxServiceActionItem,
    NginxServiceStatus,
    NginxSite,
    NginxSiteSortKey,
    NginxStats,
    NginxTab,
    NginxTestResult,
    ParsedLogEntry,
    Pm2ProxyItem,
    SslCert,
    WwwEntry,
  } from './nginx/types';

  let aiNginxPrompt = $state('');
  let showAiNginxPromptBox = $state(false);

  function triggerAiNginxGen() {
    if (!aiNginxPrompt.trim()) return;
    aiStore.generateNginxRule(aiNginxPrompt);
    showAiNginxPromptBox = false;
    aiNginxPrompt = '';
  }

  // ─── State ────────────────────────────────────────────────────────────────

  let activeTab = $state<NginxTab>(
    uiStore.targetSubTab && ['overview', 'sites', 'editor', 'www', 'logs', 'analytics', 'ssl'].includes(uiStore.targetSubTab)
      ? (uiStore.targetSubTab as NginxTab)
      : 'overview'
  );
  if (uiStore.targetSubTab && ['overview', 'sites', 'editor', 'www', 'logs', 'analytics', 'ssl'].includes(uiStore.targetSubTab)) {
    uiStore.targetSubTab = null;
  }
  let installInfo = $state<NginxInstallInfo | null>(null);
  let loading = $state(true);
  let hasCertbot = $state(false);

  // Proxy Wizard
  let showProxyWizard = $state(false);
  let proxyConfig = $state({ domain: '', target_ip: '127.0.0.1', target_port: '8080', enable_websockets: false });
  let proxyLoading = $state(false);
  let proxyConfigTouched = $state({
    domain: false,
    target_ip: false,
    target_port: false
  });

  let proxyConfigErrors = $derived.by(() => {
    const errors: Record<string, string> = {};

    // Domain name
    const d = proxyConfig.domain.trim();
    if (!d) {
      errors.domain = 'Domain name is required.';
    } else if (/\s/.test(d)) {
      errors.domain = 'Domain name cannot contain spaces.';
    } else if (!/^[a-zA-Z0-9]([a-zA-Z0-9-]{0,61}[a-zA-Z0-9])?(\.[a-zA-Z0-9]([a-zA-Z0-9-]{0,61}[a-zA-Z0-9])?)*$/.test(d) && d !== 'localhost') {
      errors.domain = 'Invalid domain format (e.g. app.example.com, myapp.local).';
    }

    // Target IP / Host
    const tip = proxyConfig.target_ip.trim();
    if (!tip) {
      errors.target_ip = 'Target IP or hostname is required.';
    } else if (/\s/.test(tip)) {
      errors.target_ip = 'Target IP/host cannot contain spaces.';
    }

    // Target Port
    const tport = proxyConfig.target_port.trim();
    if (!tport) {
      errors.target_port = 'Target port is required.';
    } else {
      const p = parseInt(tport, 10);
      if (isNaN(p) || p < 1 || p > 65535 || String(p) !== tport) {
        errors.target_port = 'Port must be an integer between 1 and 65535.';
      }
    }

    return errors;
  });

  let isProxyConfigValid = $derived(
    !proxyConfigErrors.domain && !proxyConfigErrors.target_ip && !proxyConfigErrors.target_port
  );

  let pm2ProcessesForProxy = $state<Pm2ProxyItem[]>([]);
  let loadingPm2Processes = $state(false);
  let pm2LoadedOnce = false;

  function extractPortFromPm2(p: Pm2ProxyItem): string {
    return extractPm2Port(p) ?? '3000';
  }

  function findPm2ForProxy(target: string): Pm2ProxyItem | null {
    const port = extractLocalProxyPort(target);
    if (!port) return null;
    return pm2ProcessesForProxy.find((p) => extractPm2Port(p) === port) ?? null;
  }

  function jumpToPm2Process(proc: Pm2ProxyItem) {
    uiStore.navigateTo('pm2-manager', 'fleet', { pmId: proc.pm_id });
  }

  async function fetchPm2ProcessesForProxy() {
    loadingPm2Processes = true;
    try {
      const list = await invoke<any[]>('pm2_list_processes');
      pm2ProcessesForProxy = list.map(p => ({
        pm_id: p.pm_id,
        name: p.name,
        status: p.status,
        pid: p.pid,
        script_path: p.script_path,
        args: p.args,
        env_vars: p.env_vars
      }));
    } catch {
      pm2ProcessesForProxy = [];
    } finally {
      loadingPm2Processes = false;
      pm2LoadedOnce = true;
    }
  }

  function linkPm2AppToProxy(p: Pm2ProxyItem) {
    const port = extractPortFromPm2(p);
    proxyConfig.domain = `${p.name}.local`;
    proxyConfig.target_ip = '127.0.0.1';
    proxyConfig.target_port = port;
    proxyConfig.enable_websockets = true;
    uiStore.addToast(`Auto-configured proxy for PM2 '${p.name}' (Port ${port})`, 'info');
  }

  $effect(() => {
    if (uiStore.targetSubTab && ['overview', 'sites', 'editor', 'www', 'logs', 'analytics', 'ssl'].includes(uiStore.targetSubTab)) {
      activeTab = uiStore.targetSubTab as any;
      uiStore.targetSubTab = null;
    }
  });

  $effect(() => {
    if (uiStore.navigationPayload && uiStore.activeTab === 'nginx-manager') {
      const payload = uiStore.navigationPayload;
      if (payload.initialDomain) {
        showProxyWizard = true;
        proxyConfig.domain = payload.initialDomain;
        if (payload.targetIp) proxyConfig.target_ip = payload.targetIp;
        if (payload.targetPort) proxyConfig.target_port = payload.targetPort;
      }
      uiStore.navigationPayload = null;
    }
  });

  $effect(() => {
    if (showProxyWizard || (activeTab === 'sites' && !pm2LoadedOnce)) {
      fetchPm2ProcessesForProxy();
    }
  });

  // Analytics
  let analyticsData = $state<NginxLogAnalytics | null>(null);
  let analyticsLoading = $state(false);
  let analyticsLogFile = $state('/var/log/nginx/access.log');
  let analyticsFull = $state(false);
  let analyticsUpdatedAt = $state('');

  // Overview
  let serviceStatus = $state<NginxServiceStatus | null>(null);
  let testResult = $state<NginxTestResult | null>(null);
  let stats = $state<NginxStats | null>(null);
  let statsLoading = $state(false);
  let serviceLoading = $state(false);
  const nginxServiceActions: NginxServiceActionItem[] = [
    { action: 'start', label: 'Start', danger: false, icon: Play },
    { action: 'stop', label: 'Stop', danger: true, icon: Square },
    { action: 'restart', label: 'Restart', danger: false, icon: RotateCcw },
    { action: 'reload', label: 'Reload', danger: false, icon: RefreshCw },
  ];
  let testLoading = $state(false);

  // Sites
  let sites = $state<NginxSite[]>([]);
  let sitesError = $state<string | null>(null);
  let sitesLoading = $state(false);
  let showNewSiteForm = $state(false);
  let newSite = $state<NewSiteConfig>({
    server_name: '', root_dir: '/var/www/html', port: 80,
    is_proxy: false, proxy_url: '', index_file: 'index.html',
    enable_404: true, enable_50x: true,
  });
  let newSiteLoading = $state(false);
  let toggleLoadingFor = $state<string>('');

  // Site Context for Logs / Analytics
  let activeSiteContext = $state<NginxSite | null>(null);

  const detectedOverviewPorts = $derived.by(() => {
    const portSet = new Set<string>();
    for (const s of sites) {
      if (s.ports && s.ports.length > 0) {
        for (const p of s.ports) portSet.add(p);
      } else {
        portSet.add('80');
      }
    }
    return Array.from(portSet);
  });

  const totalProxiesCount = $derived.by(() => {
    let count = 0;
    for (const s of sites) {
      if (s.proxies) count += s.proxies.length;
    }
    return count;
  });

  // Site Drawer States
  let showInspectDrawer = $state(false);
  let inspectingSite = $state<NginxSite | null>(null);
  let inspectingContent = $state('');
  let inspectingLoading = $state(false);
  let inspectWrapLines = $state(false);

  let showCloneDrawer = $state(false);
  let cloningSite = $state<NginxSite | null>(null);
  let cloneNewName = $state('');
  let cloneNewDomain = $state('');
  let cloneLoading = $state(false);

  let showSslIssueDrawer = $state(false);
  let sslIssueSite = $state<NginxSite | null>(null);
  let sslIssueDomain = $state('');
  let sslIssueEmail = $state('');
  let sslIssueLoading = $state(false);

  // Config Editor
  let configs = $state<NginxConfigFile[]>([]);
  let selectedConfig = $state<NginxConfigFile | null>(null);
  let configLoadToken = 0;
  let editorContent = $state('');
  let savedContent = $state('');
  let editorLoading = $state(false);
  let configSaving = $state(false);
  let showDiff = $state(false);
  let showConfigDiffModal = $state(false);
  let wordWrap = $state(true);
  let backups = $state<NginxBackup[]>([]);
  let showBackups = $state(false);
  let backupsLoading = $state(false);

  // WWW browser
  let wwwEntries = $state<WwwEntry[]>([]);
  let wwwLoading = $state(false);
  let expandedPaths = $state<Set<string>>(new Set());
  let selectedWwwEntry = $state<WwwEntry | null>(null);
  let wwwFileContent = $state('');
  let wwwFileLoading = $state(false);
  let wwwWrapLines = $state(false);
  let renamingEntry = $state<WwwEntry | null>(null);
  let renameValue = $state('');
  let newDirParent = $state('');
  let newDirName = $state('');
  let showNewDirForm = $state(false);

  // Logs
  let logFiles = $state<string[]>([]);
  let selectedLog = $state('');
  let logContent = $state('');
  let logError = $state<string | null>(null);
  let logLoading = $state(false);
  let logFilter = $state('');
  let logAutoRefresh = $state(false);
  let logInterval: ReturnType<typeof setInterval> | null = null;
  let logViewMode = $state<'structured' | 'raw'>('structured');
  let rawWrap = $state(true);

  /** Thin severity accent for raw lines — the text itself stays untouched. */
  function rawLineSeverity(line: string): string {
    if (/\[(error|crit|emerg|alert)\]/.test(line)) return 'sev-5';
    if (/\[warn\]/.test(line)) return 'sev-4';
    const status = line.match(/"\s+(\d{3})\s+/);
    if (status) {
      const code = Number(status[1]);
      if (code >= 500) return 'sev-5';
      if (code >= 400) return 'sev-4';
    }
    return '';
  }

  /** The first error-level line of an `nginx -t` output — what an admin needs at a glance. */
  function firstTestError(output: string): string {
    return output.split('\n').map((line) => line.trim()).find((line) => rawLineSeverity(line) === 'sev-5') ?? '';
  }

  let logStatusFilter = $state<'all' | '2xx' | '3xx' | '4xx' | '5xx'>('all');
  let timeRange = $state('all');
  let customStartDate = $state('');
  let customStartTime = $state('00:00');
  let customEndDate = $state('');
  let customEndTime = $state('23:59');
  let showCustomPopover = $state(false);
  let popoverContainer = $state<HTMLDivElement | null>(null);

  function formatDateLabel(dateStr: string) {
    if (!dateStr) return '';
    const parts = dateStr.split('-');
    if (parts.length === 3) {
      return `${parts[1]}/${parts[2]}/${parts[0]}`; // MM/DD/YYYY
    }
    return dateStr;
  }

  let customRangeLabel = $derived(
    customStartDate
      ? `${formatDateLabel(customStartDate)} - ${formatDateLabel(customEndDate || customStartDate)}`
      : 'Custom Range...'
  );

  function handleRangeChange() {
    if (timeRange === 'custom') {
      setTimeout(() => { showCustomPopover = true; }, 0);
    } else {
      showCustomPopover = false;
    }
  }

  function getCustomStart(): Date | null {
    if (timeRange !== 'custom' || !customStartDate) return null;
    return new Date(`${customStartDate}T${customStartTime || '00:00'}:00`);
  }

  function getCustomEnd(): Date | null {
    if (timeRange !== 'custom' || !customEndDate) return null;
    return new Date(`${customEndDate}T${customEndTime || '23:59'}:59`);
  }

  let expandedLogIndex = $state<number | null>(null);

  function parseLogDate(rawTime: string): Date | null {
    if (!rawTime) return null;
    try {
      // Access log: "17/Aug/2026:13:40:00 +0300"
      const accessMatch = rawTime.match(/^(\d{1,2})\/([a-zA-Z]{3})\/(\d{4}):(\d{2}):(\d{2}):(\d{2})/);
      if (accessMatch) {
        const monthMap: Record<string, string> = {
          Jan: '01', Feb: '02', Mar: '03', Apr: '04', May: '05', Jun: '06',
          Jul: '07', Aug: '08', Sep: '09', Oct: '10', Nov: '11', Dec: '12'
        };
        const day = accessMatch[1].padStart(2, '0');
        const month = monthMap[accessMatch[2]] || '01';
        const year = accessMatch[3];
        const hour = accessMatch[4];
        const min = accessMatch[5];
        const sec = accessMatch[6];
        return new Date(`${year}-${month}-${day}T${hour}:${min}:${sec}`);
      }
      // Error log: "2026/08/17 13:40:00"
      const errMatch = rawTime.match(/^(\d{4})\/(\d{2})\/(\d{2})\s+(\d{2}):(\d{2}):(\d{2})/);
      if (errMatch) {
        return new Date(`${errMatch[1]}-${errMatch[2]}-${errMatch[3]}T${errMatch[4]}:${errMatch[5]}:${errMatch[6]}`);
      }
      const d = new Date(rawTime);
      return isNaN(d.getTime()) ? null : d;
    } catch {
      return null;
    }
  }

  /** "2026-10-23 12:44:48" — archived logs span days, so the row needs the date. */
  function formatLogMoment(date: Date | null, fallback: string): string {
    if (!date) return fallback;
    const pad = (value: number) => String(value).padStart(2, '0');
    return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())} ` +
      `${pad(date.getHours())}:${pad(date.getMinutes())}:${pad(date.getSeconds())}`;
  }

  function parseLogLine(line: string): ParsedLogEntry {
    const trimmed = line.trim();
    if (!trimmed) {
      return { raw: line, type: 'generic' };
    }

    // Access Log Regex: Combined & Standard Nginx log format
    const accessMatch = trimmed.match(/^(\S+)\s+\S+\s+\S+\s+\[([^\]]+)\]\s+"([A-Z]+)\s+([^"\s]+)(?:\s+([^"]*))?"\s+(\d{3})\s+(\d+|-)(?:\s+"([^"]*)"\s*"([^"]*)")?/);
    if (accessMatch) {
      const ip = accessMatch[1];
      const rawTime = accessMatch[2];
      const method = accessMatch[3];
      const path = accessMatch[4];
      const httpVer = accessMatch[5] || 'HTTP/1.1';
      const status = parseInt(accessMatch[6], 10);
      const rawBytes = accessMatch[7] === '-' ? 0 : parseInt(accessMatch[7], 10);
      const referer = accessMatch[8] && accessMatch[8] !== '-' ? accessMatch[8] : undefined;
      const userAgent = accessMatch[9] && accessMatch[9] !== '-' ? accessMatch[9] : undefined;

      let statusCategory: '2xx' | '3xx' | '4xx' | '5xx' | 'other' = 'other';
      if (status >= 200 && status < 300) statusCategory = '2xx';
      else if (status >= 300 && status < 400) statusCategory = '3xx';
      else if (status >= 400 && status < 500) statusCategory = '4xx';
      else if (status >= 500 && status < 600) statusCategory = '5xx';

      let statusText = '';
      if (status === 200) statusText = 'OK';
      else if (status === 201) statusText = 'Created';
      else if (status === 204) statusText = 'No Content';
      else if (status === 301) statusText = 'Moved';
      else if (status === 302) statusText = 'Found';
      else if (status === 304) statusText = 'Cached';
      else if (status === 400) statusText = 'Bad Request';
      else if (status === 401) statusText = 'Unauthorized';
      else if (status === 403) statusText = 'Forbidden';
      else if (status === 404) statusText = 'Not Found';
      else if (status === 405) statusText = 'Method Denied';
      else if (status === 429) statusText = 'Rate Limited';
      else if (status === 500) statusText = 'Server Error';
      else if (status === 502) statusText = 'Bad Gateway';
      else if (status === 503) statusText = 'Unavailable';
      else if (status === 504) statusText = 'Timeout';

      let formattedTime = rawTime;
      const timeParts = rawTime.split(':');
      if (timeParts.length >= 4) {
        formattedTime = `${timeParts[1]}:${timeParts[2]}:${timeParts[3].split(' ')[0]}`;
      }

      let clientBrowser = '';
      if (userAgent) {
        if (userAgent.includes('Firefox')) clientBrowser = 'Firefox';
        else if (userAgent.includes('Chrome') || userAgent.includes('CriOS')) clientBrowser = 'Chrome';
        else if (userAgent.includes('Safari')) clientBrowser = 'Safari';
        else if (userAgent.includes('Edge')) clientBrowser = 'Edge';
        else if (userAgent.includes('curl')) clientBrowser = 'curl';
        else if (userAgent.includes('Postman')) clientBrowser = 'Postman';
        else if (userAgent.includes('bot') || userAgent.includes('Spider') || userAgent.includes('Crawler')) clientBrowser = 'Bot';
        else clientBrowser = userAgent.split(' ')[0].substring(0, 15);
      }

      const accessDate = parseLogDate(rawTime);
      return {
        raw: line,
        type: 'access',
        ip,
        timestamp: rawTime,
        formattedTime: formatLogMoment(accessDate, formattedTime),
        date: accessDate,
        method,
        path,
        httpVersion: httpVer,
        status,
        statusCategory,
        statusText,
        bytes: rawBytes,
        formattedSize: formatSize(rawBytes),
        referer,
        userAgent,
        clientBrowser
      };
    }

    // Error Log Regex
    const errorMatch = trimmed.match(/^(\d{4}\/\d{2}\/\d{2}\s+\d{2}:\d{2}:\d{2})\s+\[([a-z]+)\]\s+(?:(\d+)#\d+:\s+)?(.*)$/i);
    if (errorMatch) {
      const timestamp = errorMatch[1];
      const level = errorMatch[2].toLowerCase() as any;
      const pid = errorMatch[3];
      const message = errorMatch[4];

      let clientIp = '';
      const clientMatch = message.match(/client:\s+([^,\s]+)/);
      if (clientMatch) clientIp = clientMatch[1];

      let req = '';
      const reqMatch = message.match(/request:\s+"([^"]+)"/);
      if (reqMatch) req = reqMatch[1];

      return {
        raw: line,
        type: 'error',
        timestamp,
        formattedTime: formatLogMoment(parseLogDate(timestamp), timestamp),
        date: parseLogDate(timestamp),
        logLevel: level,
        errorMessage: message,
        ip: clientIp || undefined,
        path: req || undefined,
        pid
      };
    }

    return {
      raw: line,
      type: 'generic'
    };
  }

  const parsedLogEntries = $derived.by(() => {
    if (!logContent || !logContent.trim()) return [];
    return logContent
      .split('\n')
      .filter(l => l.trim().length > 0)
      .map(parseLogLine)
      .reverse();
  });

  // Raw mode keeps the search box useful; the status category is a property of
  // the parsed entries, so it is only meaningful in the structured view.
  const rawLogContent = $derived.by(() => {
    const query = logFilter.trim().toLowerCase();
    if (!query) return logContent;
    return logContent
      .split('\n')
      .filter(line => line.toLowerCase().includes(query))
      .join('\n');
  });

  const rawLines = $derived(rawLogContent.split('\n'));

  /** Newest rotated access log, offered when the active log is empty. */
  const newestAccessArchive = $derived(
    logFiles.find(file => /\/access\.log-/.test(file)) ?? ''
  );

  const filteredLogEntries = $derived.by(() => {
    let list = parsedLogEntries;
    if (logStatusFilter !== 'all') {
      list = list.filter(e => e.statusCategory === logStatusFilter);
    }
    if (timeRange !== 'all') {
      const now = new Date();
      const startDate = timeRange === 'custom' ? getCustomStart() : null;
      const endDate = timeRange === 'custom' ? getCustomEnd() : null;
      const days = timeRange !== 'custom' ? parseInt(timeRange, 10) : null;

      list = list.filter(e => {
        if (!e.date) return true;
        if (timeRange === 'custom') {
          if (startDate && e.date < startDate) return false;
          if (endDate && e.date > endDate) return false;
          return true;
        } else if (days !== null && !isNaN(days)) {
          const diffMs = now.getTime() - e.date.getTime();
          return diffMs >= 0 && diffMs <= days * 24 * 3600 * 1000;
        }
        return true;
      });
    }
    if (logFilter.trim()) {
      const q = logFilter.toLowerCase();
      list = list.filter(e => 
        e.raw.toLowerCase().includes(q) ||
        (e.path && e.path.toLowerCase().includes(q)) ||
        (e.ip && e.ip.toLowerCase().includes(q)) ||
        (e.method && e.method.toLowerCase().includes(q)) ||
        (e.status && String(e.status).includes(q)) ||
        (e.errorMessage && e.errorMessage.toLowerCase().includes(q))
      );
    }
    return list;
  });

  const logStats = $derived.by(() => {
    let count2xx = 0, count3xx = 0, count4xx = 0, count5xx = 0;
    for (const e of parsedLogEntries) {
      if (e.statusCategory === '2xx') count2xx++;
      else if (e.statusCategory === '3xx') count3xx++;
      else if (e.statusCategory === '4xx') count4xx++;
      else if (e.statusCategory === '5xx') count5xx++;
    }
    return {
      total: parsedLogEntries.length,
      filteredTotal: filteredLogEntries.length,
      count2xx,
      count3xx,
      count4xx,
      count5xx
    };
  });

  function copyLogLine(text: string) {
    navigator.clipboard.writeText(text);
    uiStore.addToast('Copied to clipboard', 'info');
  }

  // SSL
  let sslCerts = $state<SslCert[]>([]);
  let sslError = $state<string | null>(null);
  let sslLoading = $state(false);
  let renewingCert = $state('');

  // Modals
  let showTestModal = $state(false);
  let modalTestResult = $state<NginxTestResult | null>(null);
  let showOutputModal = $state(false);
  let outputModalTitle = $state('');
  let outputModalContent = $state('');

  // ─── Init ──────────────────────────────────────────────────────────────────

  $effect(() => {
    init();
    return () => {
      if (logInterval) clearInterval(logInterval);
    };
  });

  async function init() {
    loading = true;
    try {
      installInfo = await invoke<NginxInstallInfo>('nginx_check_installed');
      if (installInfo.installed) {
        hasCertbot = await invoke<boolean>('nginx_check_certbot');
        await Promise.all([
          loadServiceStatus(),
          loadTestResult(),
          loadStats(),
          loadSites(),
          loadLogFiles(),
        ]);
        statusStore.setLastCommand('nginx -v; systemctl is-active nginx', 0, true);
      } else {
        statusStore.setLastCommand('nginx -v', 0, true);
      }
    } catch (e) {
      uiStore.addToast(`Init error: ${e}`, 'error');
      statusStore.setLastCommand('nginx -v', 1, false);
    } finally {
      loading = false;
    }
  }

  // ─── Overview ──────────────────────────────────────────────────────────────

  async function loadServiceStatus() {
    try {
      serviceStatus = await invoke<NginxServiceStatus>('nginx_service_status');
      statusStore.setLastCommand('systemctl is-active nginx', 0, true);
    } catch {
      statusStore.setLastCommand('systemctl is-active nginx', 1, false);
    }
  }

  async function loadTestResult() {
    try {
      testResult = await invoke<NginxTestResult>('nginx_test_config');
      statusStore.setLastCommand('nginx -t', testResult.passed ? 0 : 1, testResult.passed);
    } catch {
      statusStore.setLastCommand('nginx -t', 1, false);
    }
  }

  async function loadStats() {
    statsLoading = true;
    try {
      stats = await invoke<NginxStats>('nginx_get_stats');
      statusStore.setLastCommand('curl -s http://localhost/nginx_status', 0, true);
    } catch {
      statusStore.setLastCommand('curl -s http://localhost/nginx_status', 1, false);
    } finally {
      statsLoading = false;
    }
  }

  function requestServiceAction(action: string) {
    if (action === 'stop') {
      uiStore.confirm(
        'Stop Web Server',
        'Stopping Nginx will immediately disconnect all active HTTP/HTTPS web traffic and take down all hosted virtual hosts and reverse proxies. Are you sure you want to stop Nginx?',
        () => doServiceAction('stop'),
        true
      );
    } else if (action === 'restart') {
      uiStore.confirm(
        'Restart Web Server',
        'Restarting Nginx will briefly interrupt active client connections and reload all configuration files from scratch. Proceed with restart?',
        () => doServiceAction('restart'),
        false
      );
    } else {
      doServiceAction(action);
    }
  }

  async function doServiceAction(action: string) {
    serviceLoading = true;
    statusStore.setBusy(`Running: systemctl ${action} nginx…`);
    const toastId = uiStore.addToast(`nginx -t passed → running ${action}…`, 'info', 0);
    try {
      await invoke<string>('nginx_service_action', { action });
      uiStore.removeToast(toastId);
      uiStore.addToast(`nginx ${action} succeeded ✓`, 'success');
      statusStore.setLastCommand(`systemctl ${action} nginx`, 0, true);
      await loadServiceStatus();
    } catch (e) {
      uiStore.removeToast(toastId);
      uiStore.addToast(`nginx ${action} failed: ${e}`, 'error');
      statusStore.setLastCommand(`systemctl ${action} nginx`, 1, false);
    } finally {
      serviceLoading = false;
      statusStore.clearBusy();
    }
  }

  async function runTest() {
    testLoading = true;
    statusStore.setBusy('Running nginx -t…');
    try {
      testResult = await invoke<NginxTestResult>('nginx_test_config');
      statusStore.setLastCommand('nginx -t', testResult.passed ? 0 : 1, testResult.passed);
      if (testResult.passed) {
        uiStore.addToast('Nginx syntax test passed ✓', 'success');
      } else {
        uiStore.addToast('Nginx configuration error detected ✗', 'error');
      }
    } catch (e) {
      uiStore.addToast(`Test failed: ${e}`, 'error');
    } finally {
      testLoading = false;
      statusStore.clearBusy();
    }
  }

  async function testAndReload() {
    testLoading = true;
    statusStore.setBusy('Testing syntax and reloading Nginx…');
    try {
      const res = await invoke<NginxTestResult>('nginx_test_config');
      testResult = res;
      if (!res.passed) {
        uiStore.addToast('Cannot reload: nginx -t syntax test failed ✗', 'error');
        statusStore.setLastCommand('nginx -t', 1, false);
        return;
      }
      statusStore.setLastCommand('nginx -t', 0, true);
      await doServiceAction('reload');
    } catch (e) {
      uiStore.addToast(`Safe reload failed: ${e}`, 'error');
    } finally {
      testLoading = false;
      statusStore.clearBusy();
    }
  }

  // ─── Sites ─────────────────────────────────────────────────────────────────

  async function loadSites() {
    sitesLoading = true;
    try {
      sites = await invoke<NginxSite[]>('nginx_list_sites');
      sitesError = null;
      statusStore.setLastCommand('ls /etc/nginx/conf.d/ /etc/nginx/sites-available/', 0, true);
    } catch (e) {
      sitesError = String(e);
      uiStore.addToast(`Failed to load sites: ${e}`, 'error');
      statusStore.setLastCommand('ls /etc/nginx/conf.d/', 1, false);
    } finally {
      sitesLoading = false;
    }
  }

  async function toggleSite(site: NginxSite) {
    const action = site.enabled ? 'disable' : 'enable';
    uiStore.confirm(
      `${action === 'enable' ? 'Enable' : 'Disable'} Virtual Host`,
      `Are you sure you want to ${action} virtual host "${site.name}"?\n\n${action === 'disable' ? 'Nginx will stop routing traffic to this domain.' : 'Nginx will validate configuration with nginx -t and activate routing.'}`,
      async () => {
        toggleLoadingFor = site.name;
        const toastId = uiStore.addToast(`nginx -t checking…`, 'info', 0);
        try {
          const result = await invoke<NginxTestResult>('nginx_toggle_site', {
            name: site.name,
            enable: !site.enabled,
          });
          uiStore.removeToast(toastId);
          statusStore.setLastCommand(
            site.source === 'conf.d'
              ? // conf.d layout: the toggle is the install+remove ladder that
                // renames the file between `.conf` and `.conf.disabled`
                !site.enabled
                ? `mv /etc/nginx/conf.d/${site.name}.conf.disabled /etc/nginx/conf.d/${site.name}.conf && nginx -t`
                : `mv /etc/nginx/conf.d/${site.name}.conf /etc/nginx/conf.d/${site.name}.conf.disabled && nginx -t`
              : !site.enabled
                ? `ln -s /etc/nginx/sites-available/${site.name} /etc/nginx/sites-enabled/${site.name} && nginx -t`
                : `rm /etc/nginx/sites-enabled/${site.name} && nginx -t`,
            result.passed ? 0 : 1,
            result.passed,
          );

          if (result.passed) {
            uiStore.addToast(`Site "${site.name}" ${action}d and nginx reloaded ✓`, 'success');
          } else {
            uiStore.addToast(`nginx -t failed — change reverted`, 'error');
            showOutputModal = true;
            outputModalTitle = 'nginx -t Failed — Change Reverted';
            outputModalContent = result.output;
          }
          await loadSites();
          await loadStats();
        } catch (e) {
          uiStore.removeToast(toastId);
          uiStore.addToast(`Toggle failed: ${e}`, 'error');
        } finally {
          toggleLoadingFor = '';
        }
      },
      action === 'disable',
    );
  }

  async function createSite() {
    if (!newSite.server_name.trim()) {
      uiStore.addToast('Server name is required', 'warning');
      return;
    }
    newSiteLoading = true;
    try {
      const path = await invoke<string>('nginx_create_site', { config: newSite });
      statusStore.setLastCommand(`echo "..." > ${path}`, 0, true);
      uiStore.addToast(`Site created at ${path} ✓`, 'success');
      showNewSiteForm = false;
      newSite = { server_name: '', root_dir: '/var/www/html', port: 80, is_proxy: false, proxy_url: '', index_file: 'index.html', enable_404: true, enable_50x: true };
      await loadSites();
      await loadStats();
    } catch (e) {
      uiStore.addToast(`Create site failed: ${e}`, 'error');
      statusStore.setLastCommand(`echo "..." > /etc/nginx/sites-available/${newSite.server_name}.conf`, 1, false);
      showOutputModal = true;
      outputModalTitle = 'Site Creation Failed';
      outputModalContent = String(e);
    } finally {
      newSiteLoading = false;
    }
  }

  function confirmDeleteSite(site: NginxSite) {
    if (site.name === 'nginx.conf' || site.path === '/etc/nginx/nginx.conf') {
      uiStore.addToast('System Protection: Core nginx.conf file cannot be deleted!', 'error');
      return;
    }
    uiStore.confirm(
      'Delete Virtual Host',
      `Are you sure you want to permanently delete virtual host "${site.name}"?\nPath: ${site.path}\n\nThis will remove the configuration file and its active symlink. This action cannot be undone.`,
      async () => {
        try {
          await invoke('nginx_delete_site', { name: site.name, path: site.path });
          statusStore.setLastCommand(
            site.source === 'conf.d'
              ? `rm /etc/nginx/conf.d/${site.name}.conf* && nginx -t`
              : `rm -f ${site.path} /etc/nginx/sites-enabled/${site.name}`,
            0,
            true,
          );
          uiStore.addToast(`Site "${site.name}" deleted`, 'success');
          await loadSites();
          await loadStats();
        } catch (e) {
          uiStore.addToast(`Delete failed: ${e}`, 'error');
          statusStore.setLastCommand(
            site.source === 'conf.d'
              ? `rm /etc/nginx/conf.d/${site.name}.conf* && nginx -t`
              : `rm -f ${site.path} /etc/nginx/sites-enabled/${site.name}`,
            1,
            false,
          );
        }
      },
      true,
    );
  }

  let siteSearchQuery = $state('');
  let siteSourceFilter = $state<'all' | 'conf.d' | 'sites-available' | 'sites-enabled'>('all');
  const siteSourceFilters = [
    { id: 'all', label: 'All' },
    { id: 'conf.d', label: 'conf.d' },
    { id: 'sites-available', label: 'sites-available' },
  ] as const;
  const siteSourceCounts = $derived({
    all: sites.length,
    'conf.d': sites.filter(s => s.source === 'conf.d').length,
    'sites-available': sites.filter(s => s.source === 'sites-available').length,
  });

  let filteredSites = $derived.by(() => {
    let list = sites;
    if (siteSourceFilter !== 'all') {
      list = list.filter(s => s.source === siteSourceFilter);
    }
    const q = siteSearchQuery.trim().toLowerCase();
    if (q) {
      list = list.filter(s => 
        s.name.toLowerCase().includes(q) || 
        s.path.toLowerCase().includes(q) || 
        s.source.toLowerCase().includes(q) ||
        (s.domains && s.domains.some(d => d.toLowerCase().includes(q))) ||
        (s.proxies && s.proxies.some(p => p.toLowerCase().includes(q))) ||
        (s.ports && s.ports.some(p => p.toLowerCase().includes(q)))
      );
    }
    return list;
  });

  type SiteSortKey = 'name' | 'ports' | 'status';
  let siteSortKey = $state<SiteSortKey>('name');
  let siteSortAsc = $state(true);

  function sortSitesBy(key: SiteSortKey) {
    if (siteSortKey === key) siteSortAsc = !siteSortAsc;
    else {
      siteSortKey = key;
      siteSortAsc = true;
    }
  }

  function siteAriaSort(key: SiteSortKey): 'ascending' | 'descending' | 'none' {
    if (siteSortKey !== key) return 'none';
    return siteSortAsc ? 'ascending' : 'descending';
  }

  function siteSortIndicator(key: SiteSortKey): string {
    if (siteSortKey !== key) return '↕';
    return siteSortAsc ? '↑' : '↓';
  }

  const visibleSites = $derived.by(() => {
    const direction = siteSortAsc ? 1 : -1;
    return [...filteredSites].sort((a, b) => {
      let order = 0;
      if (siteSortKey === 'name') {
        order = a.name.localeCompare(b.name);
      } else if (siteSortKey === 'ports') {
        order = (a.ports?.[0] ?? '').localeCompare(b.ports?.[0] ?? '', undefined, { numeric: true });
      } else {
        order = Number(a.enabled) - Number(b.enabled);
      }
      return order * direction || a.name.localeCompare(b.name);
    });
  });

  async function openSiteInEditor(site: NginxSite) {
    activeTab = 'editor';
    if (configs.length === 0) {
      await loadConfigs();
    }
    const matchingCfg = configs.find(c => c.path === site.path) || {
      name: site.name,
      path: site.path,
      source: site.source,
    };
    await selectConfig(matchingCfg);
    uiStore.addToast(`Opened ${site.name} in Config Editor`, 'info');
  }

  async function openSiteInspector(site: NginxSite) {
    inspectingSite = site;
    showInspectDrawer = true;
    inspectingLoading = true;
    try {
      inspectingContent = await invoke<string>('nginx_read_config', { path: site.path });
      statusStore.setLastCommand(`cat ${site.path}`, 0, true);
    } catch (e) {
      uiStore.addToast(`Failed to read site config: ${e}`, 'error');
      inspectingContent = `# Failed to load: ${e}`;
    } finally {
      inspectingLoading = false;
    }
  }

  function openCloneModal(site: NginxSite) {
    cloningSite = site;
    cloneNewName = site.name.replace(/\.conf$/, '') + '-copy';
    cloneNewDomain = site.domains && site.domains.length > 0 ? `${site.domains[0]}` : '';
    showCloneDrawer = true;
  }

  async function executeCloneSite() {
    if (!cloningSite || !cloneNewName.trim()) {
      uiStore.addToast('Please specify a valid site name', 'warning');
      return;
    }
    cloneLoading = true;
    try {
      const newPath = await invoke<string>('nginx_clone_site', {
        sourcePath: cloningSite.path,
        newName: cloneNewName.trim(),
        newDomain: cloneNewDomain.trim() || null,
      });
      uiStore.addToast(`Site cloned to ${newPath} ✓`, 'success');
      showCloneDrawer = false;
      await loadSites();
      await loadStats();
      if (configs.length > 0) await loadConfigs();
    } catch (e) {
      uiStore.addToast(`Clone failed: ${e}`, 'error');
    } finally {
      cloneLoading = false;
    }
  }

  function jumpToSiteLogs(site: NginxSite, mode: 'logs' | 'analytics' = 'analytics') {
    activeSiteContext = site;
    if (mode === 'analytics') {
      if (site.access_log) {
        analyticsLogFile = site.access_log;
        uiStore.addToast(`Switched to dedicated log: ${site.access_log} (${site.name})`, 'success');
      } else if (site.error_log) {
        analyticsLogFile = site.error_log;
        uiStore.addToast(`Switched to dedicated error log: ${site.error_log} (${site.name})`, 'success');
      } else {
        analyticsLogFile = '/var/log/nginx/access.log';
        uiStore.addToast(`Viewing global log for ${site.name} (no custom access_log in config)`, 'info');
      }
      activeTab = 'analytics';
      loadAnalytics(true);
    } else {
      if (site.access_log) {
        selectedLog = site.access_log;
        logFilter = '';
        uiStore.addToast(`Switched to dedicated log: ${site.access_log}`, 'success');
      } else if (site.error_log) {
        selectedLog = site.error_log;
        logFilter = '';
        uiStore.addToast(`Switched to dedicated error log: ${site.error_log}`, 'success');
      } else {
        selectedLog = '/var/log/nginx/access.log';
        logFilter = (site.domains && site.domains.length > 0) ? site.domains[0] : site.name.replace(/\.conf$/, '');
        uiStore.addToast(`Viewing global log filtered for ${site.name}`, 'info');
      }
      activeTab = 'logs';
      loadLog();
    }
  }

  function openQuickSsl(site: NginxSite) {
    sslIssueSite = site;
    sslIssueDomain = (site.domains && site.domains.length > 0) ? site.domains[0] : site.name.replace(/\.conf$/, '');
    sslIssueEmail = '';
    showSslIssueDrawer = true;
  }

  async function executeIssueSsl() {
    if (!sslIssueDomain.trim()) {
      uiStore.addToast('Domain is required for SSL certificate', 'warning');
      return;
    }
    sslIssueLoading = true;
    const toastId = uiStore.addToast(`Requesting Let's Encrypt SSL for ${sslIssueDomain}…`, 'info', 0);
    try {
      await invoke<string>('nginx_request_cert', {
        domain: sslIssueDomain.trim(),
        email: sslIssueEmail.trim() || null,
      });
      uiStore.removeToast(toastId);
      uiStore.addToast(`SSL Certificate issued successfully for ${sslIssueDomain} ✓`, 'success');
      showSslIssueDrawer = false;
      await loadSites();
      if (hasCertbot) await loadSslCerts();
    } catch (e) {
      uiStore.removeToast(toastId);
      uiStore.addToast(`SSL request failed: ${e}`, 'error');
      showOutputModal = true;
      outputModalTitle = `Certbot SSL Failed — ${sslIssueDomain}`;
      outputModalContent = String(e);
    } finally {
      sslIssueLoading = false;
    }
  }

  // ─── Config Editor ─────────────────────────────────────────────────────────

  async function loadConfigs() {
    editorLoading = true;
    try {
      configs = await invoke<NginxConfigFile[]>('nginx_list_configs');
      statusStore.setLastCommand('find /etc/nginx -name "*.conf"', 0, true);
    } catch (e) {
      uiStore.addToast(`Failed to load configs: ${e}`, 'error');
      statusStore.setLastCommand('find /etc/nginx -name "*.conf"', 1, false);
    } finally {
      editorLoading = false;
    }
  }

  async function selectConfig(cfg: NginxConfigFile) {
    // Re-clicking the open file must not reload it over unsaved edits.
    if (selectedConfig?.path === cfg.path) return;
    // Never throw away unsaved work by switching files.
    if (hasChanges()) {
      uiStore.confirm(
        'Discard unsaved changes?',
        `"${selectedConfig?.name ?? 'The open file'}" has unsaved changes. Opening "${cfg.name}" will discard them.`,
        () => void openConfig(cfg),
        true
      );
      return;
    }
    await openConfig(cfg);
  }

  async function openConfig(cfg: NginxConfigFile) {
    const token = ++configLoadToken;
    editorLoading = true;
    showDiff = false;
    try {
      const content = await invoke<string>('nginx_read_config', { path: cfg.path });
      // A slower read from a previously-clicked file must not overwrite the
      // file the user selected last.
      if (token !== configLoadToken) return;
      // Only switch the editor once the content is in hand. Switching first
      // would pair the old file's text with the new file's path, and Save
      // would write it to the wrong config.
      selectedConfig = cfg;
      editorContent = content;
      savedContent = content;
      statusStore.setLastCommand(`cat ${cfg.path}`, 0, true);
    } catch (e) {
      if (token !== configLoadToken) return;
      uiStore.addToast(`Failed to read config: ${e}`, 'error');
      statusStore.setLastCommand(`cat ${cfg.path}`, 1, false);
    } finally {
      if (token === configLoadToken) editorLoading = false;
    }
  }

  async function saveConfig() {
    if (!selectedConfig) return;
    showConfigDiffModal = true;
  }

  async function executeSaveConfig() {
    if (!selectedConfig) return;
    // Write exactly the path/text pair the user reviewed, even if the drawer
    // state changes while the privileged write is in flight.
    const target = selectedConfig;
    const content = editorContent;
    const token = configLoadToken;
    configSaving = true;
    const toastId = uiStore.addToast('Validating syntax with nginx -t…', 'info', 0);
    try {
      const result = await invoke<NginxTestResult>('nginx_write_config', {
        path: target.path,
        content,
      });
      uiStore.removeToast(toastId);
      statusStore.setLastCommand(`echo "..." > ${target.path} && nginx -t`, result.passed ? 0 : 1, result.passed);

      if (result.passed) {
        uiStore.addToast('Config saved and verified with nginx -t ✓', 'success');
        // Only update the editor that still shows the file that was written.
        if (token === configLoadToken && selectedConfig?.path === target.path) {
          savedContent = content;
          showDiff = false;
        }
      } else {
        uiStore.addToast('⚠️ nginx -t failed — changes reverted from backup', 'error');
        showOutputModal = true;
        outputModalTitle = 'Syntax Error — File Protected & Reverted';
        outputModalContent = `Nginx rejected this configuration syntax:\n\n${result.output}\n\n[Protection Safeguard]: The file was restored from backup so your web server did not crash.`;
        // Reload the reverted content
        if (token === configLoadToken && selectedConfig?.path === target.path) {
          const restored = await invoke<string>('nginx_read_config', { path: target.path });
          editorContent = restored;
          savedContent = restored;
        }
      }
    } catch (e) {
      uiStore.removeToast(toastId);
      uiStore.handleError(e, 'Save failed');
    } finally {
      configSaving = false;
    }
  }

  async function loadBackups() {
    backupsLoading = true;
    try {
      backups = await invoke<NginxBackup[]>('nginx_list_backups');
      statusStore.setLastCommand('ls -l /etc/nginx/backups', 0, true);
    } catch (e) {
      uiStore.addToast(`Failed to load backups: ${e}`, 'error');
      statusStore.setLastCommand('ls -l /etc/nginx/backups', 1, false);
    } finally {
      backupsLoading = false;
    }
  }

  async function restoreBackup(backup: NginxBackup) {
    uiStore.confirm(
      'Restore Backup',
      `Restore "${backup.filename}" to "${backup.original_path}"? Current file will be backed up first.`,
      async () => {
        try {
          const result = await invoke<NginxTestResult>('nginx_restore_backup', {
            backupPath: backup.backup_path,
            originalPath: backup.original_path,
          });
          statusStore.setLastCommand(`cp ${backup.backup_path} ${backup.original_path} && nginx -t`, result.passed ? 0 : 1, result.passed);
          if (result.passed) {
            uiStore.addToast('Backup restored and nginx reloaded ✓', 'success');
          } else {
            uiStore.addToast('Backup restored but nginx -t failed', 'warning');
            showOutputModal = true;
            outputModalTitle = 'nginx -t Result After Restore';
            outputModalContent = result.output;
          }
          if (selectedConfig && selectedConfig.path === backup.original_path) {
            const content = await invoke<string>('nginx_read_config', { path: selectedConfig.path });
            editorContent = content;
            savedContent = content;
          }
        } catch (e) {
          uiStore.addToast(`Restore failed: ${e}`, 'error');
          statusStore.setLastCommand(`cp ${backup.backup_path} ${backup.original_path} && nginx -t`, 1, false);
        }
      },
    );
  }

  // Diff helper
  function getDiff(): NginxDiffLine[] {
    const oldLines = savedContent.split('\n');
    const newLines = editorContent.split('\n');
    const result: { type: 'add'|'remove'|'same'; text: string }[] = [];
    const max = Math.max(oldLines.length, newLines.length);
    for (let i = 0; i < max; i++) {
      const o = oldLines[i];
      const n = newLines[i];
      if (o === undefined) {
        result.push({ type: 'add', text: n });
      } else if (n === undefined) {
        result.push({ type: 'remove', text: o });
      } else if (o === n) {
        result.push({ type: 'same', text: o });
      } else {
        result.push({ type: 'remove', text: o });
        result.push({ type: 'add', text: n });
      }
    }
    return result;
  }

  // ─── WWW Browser ───────────────────────────────────────────────────────────

  async function loadWww() {
    wwwLoading = true;
    try {
      wwwEntries = await invoke<WwwEntry[]>('nginx_list_www');
      statusStore.setLastCommand('ls -l /var/www', 0, true);
    } catch (e) {
      uiStore.addToast(`Failed to load /var/www: ${e}`, 'error');
      statusStore.setLastCommand('ls -l /var/www', 1, false);
    } finally {
      wwwLoading = false;
    }
  }

  function toggleExpand(path: string) {
    const next = new Set(expandedPaths);
    if (next.has(path)) next.delete(path);
    else next.add(path);
    expandedPaths = next;
  }

  async function viewWwwFile(entry: WwwEntry) {
    if (entry.is_dir) {
      // Select the folder first: its actions (subfolder/upload/rename/delete)
      // live in the panel that renders for a directory entry.
      selectedWwwEntry = entry;
      toggleExpand(entry.path);
      return;
    }
    selectedWwwEntry = entry;
    wwwFileContent = '';
    wwwFileLoading = true;
    try {
      wwwFileContent = await invoke<string>('nginx_read_www_file', { path: entry.path });
      statusStore.setLastCommand(`cat ${entry.path}`, 0, true);
    } catch (e) {
      wwwFileContent = String(e);
      statusStore.setLastCommand(`cat ${entry.path}`, 1, false);
    } finally {
      wwwFileLoading = false;
    }
  }

  async function uploadFile(destDir: string) {
    try {
      const selected = await openDialog({ multiple: false, directory: false });
      if (!selected) return;
      const srcPath = typeof selected === 'string' ? selected : selected[0];
      await invoke('nginx_upload_www_file', { srcPath, destDir });
      statusStore.setLastCommand(`cp ${srcPath} ${destDir}`, 0, true);
      uiStore.addToast('File uploaded ✓', 'success');
      await loadWww();
    } catch (e) {
      uiStore.addToast(`Upload failed: ${e}`, 'error');
      statusStore.setLastCommand(`cp ... ${destDir}`, 1, false);
    }
  }

  async function createDir() {
    if (!newDirName.trim()) {
      uiStore.addToast('Enter a folder name first.', 'warning');
      return;
    }
    const full = `${newDirParent}/${newDirName}`.replace(/\/\//g, '/');
    try {
      await invoke('nginx_create_www_dir', { path: full });
      statusStore.setLastCommand(`mkdir -p ${full}`, 0, true);
      uiStore.addToast(`Directory created: ${full}`, 'success');
      showNewDirForm = false;
      newDirName = '';
      await loadWww();
    } catch (e) {
      uiStore.addToast(`Create dir failed: ${e}`, 'error');
      statusStore.setLastCommand(`mkdir -p ${full}`, 1, false);
    }
  }

  function confirmDeleteWww(entry: WwwEntry) {
    const trimmed = entry.path.replace(/\/+$/, '');
    if (trimmed === '/var/www' || trimmed === '/var/www/html' || trimmed === '') {
      uiStore.addToast('System Protection: Root /var/www and /var/www/html cannot be deleted!', 'error');
      return;
    }

    uiStore.confirm(
      `Delete ${entry.is_dir ? 'Folder' : 'File'}`,
      `Are you sure you want to permanently delete "${entry.path}"${entry.is_dir ? ' and all files within it? This will remove all web content permanently.' : '? This action cannot be undone.'}`,
      async () => {
        try {
          await invoke('nginx_delete_www_entry', { path: entry.path });
          statusStore.setLastCommand(`rm -rf ${entry.path}`, 0, true);
          uiStore.addToast(`Deleted "${entry.name}"`, 'success');
          if (selectedWwwEntry?.path === entry.path) selectedWwwEntry = null;
          await loadWww();
        } catch (e) {
          uiStore.addToast(`Delete failed: ${e}`, 'error');
          statusStore.setLastCommand(`rm -rf ${entry.path}`, 1, false);
        }
      },
      true,
    );
  }

  async function doRename() {
    const entry = renamingEntry;
    if (!entry || !renameValue.trim()) return;
    const parentDir = entry.path.substring(0, entry.path.lastIndexOf('/'));
    const newPath = `${parentDir}/${renameValue}`;
    try {
      await invoke('nginx_rename_www_entry', { oldPath: entry.path, newPath });
      statusStore.setLastCommand(`mv ${entry.path} ${newPath}`, 0, true);
      uiStore.addToast('Renamed ✓', 'success');
      renamingEntry = null;
      await loadWww();
    } catch (e) {
      uiStore.addToast(`Rename failed: ${e}`, 'error');
      statusStore.setLastCommand(`mv ${entry.path} ${newPath}`, 1, false);
    }
  }

  function formatSize(bytes: number): string {
    if (bytes === 0) return '—';
    if (bytes < 1024) return `${bytes} B`;
    if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
    if (bytes < 1024 * 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
    return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
  }

  function formatBytes(bytes: number): string {
    if (!bytes || bytes === 0) return '0 B';
    if (bytes < 1024) return `${bytes} B`;
    if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
    if (bytes < 1024 * 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
    return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
  }

  // ─── Context Menus ────────────────────────────────────────────────────────
  interface NginxContextItem {
    label: string;
    icon?: LucideIcon;
    action?: () => void;
    danger?: boolean;
    disabled?: boolean;
    divider?: boolean;
    color?: string;
  }

  let wwwContextMenu = $state<{
    visible: boolean;
    x: number;
    y: number;
    entry: WwwEntry | null;
  }>({ visible: false, x: 0, y: 0, entry: null });

  let siteContextMenu = $state<{
    visible: boolean;
    x: number;
    y: number;
    site: NginxSite | null;
  }>({ visible: false, x: 0, y: 0, site: null });

  function handleWwwContextMenu(e: MouseEvent, entry: WwwEntry | null) {
    e.preventDefault();
    e.stopPropagation();
    wwwContextMenu = { visible: true, x: e.clientX, y: e.clientY, entry };
  }

  function handleSiteContextMenu(e: MouseEvent, site: NginxSite) {
    e.preventDefault();
    e.stopPropagation();
    siteContextMenu = { visible: true, x: e.clientX, y: e.clientY, site };
  }

  function siteContextItems(site: NginxSite): NginxContextItem[] {
    const items: NginxContextItem[] = [
      { label: 'Quick Inspect', icon: Eye, action: () => openSiteInspector(site) },
      { label: 'Edit in Full Editor', icon: FileCode, action: () => openSiteInEditor(site) },
      { label: 'Clone Site Config', icon: Copy, action: () => openCloneModal(site) },
      { label: 'View Logs & Analytics', icon: BarChart2, action: () => jumpToSiteLogs(site, 'analytics') },
    ];

    if (!site.has_ssl) {
      items.push({
        label: "Issue Let's Encrypt SSL",
        icon: Sparkles,
        color: 'var(--color-accent)',
        action: () => openQuickSsl(site),
      });
    }

    if (site.source === 'sites-available' || site.source === 'conf.d') {
      items.push({
        label: site.enabled ? 'Disable Site' : 'Enable Site',
        icon: site.enabled ? EyeOff : Eye,
        disabled: toggleLoadingFor === site.name,
        action: () => toggleSite(site),
      });
    }

    items.push(
      {
        label: 'Copy Config Path',
        icon: Copy,
        action: () => {
          navigator.clipboard.writeText(site.path);
          uiStore.addToast('Copied site path to clipboard', 'info');
        },
      },
      { label: '', divider: true },
      { label: 'Delete Site', icon: Trash2, danger: true, action: () => confirmDeleteSite(site) },
    );

    return items;
  }

  function wwwContextItems(entry: WwwEntry | null): NginxContextItem[] {
    if (!entry) {
      return [
        {
          label: 'New Folder at Root',
          icon: FolderPlus,
          action: () => {
            showNewDirForm = true;
            newDirParent = '/var/www';
          },
        },
        { label: 'Upload File to /var/www', icon: Upload, action: () => uploadFile('/var/www') },
        { label: 'Refresh File Tree', icon: RefreshCw, action: () => loadWww() },
      ];
    }

    if (!entry.is_dir) {
      return [
        { label: 'View / Preview', icon: Eye, action: () => viewWwwFile(entry) },
        {
          label: 'Rename File',
          icon: Edit3,
          action: () => {
            renamingEntry = entry;
            renameValue = entry.name;
          },
        },
        {
          label: 'Copy Full Path',
          icon: Copy,
          action: () => {
            navigator.clipboard.writeText(entry.path);
            uiStore.addToast('Copied full path to clipboard', 'info');
          },
        },
        { label: '', divider: true },
        { label: 'Delete File', icon: Trash2, danger: true, action: () => confirmDeleteWww(entry) },
      ];
    }

    return [
      {
        label: 'New Subfolder',
        icon: FolderPlus,
        action: () => {
          showNewDirForm = true;
          newDirParent = entry.path;
        },
      },
      { label: 'Upload File Here', icon: Upload, action: () => uploadFile(entry.path) },
      {
        label: 'Rename Folder',
        icon: Edit3,
        action: () => {
          renamingEntry = entry;
          renameValue = entry.name;
        },
      },
      {
        label: 'Copy Folder Path',
        icon: Copy,
        action: () => {
          navigator.clipboard.writeText(entry.path);
          uiStore.addToast('Copied folder path to clipboard', 'info');
        },
      },
      { label: '', divider: true },
      { label: 'Delete Folder', icon: Trash2, danger: true, action: () => confirmDeleteWww(entry) },
    ];
  }

  // Close the custom date popover on outside click / Escape. The shared
  // ContextMenu owns its own dismissal.
  $effect(() => {
    function handleOutsideClick(e: MouseEvent) {
      if (showCustomPopover && popoverContainer && !popoverContainer.contains(e.target as Node)) {
        const target = e.target as HTMLElement;
        if (!target.closest('.custom-range-container') && !target.closest('.date-picker-container')) {
          showCustomPopover = false;
        }
      }
    }
    function handleKey(e: KeyboardEvent) {
      if (e.key === 'Escape' && showCustomPopover) showCustomPopover = false;
    }
    window.addEventListener('click', handleOutsideClick);
    window.addEventListener('keydown', handleKey);
    return () => {
      window.removeEventListener('click', handleOutsideClick);
      window.removeEventListener('keydown', handleKey);
    };
  });

  // ─── Logs ──────────────────────────────────────────────────────────────────

  /** Badge colour for an nginx error-log level: only real errors are red. */
  function logLevelClass(level?: string): string {
    switch ((level || '').toLowerCase()) {
      case 'emerg':
      case 'alert':
      case 'crit':
      case 'error':
        return 'status-5xx';
      case 'warn':
        return 'status-4xx';
      case 'notice':
        return 'status-2xx';
      default:
        return 'status-3xx';
    }
  }

  async function loadLogFiles() {
    try {
      logFiles = await invoke<string[]>('nginx_list_log_files');
      statusStore.setLastCommand('find /var/log/nginx -maxdepth 1 -type f', 0, true);
      if (logFiles.length > 0) {
        if (!selectedLog || !logFiles.includes(selectedLog)) {
          selectedLog = logFiles[0];
        }
        await loadLog();
      }
    } catch (e) {
      uiStore.addToast(`Failed to load log files: ${e}`, 'error');
      statusStore.setLastCommand('find /var/log/nginx -maxdepth 1 -type f', 1, false);
    }
  }

  async function loadLog(silent = false) {
    if (!selectedLog && logFiles.length > 0) {
      selectedLog = logFiles[0];
    }
    if (!selectedLog) return;
    if (!silent) logLoading = true;
    try {
      logContent = await invoke<string>('nginx_read_log', {
        path: selectedLog,
        lines: 500,
        filter: null,
      });
      logError = null;
      statusStore.setLastCommand(`tail -n 500 ${selectedLog}`, 0, true);
    } catch (e) {
      logContent = '';
      logError = String(e);
      uiStore.addToast(`Failed to read log: ${e}`, 'error');
      statusStore.setLastCommand(`tail -n 500 ${selectedLog}`, 1, false);
    } finally {
      logLoading = false;
    }
  }

  function toggleAutoRefresh() {
    logAutoRefresh = !logAutoRefresh;
    if (logAutoRefresh) {
      // silent reload: no spinner, so the stream does not blink every 5s
      logInterval = setInterval(() => {
        // Skip the read while the window is hidden or unfocused; the catch-up
        // effect below refreshes as soon as it is looked at again.
        if (!uiStore.isThrottled) loadLog(true);
      }, 5000);
    } else {
      if (logInterval) { clearInterval(logInterval); logInterval = null; }
    }
  }

  // Catch up immediately on focus instead of waiting for the next tick.
  $effect(() => {
    if (uiStore.isThrottled) return;
    untrack(() => {
      if (logAutoRefresh && selectedLog) loadLog(true);
    });
  });

  $effect(() => {
    if (activeNav !== 'logs' && logInterval) {
      clearInterval(logInterval);
      logInterval = null;
      logAutoRefresh = false;
    }
  });

  function confirmClearLog() {
    if (!selectedLog) return;
    uiStore.confirm(
      'Truncate Log File',
      `Are you sure you want to clear and truncate "${selectedLog}" to 0 bytes?\n\nThis will permanently delete all records currently in this file. This action cannot be undone.`,
      async () => {
        try {
          await invoke('nginx_clear_log', { path: selectedLog });
          statusStore.setLastCommand(`truncate -s 0 ${selectedLog}`, 0, true);
          uiStore.addToast('Log cleared ✓', 'success');
          await loadLog();
        } catch (e) {
          uiStore.addToast(`Clear failed: ${e}`, 'error');
          statusStore.setLastCommand(`truncate -s 0 ${selectedLog}`, 1, false);
        }
      },
      true,
    );
  }

  async function exportLog() {
    // The webview has no download handler, so a Blob + <a>.click() does
    // nothing — write the file through the backend like every other export.
    try {
      const filename = selectedLog.split('/').pop() ?? 'nginx.log';
      await invoke<string>('export_journal_logs_to_file', { filename, content: logContent });
      uiStore.addToast(`Exported ${filename} to Downloads.`, 'success');
    } catch (e) {
      uiStore.addToast(`Export failed: ${e}`, 'error');
    }
  }

  // ─── SSL ───────────────────────────────────────────────────────────────────

  async function exportAnalytics() {
    if (!analyticsData) return;
    const data = analyticsData;
    const rows: (string | number)[][] = [
      ['Metric', 'Value'],
      ['File', analyticsLogFile],
      ['Mode', analyticsFull ? 'full file (up to 200k lines)' : 'newest 15,000 lines'],
      ['Lines in sample', data.sample_lines],
      ['First entry', data.first_entry],
      ['Last entry', data.last_entry],
      ['Total requests', data.total_requests],
      ['Unique client IPs', data.unique_ips],
      ['Bytes sent', data.total_bytes_sent],
      ['2xx', data.status_2xx],
      ['3xx', data.status_3xx],
      ['4xx', data.status_4xx],
      ['5xx', data.status_5xx],
      ['Success rate %', data.success_rate.toFixed(1)],
      ['Error rate %', data.error_rate.toFixed(1)],
      [],
      ['Top client IPs', 'Hits'],
      ...data.top_ips,
      [],
      ['Top paths', 'Hits'],
      ...data.top_paths,
      [],
      ['Top methods', 'Hits'],
      ...data.top_methods,
      [],
      ['Top referrers', 'Hits'],
      ...data.top_referrers,
      [],
      ['Top user agents', 'Hits'],
      ...data.top_user_agents,
      [],
      ['Hour', 'Requests'],
      ...data.hourly_traffic,
    ];
    const csv = rows
      .map(row => row.map(value => `"${String(value).replace(/"/g, '""')}"`).join(','))
      .join('\n');
    try {
      const filename = `nginx-analytics-${analyticsLogFile.split('/').pop() ?? 'access.log'}.csv`;
      await invoke<string>('export_journal_logs_to_file', { filename, content: csv });
      uiStore.addToast(`Exported ${filename} to Downloads.`, 'success');
    } catch (e) {
      uiStore.addToast(`Export failed: ${e}`, 'error');
    }
  }

  async function loadSslCerts() {
    sslLoading = true;
    try {
      sslCerts = await invoke<SslCert[]>('nginx_list_ssl_certs');
      sslError = null;
      statusStore.setLastCommand('certbot certificates', 0, true);
    } catch (e) {
      sslError = String(e);
      uiStore.addToast(`Failed to load certs: ${e}`, 'error');
      statusStore.setLastCommand('certbot certificates', 1, false);
    } finally {
      sslLoading = false;
    }
  }

  async function renewCert(domain: string) {
    uiStore.confirm(
      'Renew Certificate',
      `Run certbot renew for "${domain}"?`,
      async () => {
        renewingCert = domain;
        try {
          const output = await invoke<string>('nginx_renew_cert', { domain });
          statusStore.setLastCommand(`certbot renew --cert-name ${domain}`, 0, true);
          uiStore.addToast(`Cert renewed for ${domain} ✓`, 'success');
          showOutputModal = true;
          outputModalTitle = 'certbot renew output';
          outputModalContent = output;
          await loadSslCerts();
        } catch (e) {
          uiStore.addToast(`Renewal failed: ${e}`, 'error');
          statusStore.setLastCommand(`certbot renew --cert-name ${domain}`, 1, false);
          showOutputModal = true;
          outputModalTitle = 'certbot renew failed';
          outputModalContent = String(e);
        } finally {
          renewingCert = '';
        }
      },
    );
  }

  let lastLoadedAnalyticsLog = $state('');

  async function loadAnalytics(notify = false) {
    analyticsLoading = true;
    try {
      analyticsData = await invoke<NginxLogAnalytics>('nginx_get_log_analytics', {
        path: analyticsLogFile,
        full: analyticsFull,
      });
      analyticsUpdatedAt = new Date().toLocaleTimeString();
      statusStore.setLastCommand(
        `${analyticsFull ? 'full scan' : 'tail -n 15000'} ${analyticsLogFile}`,
        0,
        true,
      );
      lastLoadedAnalyticsLog = analyticsLogFile;
      if (notify) {
        uiStore.addToast(`Refreshed telemetry from ${analyticsLogFile.split('/').pop()}`, 'info');
      }
    } catch (e) {
      uiStore.addToast(`Failed to load analytics: ${e}`, 'error');
      statusStore.setLastCommand(`tail -n 15000 ${analyticsLogFile}`, 1, false);
    } finally {
      analyticsLoading = false;
    }
  }

  async function createProxy() {
    proxyConfigTouched.domain = true;
    proxyConfigTouched.target_ip = true;
    proxyConfigTouched.target_port = true;

    if (!isProxyConfigValid) {
      uiStore.addToast(proxyConfigErrors.domain || proxyConfigErrors.target_ip || proxyConfigErrors.target_port || 'Please resolve proxy form errors', 'warning');
      return;
    }
    proxyLoading = true;
    try {
      const confStr = await invoke<string>('nginx_generate_reverse_proxy', {
        domain: proxyConfig.domain.trim(),
        targetIp: proxyConfig.target_ip.trim(),
        targetPort: proxyConfig.target_port.trim(),
        enableWebsockets: proxyConfig.enable_websockets
      });
      const path = `/etc/nginx/sites-available/${proxyConfig.domain.trim()}.conf`;
      await invoke('nginx_write_config', { path, content: confStr });
      uiStore.addToast(`Reverse Proxy created at ${path} ✓`, 'success');
      showProxyWizard = false;
      proxyConfig = { domain: '', target_ip: '127.0.0.1', target_port: '8080', enable_websockets: false };
      proxyConfigTouched = { domain: false, target_ip: false, target_port: false };
      await loadSites();
      await loadStats();
    } catch (e) {
      uiStore.addToast(`Proxy creation failed: ${e}`, 'error');
      showOutputModal = true;
      outputModalTitle = 'Proxy Creation Failed';
      outputModalContent = String(e);
    } finally {
      proxyLoading = false;
    }
  }

  // Five destinations; the seventh tab set collapses into scope switches.
  const navTabs: { id: string; label: string; icon: LucideIcon }[] = [
    { id: 'overview', label: 'Overview', icon: Activity },
    { id: 'sites', label: 'Sites', icon: Globe },
    { id: 'files', label: 'Files', icon: FolderOpen },
    { id: 'logs', label: 'Logs', icon: FileText },
    { id: 'ssl', label: 'Certificates', icon: Lock },
  ];

  const fileScopes: { id: string; label: string; icon: LucideIcon }[] = [
    { id: 'editor', label: 'Configuration', icon: FileCode },
    { id: 'www', label: 'Web root', icon: FolderOpen },
  ];

  const logScopes: { id: string; label: string; icon: LucideIcon }[] = [
    { id: 'logs', label: 'Stream', icon: FileText },
    { id: 'analytics', label: 'Analytics', icon: BarChart2 },
  ];

  const activeNav = $derived(
    activeTab === 'editor' || activeTab === 'www'
      ? 'files'
      : activeTab === 'analytics'
        ? 'logs'
        : activeTab
  );

  function selectNav(id: string) {
    if (id === 'files') {
      activeTab = activeTab === 'www' ? 'www' : 'editor';
    } else if (id === 'logs') {
      activeTab = activeTab === 'analytics' ? 'analytics' : 'logs';
    } else {
      activeTab = id as typeof activeTab;
    }
  }

  $effect(() => {
    if (uiStore.targetSubTab && ['overview', 'sites', 'editor', 'www', 'logs', 'analytics', 'ssl'].includes(uiStore.targetSubTab)) {
      activeTab = uiStore.targetSubTab as any;
      uiStore.targetSubTab = null;
    }
  });

  let loadedTabs = new Set<string>();
  let prevActiveTab = '';

  $effect(() => {
    const currentTab = activeTab;
    if (currentTab !== prevActiveTab) {
      prevActiveTab = currentTab;
      if (currentTab === 'editor' && !loadedTabs.has('editor')) {
        loadedTabs.add('editor');
        loadConfigs();
      } else if (currentTab === 'sites' && !loadedTabs.has('sites')) {
        loadedTabs.add('sites');
        loadSites();
      } else if (currentTab === 'www' && !loadedTabs.has('www')) {
        loadedTabs.add('www');
        loadWww();
      } else if (currentTab === 'logs') {
        // Always re-list: the set depends on the current privileges, so a
        // refresh after enabling admin mode must pick up the new files.
        loadedTabs.add('logs');
        loadLogFiles();
      } else if (currentTab === 'analytics') {
        if (!analyticsData || analyticsLogFile !== lastLoadedAnalyticsLog) {
          loadAnalytics(false);
        }
      } else if (currentTab === 'ssl' && !loadedTabs.has('ssl')) {
        loadedTabs.add('ssl');
        if (hasCertbot) loadSslCerts();
      }
    }
  });

  function hasChanges() {
    return editorContent !== savedContent;
  }

  // Leaving the module unmounts the editor and would discard the draft.
  $effect(() => {
    if (!hasChanges()) return;
    return uiStore.registerLeaveGuard(hasChanges);
  });
</script>

<!-- ─── Page ──────────────────────────────────────────────────────────── -->
<div class="module-page">
  <!-- Header -->
  <PageHeader 
    title="Nginx Manager" 
    subtitle={loading ? 'Checking nginx…' : installInfo?.installed ? `${installInfo.version} — Manage web server configs, sites, and files` : 'nginx is not installed on this system'} 
    
  >
    <TabGroup
      size="sm"
      tabs={navTabs}
      activeTab={activeNav}
      onchange={selectNav}
    />

    {#if activeNav === 'logs'}
      <div class="custom-range-container">
        <Select bind:value={timeRange} onchange={handleRangeChange} size="sm" style="width: 140px;" ariaLabel="Log time range">
          <option value="all">All Logs</option>
          <option value="1">Last 24 Hours</option>
          <option value="3">Last 3 Days</option>
          <option value="7">Last 7 Days</option>
          <option value="30">Last 30 Days</option>
          <option value="custom">{customRangeLabel}</option>
        </Select>

        {#if timeRange === 'custom' && showCustomPopover}
          <div bind:this={popoverContainer} class="custom-range-popover">
            <div class="popover-row">
              <span class="popover-label">From</span>
              <DatePicker bind:value={customStartDate} placeholder="Start date" />
              <input type="time" bind:value={customStartTime} class="log-dt" />
            </div>
            <div class="popover-row" style="margin-top: 10px;">
              <span class="popover-label">To</span>
              <DatePicker bind:value={customEndDate} placeholder="End date" />
              <input type="time" bind:value={customEndTime} class="log-dt" />
            </div>
            <div class="popover-actions">
              <button type="button" class="popover-btn apply-btn" onclick={() => { showCustomPopover = false; }}>
                Apply
              </button>
              <button type="button" class="popover-btn cancel-btn" onclick={() => { showCustomPopover = false; if (!customStartDate) timeRange = 'all'; }}>
                Cancel
              </button>
            </div>
          </div>
        {/if}
      </div>
    {/if}
    {#if uiStore.advancedFeatures && aiStore.enabled && installInfo?.installed}
      <Button variant="outline" size="sm" onclick={() => showAiNginxPromptBox = !showAiNginxPromptBox} title="Generate NGINX configuration block with AI">
        <Sparkles size={14} style="color:var(--color-accent);" /> AI Config Generator
      </Button>
    {/if}
  </PageHeader>

  {#if uiStore.advancedFeatures && showAiNginxPromptBox}
    <div style="margin: 0 0 16px 0; padding: 14px 16px; background: rgba(0,218,243,0.06); border: 1px solid rgba(0,218,243,0.2); border-radius: 10px; display: flex; flex-direction: column; gap: 10px;">
      <div style="display: flex; align-items: center; justify-content: space-between;">
        <span style="font-size: 13px; font-weight: 600; color: var(--color-text-primary); display: flex; align-items: center; gap: 6px;">
          <Sparkles size={15} style="color: var(--color-accent);" /> AI NGINX Server Block Generator
        </span>
        <button type="button" onclick={() => showAiNginxPromptBox = false} style="background:none; border:none; color:var(--color-text-muted); cursor:pointer; font-size:12px;">Cancel</button>
      </div>
      <div style="display: flex; gap: 8px;">
        <input
          type="text"
          bind:value={aiNginxPrompt}
          placeholder="e.g. Create a reverse proxy for Node.js app on port 3000 with SSL redirect for example.com..."
          onkeydown={(e) => { if (e.key === 'Enter') triggerAiNginxGen(); }}
          style="flex: 1; padding: 8px 12px; background: var(--color-bg-card); border: 1px solid var(--color-border); border-radius: 6px; color: var(--color-text-primary); font-size: 12.5px;"
        />
        <Button variant="primary" size="sm" onclick={triggerAiNginxGen} disabled={!aiNginxPrompt.trim()}>
          Generate Config
        </Button>
      </div>
    </div>
  {/if}

  {#if loading}
    <div style="padding:48px 32px;display:flex;flex-direction:column;align-items:center;justify-content:center;gap:16px;color:var(--color-text-muted)">
      <div style="position:relative; width:48px; height:48px; display:flex; align-items:center; justify-content:center; border-radius:50%; background:var(--color-bg-raised);">
        <RefreshCw size={24} class="animate-spin-slow" style="color:var(--color-accent)" />
      </div>
      <span style="font-weight:500">Checking nginx installation…</span>
    </div>
  {:else if !installInfo?.installed}
    <!-- ─── Not Installed State ─── -->
    <div class="not-installed">
      <div class="ni-icon"><Server size={48} /></div>
      <h2>nginx is not installed on your system</h2>
      <p>Install nginx to use this module.</p>
      <div class="ni-cmds">
        <div class="ni-cmd">
          <span class="ni-cmd-label">Fedora / RHEL:</span>
          <code>sudo dnf install nginx</code>
        </div>
        <div class="ni-cmd">
          <span class="ni-cmd-label">Debian / Ubuntu:</span>
          <code>sudo apt install nginx</code>
        </div>
        <div class="ni-cmd">
          <span class="ni-cmd-label">Arch:</span>
          <code>sudo pacman -S nginx</code>
        </div>
      </div>
      <Button variant="primary" class="" onclick={init} disabled={loading}>
        <RefreshCw size={14} class={loading ? 'animate-spin-slow' : ''} /> Recheck
      </Button>
    </div>
  {:else}
    <!-- ─── Controls: tab-local filters and actions ─── -->
    <div class="controls-row">
      <div class="nginx-tab-scope">
        {#if activeNav === 'files'}
          <TabGroup
            size="sm"
            tabs={fileScopes}
            activeTab={activeTab}
            onchange={(id) => (activeTab = id as typeof activeTab)}
          />
        {:else if activeNav === 'logs'}
          <TabGroup
            size="sm"
            tabs={logScopes}
            activeTab={activeTab}
            onchange={(id) => (activeTab = id as typeof activeTab)}
          />
        {/if}
      </div>

      <div class="tab-actions">
        {#if activeTab === 'sites'}
          <button class="header-refresh-btn" onclick={loadSites} disabled={sitesLoading} id="nginx-refresh-sites" title="Reload sites" aria-label="Reload sites">
            <RefreshCw size={13} class={sitesLoading ? 'animate-spin-slow' : ''} />
          </button>
          <Button variant="primary" class="btn-sm" onclick={() => (showNewSiteForm = true)} id="nginx-new-site">
            <Plus size={13} /> New Site
          </Button>
          <Button variant="outline" class="btn-sm" onclick={() => (showProxyWizard = true)} id="nginx-new-proxy">
            <Globe size={13} /> New Proxy
          </Button>
        {:else if activeTab === 'editor'}
          <button class="header-refresh-btn" onclick={loadConfigs} disabled={editorLoading} id="nginx-refresh-configs" title="Reload configuration files" aria-label="Reload configuration files">
            <RefreshCw size={13} class={editorLoading ? 'animate-spin-slow' : ''} />
          </button>
          <Button variant="outline" class="btn-sm" onclick={() => { showBackups = !showBackups; if (showBackups) loadBackups(); }} id="nginx-show-backups">
            <ArchiveRestore size={13} /> Backups ({backups.length})
          </Button>
        {:else if activeTab === 'www'}
          <button class="header-refresh-btn" onclick={loadWww} disabled={wwwLoading} id="nginx-refresh-www" title="Reload web root" aria-label="Reload web root"><RefreshCw size={13} class={wwwLoading ? 'animate-spin-slow' : ''} /></button>
          <Button variant="primary" class="btn-sm" onclick={() => { showNewDirForm = !showNewDirForm; newDirParent = '/var/www'; }} id="nginx-new-dir">
            <FolderPlus size={13} /> New Dir
          </Button>
        {:else if activeTab === 'logs'}
          <div style="width: 260px; max-width: 280px; flex-shrink: 0;">
            <Select bind:value={selectedLog} onchange={() => loadLog()} size="sm" id="nginx-log-select" ariaLabel="Log file">
              {#if selectedLog && !logFiles.includes(selectedLog)}
                <option value={selectedLog}>{selectedLog.split('/').pop()} • Custom</option>
              {/if}
              {#each logFiles as lf}
                {@const name = lf.split('/').pop() || lf}
                {@const isRotated = name.includes('-') || name.endsWith('.gz') || name.includes('.1')}
                <option value={lf}>{name} {isRotated ? '• Archive' : '• Active'}</option>
              {/each}
            </Select>
          </div>
          <div style="flex: 1; min-width: 200px;">
            <SearchBar bind:value={logFilter} placeholder="Filter logs (e.g. /api, 404, 192.168, GET)…" style="margin:0; width: 100%;" />
          </div>
          <div style="display:flex; gap:6px; align-items:center; flex-shrink:0;">
            <button class="header-refresh-btn" onclick={() => loadLogFiles()} disabled={logLoading} id="nginx-log-refresh" title="Reload log files and this log" aria-label="Reload log files and this log">
              <RefreshCw size={13} class={logLoading ? 'animate-spin-slow' : ''} />
            </button>
            <Button variant={logAutoRefresh ? 'primary' : 'outline'} size="sm" onclick={toggleAutoRefresh} id="nginx-log-auto">
              <Clock size={13} /> {logAutoRefresh ? 'Live: On' : 'Live: Off'}
            </Button>
            <button class="export-action-btn" onclick={exportLog} id="nginx-log-export" title="Export this log" aria-label="Export this log">
              <Download size={13} />
              <ChevronDown size={11} style="opacity:0.7;" />
            </button>
            <KebabMenu align="right" title="Log actions">
              <button
                class="menu-item"
                style="color: var(--color-error);"
                onclick={confirmClearLog}
                id="nginx-log-clear"
              >
                <Trash2 size={13} /> Clear log
              </button>
            </KebabMenu>
          </div>
        {:else if activeTab === 'ssl'}
          <button class="header-refresh-btn" onclick={loadSslCerts} disabled={sslLoading} id="nginx-refresh-ssl" title="Reload certificates" aria-label="Reload certificates">
            <RefreshCw size={13} class={sslLoading ? 'animate-spin-slow' : ''} />
          </button>
        {/if}
      </div>
    </div>

    <!-- ─── Tab Content ─── -->
    <div class="tab-content module-content-scroll">

      <!-- ══ OVERVIEW ══════════════════════════════════════════════════════ -->
            {#if activeTab === 'overview'}
        <NginxOverviewTab
          bind:activeTab
          {detectedOverviewPorts}
          {firstTestError}
          {hasCertbot}
          {installInfo}
          {loadServiceStatus}
          {loadSites}
          {loadStats}
          {loadTestResult}
          bind:newSite
          {nginxServiceActions}
          {requestServiceAction}
          {runTest}
          {serviceLoading}
          {serviceStatus}
          bind:showNewSiteForm
          {sites}
          {sitesLoading}
          {sslCerts}
          {stats}
          {statsLoading}
          {testAndReload}
          {testLoading}
          {testResult}
          {totalProxiesCount}
        />
      {:else if activeTab === 'sites'}
        <NginxSitesTab
          {confirmDeleteSite}
          {filteredSites}
          {findPm2ForProxy}
          {handleSiteContextMenu}
          {jumpToPm2Process}
          {jumpToSiteLogs}
          {loadSites}
          {openCloneModal}
          {openQuickSsl}
          {openSiteInEditor}
          {openSiteInspector}
          bind:showNewSiteForm
          {siteAriaSort}
          bind:siteSearchQuery
          {siteSortAsc}
          {siteSortIndicator}
          {siteSortKey}
          {siteSourceCounts}
          bind:siteSourceFilter
          {siteSourceFilters}
          {sites}
          {sitesError}
          {sitesLoading}
          {sortSitesBy}
          {toggleLoadingFor}
          {toggleSite}
          {visibleSites}
        />
      {:else if activeTab === 'editor'}
        <NginxEditorTab
          {configSaving}
          {configs}
          bind:editorContent
          {editorLoading}
          {getDiff}
          {hasChanges}
          {saveConfig}
          {selectConfig}
          {selectedConfig}
          bind:showDiff
          {sites}
          bind:wordWrap
        />
      {:else if activeTab === 'www'}
        <NginxWwwTab
          {confirmDeleteWww}
          {createDir}
          {doRename}
          {expandedPaths}
          {formatSize}
          {handleWwwContextMenu}
          {loadWww}
          bind:newDirName
          bind:newDirParent
          bind:renameValue
          bind:renamingEntry
          {selectedWwwEntry}
          bind:showNewDirForm
          {uploadFile}
          {viewWwwFile}
          {wwwEntries}
          {wwwFileContent}
          {wwwFileLoading}
          {wwwLoading}
          bind:wwwWrapLines
        />
      {:else if activeTab === 'logs'}
        <NginxLogsTab
          bind:activeSiteContext
          {copyLogLine}
          bind:expandedLogIndex
          {filteredLogEntries}
          {loadLog}
          {logError}
          bind:logFilter
          {logLevelClass}
          {logLoading}
          {logStats}
          bind:logStatusFilter
          bind:logViewMode
          {rawLineSeverity}
          {rawLines}
          {rawLogContent}
          bind:rawWrap
          {selectedLog}
        />
      {:else if activeTab === 'analytics'}
        <NginxAnalyticsTab
          bind:activeSiteContext
          {analyticsData}
          bind:analyticsFull
          {analyticsLoading}
          bind:analyticsLogFile
          {analyticsUpdatedAt}
          {exportAnalytics}
          {formatBytes}
          {loadAnalytics}
          {logFiles}
          {newestAccessArchive}
        />
      {:else if activeTab === 'ssl'}
        <NginxSslTab
          {hasCertbot}
          {loadSslCerts}
          {renewCert}
          {renewingCert}
          {sslCerts}
          {sslError}
          {sslLoading}
        />
      {/if}
    </div>
  {/if}
</div>

<!-- ─── WWW Tree Node Snippet ─────────────────────────────────────────────── -->

<!-- ─── Shared Right-Click Context Menus ─────────────────────────────────── -->
{#if siteContextMenu.site}
  <ContextMenu
    bind:isOpen={siteContextMenu.visible}
    x={siteContextMenu.x}
    y={siteContextMenu.y}
    title={siteContextMenu.site.name}
    icon={Globe}
    items={siteContextItems(siteContextMenu.site)}
    onclose={() => { siteContextMenu.visible = false; }}
  />
{/if}

{#if wwwContextMenu.visible || wwwContextMenu.entry}
  <ContextMenu
    bind:isOpen={wwwContextMenu.visible}
    x={wwwContextMenu.x}
    y={wwwContextMenu.y}
    title={wwwContextMenu.entry?.name ?? '/var/www Root'}
    icon={wwwContextMenu.entry ? (wwwContextMenu.entry.is_dir ? FolderOpen : FileText) : FolderOpen}
    items={wwwContextItems(wwwContextMenu.entry)}
    onclose={() => { wwwContextMenu.visible = false; }}
  />
{/if}

<!-- ─── Modals ─────────────────────────────────────────────────────────────── -->

<!-- nginx -t result modal -->
{#if showTestModal && modalTestResult}
  <div use:portal class="modal-backdrop"
    onclick={() => (showTestModal = false)}
    onkeydown={(e) => e.key === 'Escape' && (showTestModal = false)}
    role="dialog" aria-modal="true" tabindex="-1"
  >
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <!-- svelte-ignore a11y_click_events_have_key_events -->
    <div class="modal"
      onclick={(e) => e.stopPropagation()}
      onkeydown={(e) => e.stopPropagation()}
      role="document"
    >
      <div class="modal-header">
        <div class="modal-title {modalTestResult.passed ? 'modal-pass' : 'modal-fail'}">
          {#if modalTestResult.passed}
            <CheckCircle size={20} /> nginx -t Passed
          {:else}
            <XCircle size={20} /> nginx -t Failed
          {/if}
        </div>
        <span class="modal-ts">{modalTestResult.timestamp}</span>
      </div>
      <pre class="modal-output">{modalTestResult.output}</pre>
      <div class="modal-footer">
        <Button variant="primary" class="" onclick={() => (showTestModal = false)} id="nginx-close-test-modal">
          Close
        </Button>
      </div>
    </div>
  </div>
{/if}

<!-- General output modal -->
{#if showOutputModal}
  <div use:portal class="modal-backdrop"
    onclick={() => (showOutputModal = false)}
    onkeydown={(e) => e.key === 'Escape' && (showOutputModal = false)}
    role="dialog" aria-modal="true" tabindex="-1"
  >
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <!-- svelte-ignore a11y_click_events_have_key_events -->
    <div class="modal modal-wide"
      onclick={(e) => e.stopPropagation()}
      onkeydown={(e) => e.stopPropagation()}
      role="document"
    >
      <div class="modal-header">
        <div class="modal-title">{outputModalTitle}</div>
      </div>
      <pre class="modal-output">{outputModalContent}</pre>
      <div class="modal-footer">
        <Button variant="primary" class="" onclick={() => (showOutputModal = false)} id="nginx-close-output-modal">
          Close
        </Button>
      </div>
    </div>
  </div>
{/if}

<SideDrawer bind:isOpen={showProxyWizard} title="Reverse Proxy Wizard" width="460px">
  <div style="display:flex; flex-direction:column; gap:16px; padding-top:8px;">
    <div style="font-size:13px; color:var(--color-text-secondary); line-height:1.5;">
      Quickly configure Nginx as a reverse proxy for another local or remote service. This generator creates a new site configuration routing all HTTP traffic for a specific domain to your target server.
    </div>

    <!-- Active PM2 Apps Auto-Linker -->
    {#if pm2ProcessesForProxy.length > 0}
      <div style="background:var(--color-bg-raised); border:1px solid var(--color-border); border-radius:8px; padding:12px; display:flex; flex-direction:column; gap:8px;">
        <div style="display:flex; align-items:center; justify-content:space-between;">
          <div style="display:flex; align-items:center; gap:6px; font-size:12px; font-weight:600; color:var(--color-text-primary);">
            <Zap size={13} style="color:var(--color-accent);" />
            <span>Auto-Link Running PM2 Application</span>
          </div>
          <span style="font-size:10.5px; color:var(--color-text-muted);">{pm2ProcessesForProxy.filter(p => p.status === 'online').length} online</span>
        </div>
        <div style="display:flex; gap:6px; flex-wrap:wrap;">
          {#each pm2ProcessesForProxy as p}
            <button
              type="button"
              onclick={() => linkPm2AppToProxy(p)}
              style="display:inline-flex; align-items:center; gap:6px; padding:5px 10px; border-radius:6px; font-size:11.5px; font-family:inherit; cursor:pointer; background:var(--color-bg-surface); border:1px solid var(--color-border-subtle); color:var(--color-text-primary); transition:all 0.15s ease;"
              title="Click to auto-fill reverse proxy for {p.name}"
            >
              <span style="width:7px; height:7px; border-radius:50%; background:{p.status === 'online' ? 'var(--color-success, #10b981)' : 'var(--color-text-muted)'}"></span>
              <span style="font-weight:600;">{p.name}</span>
              <span style="font-family:var(--font-mono); font-size:10.5px; color:var(--color-text-muted);">#{p.pm_id}</span>
              <span style="font-family:var(--font-mono); font-size:10.5px; color:var(--color-accent); font-weight:600; padding:1px 4px; background:var(--color-accent-muted, rgba(0,218,243,0.1)); border-radius:4px;">:{extractPortFromPm2(p)}</span>
            </button>
          {/each}
        </div>
      </div>
    {/if}

    <div class="form-group" style="display:flex; flex-direction:column; gap:6px;">
      <label for="proxy-domain" style="font-size:12px; font-weight:600; color:var(--color-text-primary);">Domain Name <span style="color:var(--color-error, #f43f5e)">*</span></label>
      <input
        id="proxy-domain"
        type="text"
        class="input"
        class:input-error={proxyConfigTouched.domain && proxyConfigErrors.domain}
        bind:value={proxyConfig.domain}
        oninput={() => proxyConfigTouched.domain = true}
        placeholder="e.g. app.example.com or myapp.local"
      />
      {#if proxyConfigTouched.domain && proxyConfigErrors.domain}
        <small style="color:var(--color-error, #f43f5e); font-size:11px; font-weight:500;">{proxyConfigErrors.domain}</small>
      {/if}
    </div>

    <div style="display:flex; gap:16px;">
      <div class="form-group" style="display:flex; flex-direction:column; gap:6px; flex:2;">
        <label for="proxy-target" style="font-size:12px; font-weight:600; color:var(--color-text-primary);">Target IP / Host <span style="color:var(--color-error, #f43f5e)">*</span></label>
        <input
          id="proxy-target"
          type="text"
          class="input"
          class:input-error={proxyConfigTouched.target_ip && proxyConfigErrors.target_ip}
          bind:value={proxyConfig.target_ip}
          oninput={() => proxyConfigTouched.target_ip = true}
          placeholder="127.0.0.1"
        />
        {#if proxyConfigTouched.target_ip && proxyConfigErrors.target_ip}
          <small style="color:var(--color-error, #f43f5e); font-size:11px; font-weight:500;">{proxyConfigErrors.target_ip}</small>
        {/if}
      </div>
      <div class="form-group" style="display:flex; flex-direction:column; gap:6px; flex:1;">
        <label for="proxy-port" style="font-size:12px; font-weight:600; color:var(--color-text-primary);">Target Port <span style="color:var(--color-error, #f43f5e)">*</span></label>
        <input
          id="proxy-port"
          type="text"
          class="input"
          class:input-error={proxyConfigTouched.target_port && proxyConfigErrors.target_port}
          bind:value={proxyConfig.target_port}
          oninput={() => proxyConfigTouched.target_port = true}
          placeholder="8080"
        />
        {#if proxyConfigTouched.target_port && proxyConfigErrors.target_port}
          <small style="color:var(--color-error, #f43f5e); font-size:11px; font-weight:500;">{proxyConfigErrors.target_port}</small>
        {/if}
      </div>
    </div>

    <div class="form-group" style="display:flex; align-items:center; justify-content:space-between; padding:12px; background:var(--color-bg-raised); border-radius:8px; border:1px solid var(--color-border);">
      <div style="display:flex; flex-direction:column; gap:4px;">
        <span style="font-size:13px; font-weight:600; color:var(--color-text-primary);">Enable WebSockets</span>
        <span style="font-size:11.5px; color:var(--color-text-secondary);">Add Upgrade and Connection headers</span>
      </div>
      <Toggle checked={proxyConfig.enable_websockets} onToggle={(val) => proxyConfig.enable_websockets = val} />
    </div>

    <div style="padding:12px; background:var(--color-bg-raised); border-left:3px solid var(--color-accent); border-radius:4px; margin-top:4px;">
      <span style="font-size:12px; font-weight:600; color:var(--color-text-primary); display:block; margin-bottom:4px;">Note on SSL/HTTPS</span>
      <span style="font-size:12px; color:var(--color-text-secondary); line-height:1.4; display:block;">
        This wizard generates a standard HTTP (Port 80) configuration. To secure this proxy with HTTPS, use the <strong>SSL / Certbot</strong> tab to request a certificate after the site is created.
      </span>
    </div>

    <div style="display:flex; justify-content:flex-end; gap:12px; margin-top:8px;">
      <Button variant="outline" onclick={() => showProxyWizard = false}>Cancel</Button>
      <Button variant="primary" disabled={proxyLoading} onclick={createProxy}>
        {proxyLoading ? 'Generating...' : 'Generate Proxy'}
      </Button>
    </div>
  </div>
</SideDrawer>

<!-- ══ SITE INSPECTOR DRAWER ═════════════════════════════════════════════════ -->
<SideDrawer bind:isOpen={showInspectDrawer} title="Site Inspector — {inspectingSite?.name || 'Config'}" width="720px">
  {#if inspectingSite}
    <div class="inspect-drawer-body">
      <!-- Metadata Summary Card -->
      <div class="inspect-meta-card">
        <div class="inspect-meta-row inspect-meta-status-row">
          <span class="inspect-label">Status</span>
          <div class="inspect-badges">
            <span class="badge {inspectingSite.enabled ? 'badge-success' : 'badge-muted'}">
              {inspectingSite.enabled ? 'Enabled' : 'Disabled'}
            </span>
            <span class="badge badge-muted">{inspectingSite.source}</span>
            {#if inspectingSite.has_ssl}
              <span class="badge badge-success"><Lock size={10} /> SSL</span>
            {:else}
              <span class="badge badge-warning">HTTP only</span>
            {/if}
            {#if inspectingSite.ports && inspectingSite.ports.length > 0}
              <span class="badge badge-outline">Ports: {inspectingSite.ports.join(', ')}</span>
            {/if}
          </div>
        </div>

        <div class="inspect-meta-row">
          <span class="inspect-label">File Path</span>
          <div class="inspect-path-row">
            <code class="inspect-path-code">{inspectingSite.path}</code>
            <button
              type="button"
              class="inspect-copy-icon-btn"
              title="Copy file path"
              aria-label="Copy file path"
              onclick={() => { navigator.clipboard.writeText(inspectingSite!.path); uiStore.addToast('Copied path', 'info'); }}
            >
              <Copy size={12} />
            </button>
          </div>
        </div>

        {#if inspectingSite.domains && inspectingSite.domains.length > 0}
          <div class="inspect-meta-row inspect-meta-top">
            <span class="inspect-label">Domains</span>
            <div class="inspect-pill-list">
              {#each inspectingSite.domains as dom}
                <span class="inspect-pill domain" title={dom}>
                  <Globe size={11} />
                  <span>{dom}</span>
                </span>
              {/each}
            </div>
          </div>
        {/if}

        {#if inspectingSite.proxies && inspectingSite.proxies.length > 0}
          <div class="inspect-meta-row inspect-meta-top">
            <span class="inspect-label">Proxy Pass</span>
            <div class="inspect-pill-list">
              {#each inspectingSite.proxies as prx}
                {@const pm2Match = findPm2ForProxy(prx)}
                {#if pm2Match}
                  <button
                    type="button"
                    class="inspect-pill proxy pm2-linked"
                    title={`Open PM2 app "${pm2Match.name}" (${pm2Match.status})`}
                    onclick={() => { showInspectDrawer = false; jumpToPm2Process(pm2Match); }}
                  >
                    <ArrowUpRight size={11} />
                    <span>{prx} · {pm2Match.name}</span>
                  </button>
                {:else}
                  <span class="inspect-pill proxy" title={prx}>
                    <ArrowUpRight size={11} />
                    <span>{prx}</span>
                  </span>
                {/if}
              {/each}
            </div>
          </div>
        {/if}
      </div>

      <!-- Inspector Action Toolbar -->
      <div class="inspect-toolbar">
        <div class="inspect-toolbar-group">
          <Button variant="primary" size="xs" onclick={() => { showInspectDrawer = false; openSiteInEditor(inspectingSite!); }}>
            <FileCode size={12} />
            <span>Open in Full Editor</span>
          </Button>
          <Button variant="outline" size="xs" onclick={() => { showInspectDrawer = false; openCloneModal(inspectingSite!); }}>
            <Copy size={12} />
            <span>Clone Site</span>
          </Button>
          <Button variant="outline" size="xs" onclick={() => { showInspectDrawer = false; jumpToSiteLogs(inspectingSite!, 'analytics'); }}>
            <BarChart2 size={12} />
            <span>View Logs</span>
          </Button>
        </div>

        <div class="inspect-toolbar-group">
          <Button
            variant={inspectWrapLines ? 'primary' : 'outline'}
            size="xs"
            onclick={() => inspectWrapLines = !inspectWrapLines}
            title="Toggle word wrap"
          >
            <WrapText size={12} />
            <span>Wrap</span>
          </Button>
          <Button
            variant="outline"
            size="xs"
            onclick={() => { navigator.clipboard.writeText(inspectingContent); uiStore.addToast('Copied config to clipboard', 'info'); }}
            title="Copy full configuration"
          >
            <Copy size={12} />
            <span>Copy</span>
          </Button>
        </div>
      </div>

      <!-- Config Code Viewport with Side-by-Side Gutter -->
      {#if inspectingLoading}
        <div class="center-state" style="padding:60px 0;"><div class="spinner"></div></div>
      {:else}
        {@const lines = (inspectingContent || '').split('\n')}
        <div class="inspect-code-header">
          <span class="inspect-code-filename">{inspectingSite.path.split('/').pop()}</span>
          <span class="inspect-code-count">{lines.length} lines</span>
        </div>
        <div class="inspect-code-viewport" class:wrap-lines={inspectWrapLines}>
          <div class="inspect-code-rows">
            {#each lines as line, i}
              {@const trimmed = line.trim()}
              {@const lineKind = trimmed.startsWith('#')
                ? 'comment'
                : /^(?:server|location|upstream|http|events|if|types|map)\b.*\{$/.test(trimmed) || trimmed === '}'
                  ? 'block'
                  : trimmed.length > 0
                    ? 'directive'
                    : 'empty'}
              <div class="inspect-code-row {lineKind}">
                <div class="inspect-gutter-num" aria-hidden="true">{i + 1}</div>
                <div class="inspect-code-line">{line || '\u00A0'}</div>
              </div>
            {/each}
          </div>
        </div>
      {/if}
    </div>
  {/if}
</SideDrawer>

<!-- ══ BACKUPS DRAWER ═══════════════════════════════════════════════════════ -->
<SideDrawer
  bind:isOpen={showBackups}
  title="Configuration backups"
  subtitle="One revision is kept for every write"
  width="460px"
>
  {#if backupsLoading}
    <div class="center-state"><div class="spinner-sm"></div></div>
  {:else if backups.length === 0}
    <EmptyState
      icon={ArchiveRestore}
      title="No backups yet"
      description="Every configuration write creates one revision here, so you can restore the previous version."
    />
  {:else}
    <div class="backups-list">
      {#each backups as bk}
        <div class="backup-item">
          <div>
            <div class="backup-name">{bk.filename}</div>
            <div class="backup-ts">{bk.timestamp}</div>
          </div>
          <Button
            variant="outline"
            size="sm"
            onclick={() => restoreBackup(bk)}
            id={`nginx-restore-${bk.filename}`}
          >
            <ArchiveRestore size={11} /> Restore
          </Button>
        </div>
      {/each}
    </div>
  {/if}
</SideDrawer>

<!-- ══ NEW SITE DRAWER ══════════════════════════════════════════════════════ -->
<SideDrawer
  bind:isOpen={showNewSiteForm}
  title="New site"
  subtitle="Virtual host configuration"
  width="520px"
>
  {#snippet headerActions()}
    <Button variant="ghost" size="sm" onclick={() => (showNewSiteForm = false)} disabled={newSiteLoading}>
      Cancel
    </Button>
    <Button variant="primary" size="sm" onclick={createSite} disabled={newSiteLoading}>
      {#if newSiteLoading}<div class="spinner-sm"></div>{/if}
      Create site
    </Button>
  {/snippet}

  <div class="new-site-form">
    <section class="drawer-section">
      <h4 class="drawer-section-title">Identity</h4>
      <Input
        id="nginx-site-name"
        label="Server name (domain)"
        bind:value={newSite.server_name}
        placeholder="example.com"
      />
      <Input
        id="nginx-site-port"
        label="Port"
        type="number"
        min={1}
        max={65535}
        bind:value={newSite.port}
      />
    </section>

    <section class="drawer-section">
      <h4 class="drawer-section-title">Content</h4>
      <div class="toggle-row">
        <div class="toggle-row-text">
          <span class="toggle-row-label">Reverse proxy</span>
          <span class="toggle-row-hint">Forward requests to an app instead of serving files.</span>
        </div>
        <Toggle checked={newSite.is_proxy} onchange={(value) => (newSite.is_proxy = value)} />
      </div>

      {#if newSite.is_proxy}
        <Input
          id="nginx-site-proxy-url"
          label="Proxy target URL"
          bind:value={newSite.proxy_url}
          placeholder="http://localhost:3000"
        />
      {:else}
        <Input
          id="nginx-site-root"
          label="Root directory"
          bind:value={newSite.root_dir}
          placeholder="/var/www/html"
        />
        <Input id="nginx-site-index" label="Index file" bind:value={newSite.index_file} />
      {/if}
    </section>

    <section class="drawer-section">
      <h4 class="drawer-section-title">Error pages</h4>
      <div class="toggle-row">
        <div class="toggle-row-text">
          <span class="toggle-row-label">404 page</span>
          <span class="toggle-row-hint">Serve a custom page for missing files.</span>
        </div>
        <Toggle checked={newSite.enable_404} onchange={(value) => (newSite.enable_404 = value)} />
      </div>
      <div class="toggle-row">
        <div class="toggle-row-text">
          <span class="toggle-row-label">50x pages</span>
          <span class="toggle-row-hint">Serve a custom page for server errors.</span>
        </div>
        <Toggle checked={newSite.enable_50x} onchange={(value) => (newSite.enable_50x = value)} />
      </div>
    </section>
  </div>
</SideDrawer>

<!-- ══ CLONE SITE DRAWER ═════════════════════════════════════════════════════ -->
<SideDrawer bind:isOpen={showCloneDrawer} title="Clone Site Configuration" width="460px">
  {#if cloningSite}
    <div style="display:flex; flex-direction:column; gap:16px; padding-top:4px;">
      <div class="drawer-banner">
        <Copy size={16} class="text-accent" />
        <span style="font-size:12.5px; color:var(--color-text-secondary); line-height:1.4;">
          Duplicate <strong>{cloningSite.name}</strong> from <code>{cloningSite.source}</code> into a new isolated virtual host configuration.
        </span>
      </div>

      <div class="form-group" style="display:flex; flex-direction:column; gap:6px;">
        <label for="clone-new-name" style="font-size:12px; font-weight:600; color:var(--color-text-primary);">New Config File Name</label>
        <input 
          id="clone-new-name"
          type="text" 
          class="input" 
          bind:value={cloneNewName} 
          placeholder="my-new-site.conf" 
          style="font-family:var(--font-mono); font-size:12px;"
        />
        <span style="font-size:11px; color:var(--color-text-muted);">Will be saved in {cloningSite.source === 'sites-available' ? '/etc/nginx/sites-available/' : '/etc/nginx/conf.d/'}</span>
      </div>

      <div class="form-group" style="display:flex; flex-direction:column; gap:6px;">
        <label for="clone-new-domain" style="font-size:12px; font-weight:600; color:var(--color-text-primary);">New Server Name / Domain (Optional)</label>
        <input 
          id="clone-new-domain"
          type="text" 
          class="input" 
          bind:value={cloneNewDomain} 
          placeholder="newdomain.com" 
          style="font-family:var(--font-mono); font-size:12px;"
        />
        <span style="font-size:11px; color:var(--color-text-muted);">If provided, replaces the <code>server_name</code> line automatically</span>
      </div>

      <div style="display:flex; justify-content:flex-end; gap:12px; margin-top:8px;">
        <Button variant="outline" onclick={() => showCloneDrawer = false}>Cancel</Button>
        <Button variant="primary" disabled={cloneLoading} onclick={executeCloneSite}>
          {#if cloneLoading}<div class="spinner-sm"></div>{/if}
          <span>Clone Site</span>
        </Button>
      </div>
    </div>
  {/if}
</SideDrawer>

<!-- ══ QUICK SSL ISSUE DRAWER ════════════════════════════════════════════════ -->
<SideDrawer bind:isOpen={showSslIssueDrawer} title="Issue Let's Encrypt SSL" width="480px">
  {#if sslIssueSite}
    <div style="display:flex; flex-direction:column; gap:16px; padding-top:4px;">
      {#if !hasCertbot}
        <div class="drawer-banner" style="background:rgba(239,68,68,0.08); border:1px solid rgba(239,68,68,0.25); flex-direction:column; gap:8px;">
          <div style="display:flex; align-items:center; gap:8px;">
            <AlertTriangle size={16} class="text-error" />
            <span style="font-size:13px; font-weight:600; color:var(--color-text-primary);">
              Certbot is not installed
            </span>
          </div>
          <span style="font-size:12px; color:var(--color-text-secondary); line-height:1.4;">
            Install Certbot and the Nginx plugin on your system to issue automated SSL certificates:
          </span>
          <div style="display:flex; align-items:center; justify-content:space-between; background:var(--color-bg-base); border:1px solid var(--color-border); border-radius:6px; padding:6px 10px;">
            <code style="font-family:var(--font-mono); font-size:11.5px; color:var(--color-accent);">sudo dnf install certbot python3-certbot-nginx</code>
            <button 
              type="button" 
              class="inspect-copy-icon-btn" 
              onclick={() => { navigator.clipboard.writeText('sudo dnf install certbot python3-certbot-nginx'); uiStore.addToast('Copied installation command', 'info'); }}
              title="Copy installation command"
            >
              <Copy size={13} />
            </button>
          </div>
        </div>
      {:else}
        <div class="drawer-banner ssl-banner">
          <Lock size={16} class="text-success" />
          <span style="font-size:12.5px; color:var(--color-text-secondary); line-height:1.4;">
            Automated SSL certificate request via Certbot for <strong>{sslIssueSite.name}</strong>.
          </span>
        </div>
      {/if}

      <div class="form-group" style="display:flex; flex-direction:column; gap:6px;">
        <label for="ssl-issue-domain" style="font-size:12px; font-weight:600; color:var(--color-text-primary);">Domain Name</label>
        <input 
          id="ssl-issue-domain"
          type="text" 
          class="input" 
          bind:value={sslIssueDomain} 
          placeholder="e.g. app.example.com" 
          style="font-family:var(--font-mono); font-size:12px;"
        />
        <span style="font-size:11px; color:var(--color-text-muted);">Ensure your public DNS A/AAAA records point to this server</span>
      </div>

      <div class="form-group" style="display:flex; flex-direction:column; gap:6px;">
        <label for="ssl-issue-email" style="font-size:12px; font-weight:600; color:var(--color-text-primary);">Admin Email (Optional for Expiry Alerts)</label>
        <input 
          id="ssl-issue-email"
          type="email" 
          class="input" 
          bind:value={sslIssueEmail} 
          placeholder="admin@example.com" 
          style="font-size:12px;"
        />
      </div>

      <div style="display:flex; justify-content:flex-end; gap:12px; margin-top:8px;">
        <Button variant="outline" onclick={() => showSslIssueDrawer = false}>Cancel</Button>
        <Button variant="primary" disabled={sslIssueLoading || !hasCertbot} onclick={executeIssueSsl}>
          {#if sslIssueLoading}<div class="spinner-sm"></div>{/if}
          <Sparkles size={13} />
          <span>Issue &amp; Install Certificate</span>
        </Button>
      </div>
    </div>
  {/if}
</SideDrawer>

<!-- Universal Config Diff Modal for Nginx -->
{#if selectedConfig}
  <ConfigDiffModal
    bind:show={showConfigDiffModal}
    filePath={selectedConfig.path}
    title="Review Nginx Configuration Changes"
    oldContent={savedContent}
    newContent={editorContent}
    warningMessage={selectedConfig.path === '/etc/nginx/nginx.conf' ? 'Notice: You are modifying the primary server configuration file (/etc/nginx/nginx.conf). An automatic safety backup will be created, and syntax will be tested with nginx -t.' : ''}
    isSaving={configSaving}
    onconfirm={async () => {
      await executeSaveConfig();
      showConfigDiffModal = false;
    }}
    oncancel={() => showConfigDiffModal = false}
  />
{/if}


<style>
.module-page { overflow: hidden; }
.tab-content { flex: 1; overflow-y: auto; padding: 0; }
.not-installed {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 16px;
    flex: 1;
    padding: 48px;
    text-align: center;
  }
.ni-icon { color: var(--color-text-muted); }
.not-installed h2 { font-size: 22px; color: var(--color-text-primary); margin: 0; }
.not-installed p { color: var(--color-text-secondary); margin: 0; }
.ni-cmds { display: flex; flex-direction: column; gap: 10px; margin: 8px 0; width: 100%; max-width: 500px; }
.ni-cmd {
    display: flex;
    align-items: center;
    gap: 12px;
    background: var(--color-bg-raised);
    border: 1px solid var(--color-border);
    border-radius: 10px;
    padding: 12px 16px;
  }
.ni-cmd-label { font-size: 12px; color: var(--color-text-muted); white-space: nowrap; }
.ni-cmd code { font-family: var(--font-mono); font-size: 13px; color: var(--color-accent-soft); }
.inspect-drawer-body {
    display: flex;
    flex-direction: column;
    gap: 12px;
    height: 100%;
    min-height: 0;
  }
.inspect-meta-card {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 12px 14px;
    background: var(--color-bg-raised);
    border: 1px solid var(--color-border);
    border-radius: 10px;
  }
.inspect-meta-row {
    display: flex;
    align-items: center;
    gap: 10px;
    font-size: 12px;
    min-width: 0;
  }
.inspect-meta-row.inspect-meta-top {
    align-items: flex-start;
  }
.inspect-label {
    min-width: 72px;
    flex-shrink: 0;
    font-size: 11px;
    font-weight: 600;
    color: var(--color-text-muted);
    line-height: 22px;
  }
.inspect-badges {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
  }
.inspect-path-row {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    flex: 1;
  }
.inspect-path-code {
    font-family: var(--font-mono);
    font-size: 11.5px;
    color: var(--color-accent);
    background: var(--color-bg-base);
    border: 1px solid var(--color-border-subtle);
    border-radius: 5px;
    padding: 2px 7px;
    word-break: break-all;
  }
.inspect-copy-icon-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 24px;
    height: 24px;
    flex-shrink: 0;
    border: 1px solid transparent;
    border-radius: 5px;
    background: transparent;
    color: var(--color-text-muted);
    cursor: pointer;
    transition: color 0.15s ease, background 0.15s ease, border-color 0.15s ease;
  }
.inspect-copy-icon-btn:hover {
    color: var(--color-text-primary);
    background: var(--color-bg-hover);
    border-color: var(--color-border);
  }
.inspect-pill-list {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
    min-width: 0;
    flex: 1;
  }
.inspect-pill {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    max-width: 100%;
    padding: 2px 8px;
    border-radius: 6px;
    font-size: 11px;
    font-family: var(--font-mono);
    line-height: 1.45;
    font-weight: 500;
    background: var(--color-bg-base);
    border: 1px solid var(--color-border);
    color: var(--color-text-secondary);
  }
.inspect-pill > span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
.inspect-pill.domain {
    color: var(--color-accent);
  }
.inspect-pill.pm2-linked {
    cursor: pointer;
    color: var(--color-text-primary);
    border-color: color-mix(in srgb, var(--color-accent) 40%, var(--color-border));
  }
.inspect-pill.pm2-linked:hover {
    border-color: var(--color-accent);
    background: var(--color-bg-hover);
  }
.inspect-toolbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    flex-wrap: wrap;
  }
.inspect-toolbar-group {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
  }
.inspect-code-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 6px 12px;
    margin-bottom: -12px;
    background: var(--color-bg-raised);
    border: 1px solid var(--color-border);
    border-bottom: none;
    border-radius: 8px 8px 0 0;
    font-size: 11px;
    font-family: var(--font-mono);
  }
.inspect-code-filename {
    color: var(--color-text-primary);
    font-weight: 600;
  }
.inspect-code-count {
    color: var(--color-text-muted);
  }
.inspect-code-viewport {
    flex: 1;
    display: flex;
    flex-direction: column;
    overflow: auto;
    max-height: calc(100vh - 340px);
    min-height: 220px;
    background: var(--color-bg-card);
    border: 1px solid var(--color-border);
    border-radius: 0 0 8px 8px;
    font-family: var(--font-mono);
    font-size: 12px;
    line-height: 1.65;
  }
.inspect-code-rows {
    display: flex;
    flex-direction: column;
    width: 100%;
    min-width: fit-content;
    padding: 6px 0;
  }
.inspect-code-row {
    display: flex;
    align-items: flex-start;
    width: 100%;
    transition: background 0.1s ease;
  }
.inspect-code-row:hover {
    background: var(--color-bg-hover);
  }
.inspect-gutter-num {
    padding: 0 12px 0 8px;
    min-width: 44px;
    text-align: right;
    user-select: none;
    color: var(--color-text-muted);
    font-size: 11px;
    opacity: 0.65;
    border-right: 1px solid var(--color-border-subtle);
    background: var(--color-bg-base);
    flex-shrink: 0;
    line-height: 1.65;
    font-variant-numeric: tabular-nums;
  }
.inspect-code-line {
    flex: 1;
    padding: 0 16px 0 12px;
    color: var(--color-text-primary);
    white-space: pre;
    font-family: var(--font-mono);
    font-size: 12px;
    line-height: 1.65;
  }
.inspect-code-row.comment .inspect-code-line {
    color: var(--color-text-muted);
    font-style: italic;
  }
.inspect-code-row.block .inspect-code-line {
    color: var(--color-accent);
    font-weight: 600;
  }
.inspect-code-viewport.wrap-lines .inspect-code-rows {
    min-width: 0;
  }
.inspect-code-viewport.wrap-lines .inspect-code-line {
    white-space: pre-wrap;
    word-break: break-word;
  }
.drawer-banner {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    padding: 12px 14px;
    background: rgba(0, 218, 243, 0.06);
    border: 1px solid rgba(0, 218, 243, 0.18);
    border-radius: 8px;
  }
.drawer-banner.ssl-banner {
    background: rgba(16, 185, 129, 0.06);
    border-color: rgba(16, 185, 129, 0.2);
  }
.new-site-form { margin-bottom: 8px; }
.backups-list { display: flex; flex-direction: column; gap: 10px; }
.backup-item {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 10px 12px;
    border-bottom: 1px solid var(--color-border);
    font-size: 12px;
  }
.backup-name { font-family: var(--font-mono); color: var(--color-text-primary); font-size: 11px; word-break: break-all; }
.backup-ts { color: var(--color-text-muted); font-size: 10px; }
.custom-range-container {
    position: relative;
    display: inline-block;
  }
.custom-range-popover {
    position: absolute;
    top: calc(100% + 6px);
    right: 0;
    z-index: 100;
    width: 310px;
    background: var(--color-bg-popover, var(--color-bg-card, #0d1c2d));
    border: 1px solid var(--color-border);
    border-radius: 8px;
    padding: 14px;
    box-shadow: 0 10px 25px -5px rgba(0, 0, 0, 0.45);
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
    color: var(--color-text-muted);
    letter-spacing: 0.5px;
  }
.popover-row .log-dt {
    width: 100%;
    box-sizing: border-box;
    padding: 6px 10px;
    background: var(--color-bg-base);
    border: 1px solid var(--color-border);
    border-radius: 6px;
    color: var(--color-text-primary);
    font-size: 12px;
    font-family: var(--font-mono);
    outline: none;
    color-scheme: dark;
  }
.popover-row .log-dt:focus {
    border-color: var(--color-accent);
  }
.popover-actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 14px;
    border-top: 1px solid var(--color-bg-hover);
    padding-top: 10px;
  }
.popover-btn {
    font-family: inherit;
    font-size: 11px;
    font-weight: 600;
    padding: 5px 12px;
    border-radius: 6px;
    cursor: pointer;
    border: none;
    transition: all 0.15s ease;
  }
.apply-btn {
    background: var(--color-accent);
    color: #0f172a;
  }
.apply-btn:hover {
    background: #00b9cf;
  }
.cancel-btn {
    background: var(--color-bg-hover);
    color: var(--color-text-secondary);
  }
.cancel-btn:hover {
    background: rgba(255, 255, 255, 0.15);
    color: var(--color-text-primary);
  }
.modal-header { display: flex; align-items: center; justify-content: space-between; margin-bottom: 16px; }
.modal-title {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 16px;
    font-weight: 700;
    color: var(--color-text-primary);
  }
.modal-title.modal-pass { color: var(--color-success); }
.modal-title.modal-fail { color: var(--color-error); }
.modal-ts { font-size: 11px; color: var(--color-text-muted); }
.modal-output {
    background: rgba(0,0,0,0.3);
    border: 1px solid var(--color-border);
    border-radius: 10px;
    padding: 16px;
    font-size: 12px;
    line-height: 1.5;
    overflow: auto;
    max-height: 300px;
    max-width: 600px;
    min-width: 400px;
    color: var(--color-text-secondary);
  }
.modal-footer { display: flex; justify-content: flex-end; margin-top: 20px; }
.modal-wide .modal-output { max-width: 700px; min-width: 500px; }
.new-site-form {
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
.drawer-section {
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 14px;
    border: 1px solid var(--color-border);
    border-radius: 10px;
    background: var(--color-bg-card);
  }
.drawer-section-title {
    margin: 0;
    font-size: 10.5px;
    font-weight: 700;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--color-text-muted);
  }
.toggle-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    padding: 2px 0;
  }
.toggle-row + .toggle-row {
    border-top: 1px solid var(--color-border);
    padding-top: 10px;
  }
.toggle-row-text {
    display: flex;
    flex-direction: column;
    gap: 1px;
    min-width: 0;
  }
.toggle-row-label {
    font-size: 12.5px;
    color: var(--color-text-primary);
  }
.toggle-row-hint {
    font-size: 11px;
    color: var(--color-text-muted);
  }
@keyframes pulse {0%, 100% { opacity: 1; transform: scale(1); }50% { opacity: 0.5; transform: scale(0.9); }
}
</style>
