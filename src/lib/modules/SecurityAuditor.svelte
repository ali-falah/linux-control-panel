<script lang="ts">
  import { onMount } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { open } from '@tauri-apps/plugin-shell';
  import { downloadDir } from '@tauri-apps/api/path';
  import { uiStore } from '../stores/ui.svelte.ts';
  import { statusStore } from '../stores/status.svelte.ts';
  import PageHeader from '../components/PageHeader.svelte';
  import Button from '../components/ui/Button.svelte';
  import TabGroup from '../components/ui/TabGroup.svelte';
  import EmptyState from '../components/ui/EmptyState.svelte';
  import GuideBanner from '../components/ui/GuideBanner.svelte';
  import ContextMenu, { type ContextMenuItem } from '../components/ui/ContextMenu.svelte';
  import { safeExport } from '../utils/safeExport.ts';
  import {
    Shield, ShieldAlert, ShieldCheck, Info, CheckCircle2,
    AlertTriangle, XCircle, RefreshCw, Lock, Zap, Download,
    Server, Cpu, User, FolderLock, Network, Settings,
    ExternalLink, RotateCcw, FolderOpen, ChevronDown, Sparkles, EyeOff, Eye
  } from '@lucide/svelte';
  import AiSecurityAdvisorModal from '../components/AiSecurityAdvisorModal.svelte';
  import { aiStore, getHardcodedFix } from '../stores/aiStore.svelte.ts';
  import SecurityScoreOverview from './security-auditor/SecurityScoreOverview.svelte';
  import SecurityFindings from './security-auditor/SecurityFindings.svelte';

  // ── Types ──────────────────────────────────────────────────────────────────
  interface SecurityFinding {
    id: string;
    title: string;
    description: string;
    severity: 'Critical' | 'Warning' | 'Good' | 'Info';
    countermeasure: string;
    category: string;
    has_auto_fix: boolean;
    is_resolved: boolean;
    reference?: string | null;
    tamper_flag?: string | null;
  }

  interface CategoryScore {
    category: string;
    score: number;
    max_score: number;
    issues: number;
  }

  interface SecurityReport {
    score: number;
    findings: SecurityFinding[];
    category_scores: CategoryScore[];
  }

  // ── State & Cache Initialization ───────────────────────────────────────────
  const HISTORY_KEY = 'security_score_history';
  const CACHE_KEY = 'security_report_cache_v2';
  const MAX_HISTORY = 12;

  function sanitizeReport(rep: SecurityReport | null): SecurityReport | null {
    if (!rep || !Array.isArray(rep.findings)) return rep;
    const seen = new Set<string>();
    const sanitizedFindings = rep.findings.map((f, idx) => {
      let id = f.id || `finding_${idx}`;
      if (seen.has(id)) {
        id = `${id}_${idx}`;
      }
      seen.add(id);
      return { ...f, id };
    });
    return { ...rep, findings: sanitizedFindings };
  }

  function getInitialCache(): SecurityReport | null {
    try {
      const raw = sessionStorage.getItem(CACHE_KEY);
      if (raw) return sanitizeReport(JSON.parse(raw));
    } catch {}
    return null;
  }

  const initialCache = getInitialCache();
  let report = $state<SecurityReport | null>(initialCache);
  let loading = $state(initialCache === null);
  let fixingId = $state<string | null>(null);
  let activeCategory = $state(
    uiStore.securityCategoryFilter
      ? uiStore.securityCategoryFilter
      : uiStore.targetSubTab
      ? uiStore.targetSubTab
      : 'all'
  );
  let activeSeverity = $state<'Critical' | 'Warning' | 'Good' | 'all'>(
    uiStore.securitySeverityFilter ? uiStore.securitySeverityFilter : 'all'
  );
  if (uiStore.securitySeverityFilter) {
    uiStore.securitySeverityFilter = null;
  }
  if (uiStore.securityCategoryFilter) {
    uiStore.securityCategoryFilter = null;
  }
  if (uiStore.targetSubTab) {
    uiStore.targetSubTab = null;
  }
  let scoreHistory = $state<number[]>([]);
  let expandedId = $state<string | null>(null);
  let showExportDropdown = $state(false);
  let exportMenuPos = $state({ x: 0, y: 0 });
  /** Tracks tamper-flagged findings the user has explicitly acknowledged this session */
  let reviewedTamperIds = $state<string[]>([]);

  // The trigger is a component, so the menu is anchored from the click target
  // rather than from a bound element.
  function toggleExportDropdown(trigger: EventTarget | null) {
    const rect = (trigger as HTMLElement | null)?.getBoundingClientRect();
    if (rect) exportMenuPos = { x: rect.right, y: rect.bottom + 6 };
    showExportDropdown = !showExportDropdown;
  }

  const exportDropdownItems: ContextMenuItem[] = [
    { label: 'Export HTML Report', icon: Download, action: () => safeExport(exportHtmlReport) },
    { label: 'Export JSON Data', icon: Download, action: () => safeExport(exportReport) },
  ];

  // ── Category config ────────────────────────────────────────────────────────
  const CATEGORIES = [
    { id: 'all',               label: 'All Checks' },
    { id: 'SSH Hardening',     label: 'SSH' },
    { id: 'Kernel Hardening',  label: 'Kernel' },
    { id: 'User & Auth',       label: 'User & Auth' },
    { id: 'Filesystem',        label: 'Filesystem' },
    { id: 'Network & Services',label: 'Network' },
    { id: 'System Hygiene',    label: 'System' },
    { id: 'Runtime Threats',   label: 'Runtime Threats' },
  ];

  const CAT_ICONS: Record<string, any> = {
    'SSH Hardening':      Server,
    'Kernel Hardening':   Cpu,
    'User & Auth':        User,
    'Filesystem':         FolderLock,
    'Network & Services': Network,
    'System Hygiene':     Settings,
    'Runtime Threats':    ShieldAlert,
  };

  let activeView = $state<'all' | 'muted'>('all');

  // ── Muted / Ignored Findings State ─────────────────────────────────────────
  const MUTED_KEY = 'security_audit_muted_ids_v1';
  let mutedIds = $state<string[]>([]);

  function loadMuted() {
    try {
      const raw = localStorage.getItem(MUTED_KEY);
      if (raw) mutedIds = JSON.parse(raw);
    } catch { mutedIds = []; }
  }

  // Effective score taking weighted category scores and muted items into account
  let effectiveScore = $derived.by(() => {
    if (!report) return 0;
    if (mutedIds.length === 0) {
      return report.score;
    }
    const activeFindings = report.findings.filter(f => !mutedIds.includes(f.id));
    if (activeFindings.length === 0) return 100;

    const hasUnmutedCritical = activeFindings.some(f => f.severity === 'Critical' && !f.is_resolved);
    let totalCur = 0;
    let totalMax = 0;
    for (const cs of report.category_scores) {
      const catFindings = activeFindings.filter(f => f.category === cs.category);
      const catPassed = catFindings.filter(f => f.is_resolved).length;
      if (catFindings.length > 0) {
        const catPct = Math.round((catPassed / catFindings.length) * 100);
        totalCur += (catPct * cs.max_score) / 100;
        totalMax += cs.max_score;
      }
    }
    const rawScore = totalMax > 0 ? Math.round((totalCur / totalMax) * 100) : 100;
    return hasUnmutedCritical ? Math.min(rawScore, 60) : rawScore;
  });

  // ── Computed ───────────────────────────────────────────────────────────────
  let filteredFindings = $derived.by(() => {
    if (!report) return [];
    const sorted = [...report.findings].sort((a, b) => {
      const sevOrder = { Critical: 0, Warning: 1, Info: 2, Good: 3 };
      if (a.is_resolved !== b.is_resolved) return a.is_resolved ? 1 : -1;
      return (sevOrder[a.severity] ?? 9) - (sevOrder[b.severity] ?? 9);
    });
    let items = sorted;
    if (activeCategory !== 'all') {
      items = items.filter(f => f.category === activeCategory);
    }
    if (activeSeverity !== 'all') {
      if (activeSeverity === 'Good') {
        items = items.filter(f => f.is_resolved);
      } else {
        items = items.filter(f => f.severity === activeSeverity && !f.is_resolved);
      }
    }
    if (activeView === 'muted') {
      items = items.filter(f => mutedIds.includes(f.id));
    }
    return items;
  });

  let tabsWithCounts = $derived.by(() => {
    if (!report) return CATEGORIES.map(c => ({ id: c.id, label: c.label, count: undefined }));
    return CATEGORIES.map(c => {
      const issues = c.id === 'all'
        ? report!.findings.filter(f => !f.is_resolved && !mutedIds.includes(f.id)).length
        : report!.findings.filter(f => f.category === c.id && !f.is_resolved && !mutedIds.includes(f.id)).length;
      return { id: c.id, label: c.label, count: issues > 0 ? issues : undefined };
    });
  });

  let totalIssues = $derived(report ? report.findings.filter(f => !f.is_resolved && !mutedIds.includes(f.id)).length : 0);
  let criticalCount = $derived(report ? report.findings.filter(f => f.severity === 'Critical' && !f.is_resolved && !mutedIds.includes(f.id)).length : 0);

  function loadHistory() {
    try {
      const raw = localStorage.getItem(HISTORY_KEY);
      if (raw) scoreHistory = JSON.parse(raw);
    } catch { scoreHistory = []; }
  }

  function saveHistory(score: number) {
    scoreHistory = [...scoreHistory.slice(-(MAX_HISTORY - 1)), score];
    try { localStorage.setItem(HISTORY_KEY, JSON.stringify(scoreHistory)); } catch {}
  }

  function saveCache(rep: SecurityReport) {
    try {
      sessionStorage.setItem(CACHE_KEY, JSON.stringify(rep));
    } catch {}
  }

  function applyReport(res: SecurityReport) {
    const sanitized = sanitizeReport(res);
    report = sanitized;
    if (sanitized) {
      saveCache(sanitized);
      saveHistory(effectiveScore);
    }
    statusStore.setLastCommand('security_audit_executed', 0, true);
  }

  // ── Audit ──────────────────────────────────────────────────────────────────
  async function runAudit(forceRefresh: boolean | MouseEvent = true, isBackground = false): Promise<SecurityReport | null> {
    if (!isBackground) {
      loading = true;
    }
    const shouldForce = typeof forceRefresh === 'boolean' ? forceRefresh : true;
    try {
      const res = await invoke<SecurityReport>('security_run_audit', { forceRefresh: shouldForce });
      if (res && res.findings) {
        applyReport(res);
        return res;
      }
    } catch (e) {
      uiStore.addToast(`Audit scan error: ${e}`, 'error');
      statusStore.setLastCommand('security_run_audit', 1, false);
    } finally {
      loading = false;
    }
    return null;
  }

  onMount(() => {
    loadHistory();
    loadMuted();

    // If cache exists, render immediately and refresh in background; else fetch fresh
    const hasCache = !!report;
    runAudit(false, hasCache);

    const handleReaudit = (event: Event) => {
      const freshReport = (event as CustomEvent<SecurityReport>).detail;
      if (freshReport?.findings) applyReport(freshReport);
      else runAudit(true, false);
    };
    window.addEventListener('security-audit-run', handleReaudit);
    return () => window.removeEventListener('security-audit-run', handleReaudit);
  });

  // ── Fix handlers ───────────────────────────────────────────────────────────

  /** Apply firewall hardening (named helper action) and refresh the audit.
   *  The backend is pinned before the first attempt so the confirmation
   *  retry targets exactly the backend the user was shown. */
  async function applyFirewallHardening(backend: string, confirmed: boolean) {
    const message = await invoke<string>('security_fix_firewall', { backend, confirmed });
    invoke('security_log_fix', {
      findingId: 'firewall',
      findingTitle: 'System Firewall Service',
      action: 'apply',
      outcome: message,
    }).catch(() => {});
    const freshReport = await runAudit(true);
    const verified = freshReport?.findings.find(item => item.id === 'firewall')?.is_resolved;
    if (verified) uiStore.addToast(`Fix verified: ${message}`, 'success');
    else uiStore.addToast('The command completed, but the rescan still reports this finding. It may need a reboot or manual review.', 'warning');
  }

  /** Generic kernel param fix/revert helper */
  async function fixKernelParam(finding: SecurityFinding, key: string, secureValue: string, defaultValue: string) {
    const enable = !finding.is_resolved;
    const action = enable ? 'Apply Hardening' : 'Revert to Default';
    const risk = enable
      ? `This will set ${key}=${secureValue} and persist it in /etc/sysctl.d/99-security-hardening.conf.`
      : `This will revert ${key} to ${defaultValue}. The system will be less hardened.`;

    uiStore.confirm(action, risk, async () => {
      fixingId = finding.id;
      try {
        const msg = await invoke<string>('security_fix_kernel_param', {
          key, value: secureValue, revertValue: defaultValue, enable,
        });
        uiStore.addToast(msg, 'success');
        // ── Audit log ────────────────────────────────────────────────────────
        invoke('security_log_fix', {
          findingId: finding.id,
          findingTitle: finding.title,
          action: enable ? 'apply' : 'revert',
          outcome: msg,
        }).catch(() => {});
        await runAudit();
      } catch (e) {
        uiStore.addToast(`Failed: ${e}`, 'error');
      } finally { fixingId = null; }
    }, !enable);
  }

  async function handleFix(finding: SecurityFinding) {
    switch (finding.id) {
      // ── SSH Hardening ────────────────────────────────────────────────────
      case 'ssh_root': {
        const enable = !finding.is_resolved;
        uiStore.confirm(
          enable ? 'Disable SSH Root Login' : 'Enable SSH Root Login',
          enable ? 'PermitRootLogin will be set to no in sshd_config. Root login via SSH will be blocked.'
                 : 'PermitRootLogin will be set to yes. Root can log in directly via SSH. NOT RECOMMENDED.',
          async () => {
            fixingId = finding.id;
            try {
              const msg = await invoke<string>('security_fix_root_ssh', { enable });
              uiStore.addToast(msg, 'success');
              invoke('security_log_fix', { findingId: finding.id, findingTitle: finding.title, action: enable ? 'apply' : 'revert', outcome: msg }).catch(() => {});
              await runAudit();
            } catch (e) { uiStore.addToast(`Failed: ${e}`, 'error'); }
            finally { fixingId = null; }
          }, !enable
        );
        break;
      }

      case 'ssh_pass_auth': {
        const enable = !finding.is_resolved;
        uiStore.confirm(
          enable ? 'Disable Password Authentication' : 'Enable Password Authentication',
          enable ? 'PasswordAuthentication will be set to no. Only SSH keys will be allowed. Make sure your SSH key is added!'
                 : 'PasswordAuthentication will be set to yes.',
          async () => {
            fixingId = finding.id;
            try {
              const msg = await invoke<string>('security_fix_ssh_param', {
                param: 'PasswordAuthentication', value: 'no', revertValue: 'yes', enable
              });
              uiStore.addToast(msg, 'success');
              invoke('security_log_fix', { findingId: finding.id, findingTitle: finding.title, action: enable ? 'apply' : 'revert', outcome: msg }).catch(() => {});
              await runAudit();
            } catch (e) { uiStore.addToast(`Failed: ${e}`, 'error'); }
            finally { fixingId = null; }
          }, !enable
        );
        break;
      }

      case 'ssh_max_auth': {
        const enable = !finding.is_resolved;
        uiStore.confirm(
          enable ? 'Set MaxAuthTries to 4' : 'Revert MaxAuthTries',
          enable ? 'MaxAuthTries will be set to 4 in sshd_config to limit brute force attempts.'
                 : 'MaxAuthTries setting will be removed.',
          async () => {
            fixingId = finding.id;
            try {
              const msg = await invoke<string>('security_fix_ssh_param', {
                param: 'MaxAuthTries', value: '4', revertValue: '6', enable
              });
              uiStore.addToast(msg, 'success');
              invoke('security_log_fix', { findingId: finding.id, findingTitle: finding.title, action: enable ? 'apply' : 'revert', outcome: msg }).catch(() => {});
              await runAudit();
            } catch (e) { uiStore.addToast(`Failed: ${e}`, 'error'); }
            finally { fixingId = null; }
          }, !enable
        );
        break;
      }

      case 'ssh_grace': {
        const enable = !finding.is_resolved;
        uiStore.confirm(
          enable ? 'Set LoginGraceTime to 60s' : 'Revert LoginGraceTime',
          enable ? 'LoginGraceTime will be set to 60 in sshd_config to disconnect unauthenticated clients quickly.'
                 : 'LoginGraceTime setting will be removed.',
          async () => {
            fixingId = finding.id;
            try {
              const msg = await invoke<string>('security_fix_ssh_param', {
                param: 'LoginGraceTime', value: '60', revertValue: '120', enable
              });
              uiStore.addToast(msg, 'success');
              invoke('security_log_fix', { findingId: finding.id, findingTitle: finding.title, action: enable ? 'apply' : 'revert', outcome: msg }).catch(() => {});
              await runAudit();
            } catch (e) { uiStore.addToast(`Failed: ${e}`, 'error'); }
            finally { fixingId = null; }
          }, !enable
        );
        break;
      }

      // ── Network & Firewall ───────────────────────────────────────────────
      case 'firewall': {
        const runFix = async (backend: string, confirmed: boolean) => {
          fixingId = finding.id;
          try {
            await applyFirewallHardening(backend, confirmed);
          } finally {
            fixingId = null;
          }
        };
        let backend: string;
        try {
          backend = await invoke<string>('security_firewall_backend');
        } catch (e) {
          uiStore.addToast(`Failed: ${e}`, 'error');
          break;
        }
        try {
          await runFix(backend, false);
        } catch (e) {
          const message = String(e);
          if (message.startsWith('CONFIRMATION_REQUIRED:')) {
            // The backend requires an explicit acknowledgement because the
            // change can cut network access. Show its message verbatim and
            // retry the same operation with the pinned backend and the
            // confirmation value.
            uiStore.confirm(
              'Enable Firewall Hardening',
              message,
              async () => {
                try {
                  await runFix(backend, true);
                } catch (err) {
                  uiStore.addToast(`Failed: ${err}`, 'error');
                }
              },
              true
            );
          } else {
            uiStore.addToast(`Failed: ${e}`, 'error');
          }
        }
        break;
      }

      // ── Kernel Hardening ─────────────────────────────────────────────────
      case 'kernel_aslr':
        await fixKernelParam(finding, 'kernel.randomize_va_space', '2', '0');
        break;

      case 'kernel_syncookies':
        await fixKernelParam(finding, 'net.ipv4.tcp_syncookies', '1', '0');
        break;

      case 'kernel_ipforward':
        await fixKernelParam(finding, 'net.ipv4.ip_forward', '0', '1');
        break;

      case 'kernel_kptr':
        await fixKernelParam(finding, 'kernel.kptr_restrict', '2', '0');
        break;

      case 'kernel_dmesg':
        await fixKernelParam(finding, 'kernel.dmesg_restrict', '1', '0');
        break;

      case 'kernel_icmp_redirect':
        await fixKernelParam(finding, 'net.ipv4.conf.all.accept_redirects', '0', '1');
        break;

      // ── User & Auth ──────────────────────────────────────────────────────
      case 'pass_policy': {
        uiStore.confirm(
          'Enforce Password Aging Policy',
          'Sets PASS_MAX_DAYS=90 and PASS_MIN_LEN=12 in /etc/login.defs.',
          async () => {
            fixingId = finding.id;
            try {
              const msg = await invoke<string>('security_fix_password_policy');
              uiStore.addToast(msg, 'success');
              invoke('security_log_fix', { findingId: finding.id, findingTitle: finding.title, action: 'apply', outcome: msg }).catch(() => {});
              await runAudit();
            } catch (e) { uiStore.addToast(`Failed: ${e}`, 'error'); }
            finally { fixingId = null; }
          }, false
        );
        break;
      }

      // ── Filesystem ───────────────────────────────────────────────────────
      case 'fs_tmp_sticky': {
        const enable = !finding.is_resolved;
        uiStore.confirm(
          enable ? 'Set Sticky Bit on /tmp and /var/tmp' : 'Remove Sticky Bit',
          enable ? 'Executes chmod +t on /tmp and /var/tmp to prevent users from deleting others\' files.'
                 : 'Executes chmod -t on /tmp and /var/tmp.',
          async () => {
            fixingId = finding.id;
            try {
              const msg = await invoke<string>('security_fix_tmp_sticky', { enable });
              uiStore.addToast(msg, 'success');
              invoke('security_log_fix', { findingId: finding.id, findingTitle: finding.title, action: enable ? 'apply' : 'revert', outcome: msg }).catch(() => {});
              await runAudit();
            } catch (e) { uiStore.addToast(`Failed: ${e}`, 'error'); }
            finally { fixingId = null; }
          }, !enable
        );
        break;
      }

      case 'fs_coredump': {
        await fixKernelParam(finding, 'fs.suid_dumpable', '0', '1');
        break;
      }

      // ── Network & Services ───────────────────────────────────────────────
      case 'net_src_route':
        await fixKernelParam(finding, 'net.ipv4.conf.all.accept_source_route', '0', '1');
        break;

      case 'net_bogus_icmp':
        await fixKernelParam(finding, 'net.ipv4.icmp_ignore_bogus_error_responses', '1', '0');
        break;

      case 'net_martians':
        await fixKernelParam(finding, 'net.ipv4.conf.all.log_martians', '1', '0');
        break;

      // ── System Hygiene ───────────────────────────────────────────────────

      case 'auditd': {
        const enable = !finding.is_resolved;
        uiStore.confirm(
          enable ? 'Enable auditd' : 'Disable auditd',
          enable ? 'Enables the Linux Audit Daemon to log security-relevant events system-wide.'
                 : 'Disables auditd. Security events will no longer be logged. Not recommended.',
          async () => {
            fixingId = finding.id;
            try {
              const msg = await invoke<string>('security_fix_auditd', { enable });
              uiStore.addToast(msg, 'success');
              invoke('security_log_fix', { findingId: finding.id, findingTitle: finding.title, action: enable ? 'apply' : 'revert', outcome: msg }).catch(() => {});
              await runAudit();
            } catch (e) { uiStore.addToast(`Failed: ${e}`, 'error'); }
            finally { fixingId = null; }
          }, !enable
        );
        break;
      }

      case 'time_sync': {
        const enable = !finding.is_resolved;
        uiStore.confirm(
          enable ? 'Enable Time Synchronization' : 'Disable Time Synchronization',
          enable ? 'Enables chronyd or systemd-timesyncd for accurate system time. Required for TLS and log correlation.'
                 : 'Disables time synchronization. System clock will drift. Only do this in air-gapped environments.',
          async () => {
            fixingId = finding.id;
            try {
              const msg = await invoke<string>('security_fix_time_sync', { enable });
              uiStore.addToast(msg, 'success');
              invoke('security_log_fix', { findingId: finding.id, findingTitle: finding.title, action: enable ? 'apply' : 'revert', outcome: msg }).catch(() => {});
              await runAudit();
            } catch (e) { uiStore.addToast(`Failed: ${e}`, 'error'); }
            finally { fixingId = null; }
          }, !enable
        );
        break;
      }

      case 'usbguard': {
        const enable = !finding.is_resolved;
        uiStore.confirm(
          enable ? 'Enable USBGuard' : 'Disable USBGuard',
          enable ? 'Enables USBGuard to control USB device authorization. Existing authorized devices will continue to work.'
                 : 'Disables USBGuard. All USB devices will be accessible without restriction.',
          async () => {
            fixingId = finding.id;
            try {
              const msg = await invoke<string>('security_fix_usbguard', { enable });
              uiStore.addToast(msg, 'success');
              invoke('security_log_fix', { findingId: finding.id, findingTitle: finding.title, action: enable ? 'apply' : 'revert', outcome: msg }).catch(() => {});
              await runAudit();
            } catch (e) { uiStore.addToast(`Failed: ${e}`, 'error'); }
            finally { fixingId = null; }
          }, !enable
        );
        break;
      }

      default:
        {
          const fix = getHardcodedFix(finding.id);
          if (!fix) {
            uiStore.addToast('No auto-fix available for this check. Please remediate manually.', 'info');
            break;
          }
          uiStore.confirm(
            `Apply Hardening: ${fix.label}`,
            `This will apply the following change:\n\n${fix.current_label}  →  ${fix.proposed_label}\n\nTarget: ${fix.target}`,
            async () => {
              fixingId = finding.id;
              try {
                const message = await invoke<string>(fix.tauri_command, fix.tauri_args);
                invoke('security_log_fix', {
                  findingId: finding.id,
                  findingTitle: finding.title,
                  action: 'apply',
                  outcome: message,
                }).catch(() => {});
                const freshReport = await runAudit(true);
                const verified = freshReport?.findings.find(item => item.id === finding.id)?.is_resolved;
                if (verified) uiStore.addToast(`Fix verified: ${fix.label}`, 'success');
                else uiStore.addToast('The command completed, but the rescan still reports this finding. It may need a reboot or manual review.', 'warning');
              } catch (e) {
                uiStore.addToast(`Failed: ${e}`, 'error');
              } finally {
                fixingId = null;
              }
            },
            false
          );
        }
    }
  }

  // ── Helpers ────────────────────────────────────────────────────────────────
  function getSeverityColor(sev: string) {
    if (sev === 'Critical') return 'var(--color-error)';
    if (sev === 'Warning') return 'var(--color-warning)';
    if (sev === 'Good') return 'var(--color-success)';
    return 'var(--color-info)';
  }

  function getScoreColor(score: number) {
    if (score >= 80) return 'var(--color-success)';
    if (score >= 50) return 'var(--color-warning)';
    return 'var(--color-error)';
  }

  function getScoreLabel(score: number) {
    if (score >= 90) return 'Excellent';
    if (score >= 80) return 'Good';
    if (score >= 60) return 'Fair';
    if (score >= 40) return 'Poor';
    return 'Critical Risk';
  }

  function getCategoryIcon(cat: string) {
    return CAT_ICONS[cat] ?? Shield;
  }

  // Sparkline SVG path from score history
  function sparklinePath(history: number[]): string {
    if (history.length < 2) return '';
    const w = 110, h = 26, pad = 2;
    const minV = Math.min(...history);
    const maxV = Math.max(...history);
    const range = Math.max(maxV - minV, 10);
    const pts = history.map((v, i) => {
      const x = pad + (i / (history.length - 1)) * (w - pad * 2);
      const y = h - pad - ((v - minV) / range) * (h - pad * 2);
      return `${x},${y}`;
    });
    return `M${pts.join('L')}`;
  }

  function isRevertable(finding: SecurityFinding): boolean {
    return ['ssh_root','ssh_pass_auth','ssh_max_auth','ssh_grace',
            'kernel_aslr','kernel_syncookies','kernel_ipforward','kernel_kptr',
            'kernel_dmesg','kernel_icmp_redirect',
            'pass_policy','fs_tmp_sticky','fs_coredump',
            'net_src_route','net_bogus_icmp','net_martians',
            'auditd','time_sync','usbguard'].includes(finding.id);
  }

  // Export report as JSON
  /** Write an export through the backend: a Blob + <a>.click() is a silent
      no-op in the Tauri webview, which is why this button did nothing. */
  async function saveExportFile(filename: string, content: string, message: string) {
    try {
      const savedPath = await invoke<string>('export_journal_logs_to_file', { filename, content });
      uiStore.addToast(`${message} Saved to ${savedPath}`, 'success', 6000, 'Open Folder', openDownloadsFolder);
    } catch (e) {
      console.error('Export failed:', e);
      uiStore.addToast(`Export failed: ${e}`, 'error');
    }
  }

  async function exportReport() {
    if (!report) {
      uiStore.addToast('There is no audit report to export yet.', 'warning');
      return;
    }
    const data = {
      generated: new Date().toISOString(),
      score: effectiveScore,
      category_scores: report.category_scores,
      findings: report.findings,
      muted_findings: mutedIds
    };
    await saveExportFile(
      `security-audit-${new Date().toISOString().slice(0, 10)}.json`,
      JSON.stringify(data, null, 2),
      'JSON audit data exported successfully.'
    );
  }

  // Open Downloads Folder in file manager
  async function openDownloadsFolder() {
    try {
      const dir = await downloadDir();
      await invoke('open_folder', { path: dir });
      uiStore.addToast('Opened Downloads folder.', 'info');
    } catch (e) {
      try {
        const user = await invoke<string>('get_current_user');
        await invoke('open_folder', { path: `/home/${user}/Downloads` });
        uiStore.addToast('Opened Downloads folder.', 'info');
      } catch (err) {
        uiStore.addToast(`Could not open folder: ${err}`, 'error');
      }
    }
  }

  // Export report as styled HTML
  async function exportHtmlReport() {
    if (!report) {
      uiStore.addToast('There is no audit report to export yet.', 'warning');
      return;
    }
    const dateStr = new Date().toLocaleString();
    const html = `<!DOCTYPE html>
<html>
<head>
  <meta charset="utf-8"/>
  <title>Linux Security Audit Report - ${dateStr}</title>
  <style>
body { font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif; background: #0f172a; color: #f8fafc; padding: 40px; margin: 0; }
.container { max-width: 900px; margin: 0 auto; background: #1e293b; border-radius: 12px; padding: 32px; box-shadow: 0 10px 25px rgba(0,0,0,0.5); }
:global(.header) { display: flex; justify-content: space-between; align-items: center; border-bottom: 2px solid #334155; padding-bottom: 20px; margin-bottom: 24px; }
.score-badge { font-size: 24px; font-weight: bold; padding: 8px 20px; border-radius: 30px; background: var(--color-accent-muted); color: var(--color-accent); border: 1px solid var(--color-accent); }
.finding-card { background: #0f172a; border-radius: 8px; padding: 16px; margin-bottom: 12px; border-left: 4px solid #94a3b8; }
.finding-card.Critical { border-left-color: #ef4444; }
.finding-card.Warning { border-left-color: #f59e0b; }
.finding-card.Good { border-left-color: #10b981; }
.title { font-weight: bold; font-size: 16px; margin-bottom: 6px; display: flex; justify-content: space-between; }
.badge { font-size: 11px; padding: 2px 8px; border-radius: 4px; text-transform: uppercase; font-weight: bold; }
.badge.Critical { background: rgba(239, 68, 68, 0.2); color: #ef4444; }
.badge.Warning { background: rgba(245, 158, 11, 0.2); color: #f59e0b; }
.badge.Good { background: rgba(16, 185, 129, 0.2); color: #10b981; }
.desc { color: #cbd5e1; font-size: 13px; margin-bottom: 8px; }
.remediation { background: var(--color-accent-muted); border-radius: 6px; padding: 10px; font-size: 12px; color: var(--color-accent); font-family: monospace; }
</style>
</head>
<body>
  <div class="container">
    <div class="header">
      <div>
        <h1 style="margin:0; font-size: 24px;">🛡️ Linux Security Audit Report</h1>
        <p style="margin: 4px 0 0 0; color: #94a3b8; font-size: 13px;">Generated on ${dateStr}</p>
      </div>
      <div class="score-badge">${effectiveScore}% — ${getScoreLabel(effectiveScore)}</div>
    </div>
    <h2 style="font-size: 18px; border-bottom: 1px solid #334155; padding-bottom: 8px;">Audit Findings (${report.findings.length} total)</h2>
    ${report.findings.map(f => `
      <div class="finding-card ${f.severity}">
        <div class="title">
          <span>${f.title} <small style="color:#94a3b8; font-weight:normal;">(${f.category})</small></span>
          <span class="badge ${f.severity}">${f.is_resolved ? 'PASSED' : f.severity}</span>
        </div>
        <div class="desc">${f.description}</div>
        <div class="remediation">💡 <strong>Remediation:</strong> ${f.countermeasure}</div>
      </div>
    `).join('')}
  </div>
</body>
</html>`;

    await saveExportFile(
      `security-audit-report-${new Date().toISOString().slice(0, 10)}.html`,
      html,
      'Formatted HTML compliance report exported.'
    );
  }

  async function openReference(ref: string, title: string) {
    if (!ref) return;
    let url = ref;
    if (!ref.startsWith('http://') && !ref.startsWith('https://')) {
      const query = `${ref} ${title} Linux Hardening`;
      url = `https://www.google.com/search?q=${encodeURIComponent(query)}`;
    }
    try {
      await open(url);
    } catch (e) {
      uiStore.addToast(`Failed to open reference: ${e}`, 'error');
    }
  }

  function triggerAiAdvisor(finding: SecurityFinding) {
    aiStore.explainFinding({
      id: finding.id,
      title: finding.title,
      severity: finding.severity,
      category: finding.category,
      description: finding.description,
      current_value: finding.countermeasure || '',
      recommendation: finding.countermeasure || '',
    });
  }

  onMount(() => {
    if (aiStore.autoCheckOllama) aiStore.checkOllamaStatus();
  });


</script>
<!-- ── Markup ──────────────────────────────────────────────────────────────── -->
<div class="module-page security-auditor">
  <PageHeader title="Security Auditor" subtitle="System Hardening &amp; Security Audit">
    <TabGroup
      size="sm"
      class="header-tabs"
      tabs={tabsWithCounts}
      bind:activeTab={activeCategory}
      disabled={loading}
    />
    <button
      class="header-refresh-btn"
      onclick={() => runAudit(true)}
      disabled={loading}
      title={loading ? 'Scanning the system…' : 'Rescan the security audit'}
      aria-label={loading ? 'Scanning the system' : 'Rescan the security audit'}
    >
      <RefreshCw size={14} class={loading ? 'animate-spin-slow' : ''} />
    </button>
  </PageHeader>

  <div class="content-scroll">
    {#if loading && !report}
      <div class="center-state">
        <div class="scan-animation">
          <Shield size={48} color="var(--color-accent)" />
          <div class="scan-ring"></div>
          <div class="scan-ring ring2"></div>
        </div>
        <div class="scan-label">Analyzing system security configuration...</div>
        <div class="scan-sublabel">Checking SSH, kernel, users, filesystem, network &amp; services</div>
      </div>
    {:else if report}

<SecurityScoreOverview
bind:activeCategory
bind:activeSeverity
bind:activeView
{criticalCount}
{effectiveScore}
{getCategoryIcon}
{getScoreColor}
{getScoreLabel}
{mutedIds}
{report}
{scoreHistory}
{sparklinePath}
/>

<SecurityFindings
bind:activeCategory
bind:activeSeverity
bind:activeView
bind:expandedId
{exportDropdownItems}
{exportMenuPos}
{filteredFindings}
{fixingId}
{getSeverityColor}
{handleFix}
{isRevertable}
{loading}
{mutedIds}
{openReference}
bind:reviewedTamperIds
bind:showExportDropdown
{toggleExportDropdown}
{totalIssues}
{triggerAiAdvisor}
/>
    {:else}
      <div class="center-state">
        <ShieldAlert size={48} color="var(--color-error)" />
        <div class="scan-label">Unable to load security audit</div>
        <div class="scan-sublabel">The audit scan could not be completed. Click below to retry.</div>
        <Button variant="primary" size="sm" onclick={() => runAudit(true)}>
          <RefreshCw size={14} /> Retry Audit
        </Button>
      </div>
    {/if}
  </div>
</div>

<AiSecurityAdvisorModal />

<!-- ── Styles ──────────────────────────────────────────────────────────────── -->
<style>
.module-page.security-auditor {
    display: flex;
    flex-direction: column;
    position: absolute;
    inset: 0;
    padding: 0;
    overflow: hidden;
    background: var(--color-bg-base);
  }
:global(.module-page.security-auditor .header-wrapper) {
    margin-top: 0;
    margin-right: 0;
    margin-left: 0;
    margin-bottom: calc(var(--page-header-gap) - var(--page-content-gap));
    flex-shrink: 0;
  }
.content-scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    overflow-x: hidden;
    scroll-behavior: smooth;
    padding: 0 24px 24px 24px;
    display: flex;
    flex-direction: column;
    -webkit-overflow-scrolling: touch;
    transform: translateZ(0);
  }
.content-scroll::-webkit-scrollbar {
    width: 6px;
  }
.content-scroll::-webkit-scrollbar-track {
    background: transparent;
  }
.content-scroll::-webkit-scrollbar-thumb {
    background: rgba(255, 255, 255, 0.15);
    border-radius: 4px;
  }
.content-scroll::-webkit-scrollbar-thumb:hover {
    background: var(--color-accent);
  }
:global(html.light-mode) .content-scroll::-webkit-scrollbar-thumb {
    background: rgba(0, 0, 0, 0.2);
  }
.center-state {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 16px;
    min-height: 300px;
  }
.scan-animation {
    position: relative;
    width: 80px;
    height: 80px;
    display: flex;
    align-items: center;
    justify-content: center;
  }
.scan-ring {
    position: absolute;
    border-radius: 50%;
    border: 2px solid var(--color-accent);
    opacity: 0;
    animation: scan-pulse 2s ease-out infinite;
  }
.scan-ring { width: 60px; height: 60px; }
.ring2 { width: 80px; height: 80px; animation-delay: 0.6s; }
.scan-label {
    font-size: 15px;
    color: var(--color-text-primary);
    font-weight: 500;
  }
.scan-sublabel {
    font-size: 13px;
    color: var(--color-text-muted);
  }
@keyframes scan-pulse {
    0% { transform: scale(0.8); opacity: 0.8; }
    100% { transform: scale(1.4); opacity: 0; }
  }
@keyframes threat-pulse {
    0%, 100% { box-shadow: 0 0 0 0 rgba(239, 68, 68, 0); }
    50% { box-shadow: 0 0 8px 2px rgba(239, 68, 68, 0.15); }
  }
</style>
