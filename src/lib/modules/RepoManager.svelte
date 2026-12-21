<script lang="ts">
  import SearchBar from '../components/ui/SearchBar.svelte';
  import { tableFeatures } from '../actions/tableFeatures';
  import Button from '../components/ui/Button.svelte';
  import Input from '../components/ui/Input.svelte';
  import Badge from '../components/ui/Badge.svelte';
  import Table from '../components/ui/Table.svelte';
  import Toggle from '../components/ui/Toggle.svelte';
  import FilterChips from '../components/ui/FilterChips.svelte';
  import EmptyState from '../components/ui/EmptyState.svelte';

  import { invoke } from '@tauri-apps/api/core';
  import { RefreshCw, Plus, Database, Settings, Activity, ShieldAlert, AlertTriangle, CheckCircle2, Trash2, Zap, FileX, Power, Package } from '@lucide/svelte';
  import { uiStore } from '../stores/ui.svelte.ts';
  import { statusStore } from '../stores/status.svelte.ts';
  import PageHeader from '../components/PageHeader.svelte';
  import SideDrawer from '../components/SideDrawer.svelte';
  import KebabMenu from '../components/KebabMenu.svelte';
  import ContextMenu, { type ContextMenuItem } from '../components/ui/ContextMenu.svelte';
  import Skeleton from '../components/Skeleton.svelte';
  import TabGroup from '../components/ui/TabGroup.svelte';
  import CoprBrowser from './CoprBrowser.svelte';
  import { portal } from '../actions/portal.ts';
  import RepoList from './repo-manager/RepoList.svelte';
  import RepoEditDrawer from './repo-manager/RepoEditDrawer.svelte';

  interface RepoEntry {
    id: string;
    name: string;
    baseurl: string;
    enabled: boolean;
    file_path: string;
    metalink: string | null;
    mirrorlist: string | null;
    gpgcheck: boolean;
    priority: number | null;
    /** dnf5 reports this repo from a package-owned directory; the file is read-only. */
    system_owned: boolean;
    origin: 'distribution' | 'third-party' | 'user';
    deletable: boolean;
    delete_block_reason: string | null;
    /** RPM/dpkg package that installed this repo file, when one owns it. */
    package_owner: string | null;
  }

  interface BulkDisableResult {
    disabled: number;
    failures: string[];
  }

  interface SpeedResult {
    url: string;
    speed_ms: number | null;
  }

  interface RepoDiagnostic {
    repo_id: string;
    name: string;
    file_path: string;
    enabled: boolean;
    status: 'healthy' | 'slow' | 'unreachable' | 'corrupted' | 'empty' | 'disabled';
    latency_ms: number | null;
    http_status: number | null;
    repomd_valid: boolean;
    error_message: string | null;
    tested_url: string | null;
    is_empty_file: boolean;
    is_corrupted_syntax: boolean;
  }

  let activeTab = $state<'repos' | 'copr'>(
    uiStore.targetSubTab && ['repos', 'copr'].includes(uiStore.targetSubTab)
      ? (uiStore.targetSubTab as any)
      : 'repos'
  );
  if (uiStore.targetSubTab && ['repos', 'copr'].includes(uiStore.targetSubTab)) {
    uiStore.targetSubTab = null;
  }

  let repos = $state<RepoEntry[]>([]);
  let loading = $state(false);
  let loadError = $state<string | null>(null);
  let filter = $state('');
  let statusFilter = $state<'all' | 'enabled' | 'disabled' | 'errors'>('all');
  const statusFilters = [
    { id: 'all', label: 'Total' },
    { id: 'enabled', label: 'Enabled' },
    { id: 'disabled', label: 'Disabled' },
    { id: 'errors', label: 'Issues' },
  ] as const;
  let showAddDialog = $state(false);
  let addUrl = $state('');
  let addLoading = $state(false);
  let togglingId = $state<string | null>(null);

  // Right-click menu for a repository row: the same actions as the Actions column.
  let repoMenu = $state<{ open: boolean; x: number; y: number; repo: RepoEntry | null }>({
    open: false,
    x: 0,
    y: 0,
    repo: null,
  });

  function openRepoContextMenu(event: MouseEvent, repo: RepoEntry) {
    event.preventDefault();
    repoMenu = { open: true, x: event.clientX, y: event.clientY, repo };
  }

  const repoContextItems = $derived.by((): (ContextMenuItem & { title?: string })[] => {
    const repo = repoMenu.repo;
    if (!repo) return [];
    return [
      { label: 'Edit Configuration', icon: Settings, action: () => openEditDrawer(repo) },
      { label: 'Clean Expired Cache', icon: RefreshCw, action: () => cleanCacheForRepo(repo.id) },
      {
        label: 'Test Mirror Speeds',
        icon: Activity,
        action: () => {
          openEditDrawer(repo);
          testSpeeds();
        },
      },
      { label: '', divider: true },
      {
        label: repo.enabled ? 'Disable Repository' : 'Enable Repository',
        icon: Power,
        disabled: togglingId === repo.id,
        action: () => toggleRepo(repo),
      },
      { label: '', divider: true },
      {
        label: 'Delete Repository',
        icon: Trash2,
        danger: true,
        disabled: !repo.deletable,
        title: deleteBlockReason(repo),
        action: () => confirmDeleteRepo(repo),
      },
      ...(ownerPackageRemovable(repo)
        ? [{
            label: ownerPackageActionLabel,
            icon: Package,
            danger: true,
            title: ownerPackageTip(repo.package_owner!),
            action: () => confirmRemoveOwnerPackage(repo),
          }]
        : []),
    ];
  });

  // Diagnostics State
  let validating = $state(false);
  let diagnostics = $state<RepoDiagnostic[]>([]);

  // Edit Side Drawer State
  let editOpen = $state(false);
  let selectedRepo = $state<RepoEntry | null>(null);
  let editName = $state('');
  let editBaseurl = $state('');
  let editMetalink = $state('');
  let editMirrorlist = $state('');
  let editGpgcheck = $state(false);
  let editPriority = $state<number | null>(null);
  let saving = $state(false);

  // Speed Test State
  let testingSpeeds = $state(false);
  let speedResults = $state<SpeedResult[]>([]);

  // repo_id is the primary key; when both sides carry a file path they must
  // agree too, so a filename-derived id cannot borrow another repo's badge.
  function diagnosticMatchesRepo(d: RepoDiagnostic, repo: { id: string; file_path: string }): boolean {
    return d.repo_id === repo.id && (!d.file_path || !repo.file_path || d.file_path === repo.file_path);
  }

  function getDiagnosticForRepo(repoId: string, filePath: string): RepoDiagnostic | undefined {
    return diagnostics.find(d => diagnosticMatchesRepo(d, { id: repoId, file_path: filePath }));
  }

  function syncDiagnosticEnabled(repo: RepoEntry, enabled: boolean) {
    diagnostics = diagnostics.map(d =>
      diagnosticMatchesRepo(d, repo) ? { ...d, enabled } : d
    );
  }

  function originBadge(repo: RepoEntry): { text: string; variant: 'outline' | 'warning' | 'info'; title: string } {
    if (repo.origin === 'distribution') {
      return {
        text: 'System',
        variant: 'outline',
        title: 'Provided by your distribution — the file is read-only, but the repository can still be enabled or disabled',
      };
    }
    if (repo.origin === 'third-party') {
      return {
        text: 'Third-party',
        variant: 'warning',
        title: 'Added by a third-party package (for example Google Chrome), not by your distribution',
      };
    }
    return {
      text: 'User',
      variant: 'info',
      title: 'Added by a user on this machine',
    };
  }

  function deleteBlockReason(repo: { delete_block_reason: string | null }): string {
    return repo.delete_block_reason || 'This repository cannot be deleted';
  }

  const ownerPackageActionLabel = 'Remove owning package…';

  // The safe alternative to a blocked Delete: the file belongs to an installed
  // package, so removing that package is the only supported way to remove it.
  function ownerPackageRemovable(repo: RepoEntry): boolean {
    return repo.package_owner !== null && !repo.deletable;
  }

  function ownerPackageTip(packageName: string): string {
    return `Remove the "${packageName}" package — this also removes this repository and may remove other packages`;
  }

  const repoMenuBadge = $derived.by(() => {
    const repo = repoMenu.repo;
    if (!repo) return undefined;
    const badge = originBadge(repo);
    return { text: badge.text, variant: badge.variant === 'outline' ? ('info' as const) : badge.variant };
  });

  /** Host part of whichever URL dnf5 reports, for the compact Source column. */
  function repoSource(repo: RepoEntry): { label: string; full: string } {
    const raw = repo.baseurl || repo.metalink || repo.mirrorlist;
    if (!raw) return { label: '—', full: 'dnf5 reports no URL for this repository' };
    try {
      return { label: new URL(raw).host, full: raw };
    } catch {
      return { label: raw, full: raw };
    }
  }

  const unreachableReposCount = $derived(
    diagnostics.filter(d => d.status === 'unreachable' && d.enabled).length
  );
  const activeDeadReposCount = $derived(
    diagnostics.filter(d => (d.status === 'unreachable' || d.status === 'corrupted' || d.status === 'empty') && d.enabled).length
  );
  const slowReposCount = $derived(
    diagnostics.filter(d => d.status === 'slow' && d.enabled).length
  );
  const issueCount = $derived(
    diagnostics.filter(d => d.enabled && d.status !== 'healthy' && d.status !== 'disabled').length
  );

  function matchesStatus(repo: RepoEntry, status: 'all' | 'enabled' | 'disabled' | 'errors'): boolean {
    if (status === 'enabled') return repo.enabled;
    if (status === 'disabled') return !repo.enabled;
    if (status === 'errors') {
      const diag = getDiagnosticForRepo(repo.id, repo.file_path);
      if (diag) {
        return diag.status === 'unreachable' || diag.status === 'corrupted' ||
          diag.status === 'empty' || diag.is_empty_file || diag.is_corrupted_syntax;
      }
      return !repo.baseurl && !repo.metalink && !repo.mirrorlist;
    }
    return true;
  }

  // The text query always applies, whatever status chip is active.
  const filteredRepos = $derived.by(() => {
    const q = filter.trim().toLowerCase();
    return repos.filter(repo => {
      const haystack = `${repo.name}\n${repo.id}\n${repo.file_path}\n${repo.baseurl}\n${repo.metalink ?? ''}\n${repo.mirrorlist ?? ''}`.toLowerCase();
      return (!q || haystack.includes(q)) && matchesStatus(repo, statusFilter);
    });
  });

  const statusCounts = $derived({
    all: repos.length,
    enabled: repos.filter(r => r.enabled).length,
    disabled: repos.filter(r => !r.enabled).length,
    errors: repos.filter(r => matchesStatus(r, 'errors')).length,
  });

  type SortKey = 'name' | 'health' | 'source' | 'enabled';
  let sortKey = $state<SortKey>('name');
  let sortAsc = $state(true);

  // Untested and unhealthy rows sort first, so a probe result is visible at
  // the top of the table instead of buried under healthy mirrors.
  const healthRank: Record<RepoDiagnostic['status'], number> = {
    unreachable: 0,
    corrupted: 1,
    empty: 2,
    slow: 3,
    healthy: 4,
    disabled: 5,
  };

  function sortBy(key: SortKey) {
    if (sortKey === key) sortAsc = !sortAsc;
    else {
      sortKey = key;
      sortAsc = true;
    }
  }

  function ariaSort(key: SortKey): 'ascending' | 'descending' | 'none' {
    if (sortKey !== key) return 'none';
    return sortAsc ? 'ascending' : 'descending';
  }

  function sortIndicator(key: SortKey): string {
    if (sortKey !== key) return '↕';
    return sortAsc ? '↑' : '↓';
  }

  const visibleRepos = $derived.by(() => {
    const direction = sortAsc ? 1 : -1;
    return [...filteredRepos].sort((a, b) => {
      let order = 0;
      if (sortKey === 'name') {
        order = a.name.localeCompare(b.name);
      } else if (sortKey === 'source') {
        order = repoSource(a).label.localeCompare(repoSource(b).label);
      } else if (sortKey === 'enabled') {
        order = Number(a.enabled) - Number(b.enabled);
      } else {
        const da = getDiagnosticForRepo(a.id, a.file_path);
        const db = getDiagnosticForRepo(b.id, b.file_path);
        const rankA = da ? healthRank[da.status] : 6;
        const rankB = db ? healthRank[db.status] : 6;
        order = rankA - rankB || (da?.latency_ms ?? 0) - (db?.latency_ms ?? 0);
      }
      return order * direction || a.name.localeCompare(b.name);
    });
  });

  async function loadRepos() {
    loading = true;
    loadError = null;
    statusStore.setBusy('Loading repos…');
    try {
      repos = await invoke<RepoEntry[]>('list_repos');
      statusStore.setLastCommand('dnf5 repo info --all --json', 0, true);
    } catch (e) {
      // dnf4-only hosts answer with one plain-language message; show it as-is
      // instead of prefixing a second error layer.
      loadError = String(e);
      repos = [];
      statusStore.setLastCommand('dnf5 repo info --all --json', 1, false);
    } finally {
      loading = false;
      statusStore.clearBusy();
    }
  }

  async function runDiagnostics() {
    validating = true;
    statusStore.setBusy('Validating & probing all DNF repository mirrors...');
    try {
      diagnostics = await invoke<RepoDiagnostic[]>('validate_all_repos');
      const issues = diagnostics.filter(d => d.enabled && d.status !== 'healthy' && d.status !== 'disabled').length;
      if (diagnostics.length === 0) {
        uiStore.addToast('Validation is not supported on this host', 'warning');
      } else if (issues > 0) {
        uiStore.addToast(`Diagnostics complete: Found ${issues} problematic repo(s) (slow, corrupted, or 404).`, 'warning');
      } else {
        uiStore.addToast(`All active repositories tested healthy and responsive!`, 'success');
      }
      statusStore.setLastCommand('dnf check-update / validate repos', 0, true);
    } catch (e) {
      uiStore.addToast(`Failed to validate repos: ${e}`, 'error');
      statusStore.setLastCommand('dnf validate repos', 1, false);
    } finally {
      validating = false;
      statusStore.clearBusy();
    }
  }

  async function toggleRepo(repo: RepoEntry) {
    togglingId = repo.id;
    const newEnabled = !repo.enabled;
    try {
      // The disable direction returns a CONFIRMATION_REQUIRED advisory (not an
      // error) when disabling would leave zero enabled repos system-wide.
      const result: string = await invoke('toggle_repo', {
        repoId: repo.id,
        enabled: newEnabled,
        filePath: repo.file_path,
        confirmed: false,
      });
      if (result.startsWith('CONFIRMATION_REQUIRED:')) {
        togglingId = null;
        uiStore.confirm(
          newEnabled ? 'Enable Repository' : 'Disable Last Enabled Repository',
          result.slice('CONFIRMATION_REQUIRED:'.length).trim(),
          () => toggleRepoConfirmed(repo),
          true
        );
        return;
      }
      repo.enabled = newEnabled;
      repos = [...repos]; // trigger reactivity
      syncDiagnosticEnabled(repo, newEnabled);
      uiStore.addToast(
        `Repo "${repo.name}" ${newEnabled ? 'enabled' : 'disabled'}`,
        'success'
      );
      statusStore.setLastCommand(`dnf5 config-manager setopt ${repo.id}.enabled=${newEnabled ? '1' : '0'}`, 0, true);
    } catch (e) {
      uiStore.handleError(e, 'Failed to toggle repo');
      statusStore.setLastCommand(`dnf5 config-manager setopt ${repo.id}.enabled=${newEnabled ? '1' : '0'}`, 1, false);
    } finally {
      togglingId = null;
    }
  }

  async function toggleRepoConfirmed(repo: RepoEntry) {
    statusStore.setBusy(`Toggling repository ${repo.name || repo.id}…`);
    const newEnabled = !repo.enabled;
    try {
      await invoke('toggle_repo', {
        repoId: repo.id,
        enabled: newEnabled,
        filePath: repo.file_path,
        confirmed: true,
      });
      repo.enabled = newEnabled;
      repos = [...repos]; // trigger reactivity
      syncDiagnosticEnabled(repo, newEnabled);
      uiStore.addToast(
        `Repo "${repo.name}" ${newEnabled ? 'enabled' : 'disabled'}`,
        'success'
      );
      statusStore.setLastCommand(
        `dnf5 config-manager setopt ${repo.id}.enabled=${newEnabled ? '1' : '0'}`,
        0,
        true
      );
    } catch (e) {
      uiStore.handleError(e, 'Failed to toggle repo');
      statusStore.setLastCommand(
        `dnf5 config-manager setopt ${repo.id}.enabled=${newEnabled ? '1' : '0'}`,
        1,
        false
      );
    } finally {
      statusStore.clearBusy();
    }
  }

  async function confirmDeleteRepo(repo: RepoEntry) {
    const displayName = repo.name || repo.id;
    if (!repo.deletable) return;
    // The backend always answers the unconfirmed call with a preview and never
    // changes anything; the answer also says when this would leave no enabled
    // repo system-wide.
    statusStore.setBusy(`Preparing to delete ${displayName}…`);
    try {
      const preview: string = await invoke('delete_repo', {
        repoId: repo.id,
        filePath: repo.file_path,
        confirmed: false,
      });
      const detail = preview.startsWith('CONFIRMATION_REQUIRED:')
        ? preview.slice('CONFIRMATION_REQUIRED:'.length).trim()
        : `Are you sure you want to remove this repository configuration from "${repo.file_path}"? This requires root privilege and cannot be undone.`;
      uiStore.confirm(
        `Delete Repository "${displayName}"?`,
        detail,
        () => deleteRepoConfirmed(repo),
        true
      );
    } catch (e) {
      uiStore.addToast(`Failed to delete repo: ${e}`, 'error');
    } finally {
      statusStore.clearBusy();
    }
  }

  async function deleteRepoConfirmed(repo: { id: string; file_path: string; name?: string }) {
    const displayName = repo.name || repo.id;
    statusStore.setBusy(`Deleting repository ${displayName}...`);
    try {
      await invoke('delete_repo', {
        repoId: repo.id,
        filePath: repo.file_path,
        confirmed: true,
      });
      uiStore.addToast(`Repository "${displayName}" deleted successfully`, 'success');
      await loadRepos();
      if (diagnostics.length > 0) {
        diagnostics = diagnostics.filter(d => !diagnosticMatchesRepo(d, repo));
      }
      if (editOpen && selectedRepo?.id === repo.id) {
        editOpen = false;
      }
    } catch (e) {
      uiStore.addToast(`Failed to delete repo: ${e}`, 'error');
    } finally {
      statusStore.clearBusy();
    }
  }

  async function confirmRemoveOwnerPackage(repo: RepoEntry) {
    const packageName = repo.package_owner;
    if (!packageName || !ownerPackageRemovable(repo)) return;
    statusStore.setBusy(`Preparing to remove package ${packageName}…`);
    try {
      // The preview is read-only. Its exact text is passed back unchanged so
      // the backend can verify the user approved the transaction it showed.
      const preview: string = await invoke('repo_owner_package_removal_preview', { packageName });
      const displayName = repo.name || repo.id;
      uiStore.confirm(
        `Remove owning package "${packageName}"?`,
        `Removing the package "${packageName}" removes the repository "${displayName}" and may remove other packages. Review the full transaction preview below — this requires root privilege and cannot be undone.\n\n${preview}`,
        () => removeOwnerPackageConfirmed(repo, packageName, preview),
        true
      );
    } catch (e) {
      uiStore.handleError(e, `Failed to preview removal of package ${packageName}`);
    } finally {
      statusStore.clearBusy();
    }
  }

  async function removeOwnerPackageConfirmed(repo: RepoEntry, packageName: string, preview: string) {
    statusStore.setBusy(`Removing package ${packageName}…`);
    try {
      await invoke('repo_remove_owner_package', {
        packageName,
        repoId: repo.id,
        filePath: repo.file_path,
        expectedPreview: preview,
      });
      uiStore.addToast(`Package "${packageName}" removed successfully — its repository was removed too`, 'success');
      await loadRepos();
      if (diagnostics.length > 0) {
        diagnostics = diagnostics.filter(d => !diagnosticMatchesRepo(d, repo));
      }
      if (editOpen && selectedRepo?.id === repo.id) {
        editOpen = false;
      }
      await runDiagnostics();
    } catch (e) {
      uiStore.handleError(e, `Failed to remove package ${packageName}`);
    } finally {
      statusStore.clearBusy();
    }
  }

  async function disableAllDeadRepos() {
    const dead = diagnostics.filter(d => (d.status === 'unreachable' || d.status === 'corrupted' || d.status === 'empty') && d.enabled);
    if (dead.length === 0) {
      uiStore.addToast('No active dead repositories to disable', 'info');
      return;
    }

    uiStore.confirm(
      `Disable ${dead.length} Dead / Unreachable Repositories?`,
      `This will set 'enabled=0' for all ${dead.length} failing repositories to prevent DNF upgrade hangs and errors.`,
      async () => {
        statusStore.setBusy(`Disabling ${dead.length} dead repositories...`);
        try {
          const targets = dead.map(d => [d.repo_id, d.file_path]);
          const result = await invoke<BulkDisableResult>('bulk_disable_repos', { repoTargets: targets });
          if (result.failures.length > 0) {
            uiStore.addToast(
              `Disabled ${result.disabled} dead repositories; ${result.failures.length} failed: ${result.failures.join(', ')}`,
              'warning'
            );
          } else {
            uiStore.addToast(`Successfully disabled ${result.disabled} dead repositories!`, 'success');
          }
          await loadRepos();
          await runDiagnostics();
        } catch (e) {
          uiStore.addToast(`Failed to bulk disable repos: ${e}`, 'error');
        } finally {
          statusStore.clearBusy();
        }
      },
      false
    );
  }

  async function cleanCacheForRepo(repoId: string) {
    statusStore.setBusy(`Cleaning cache for repo "${repoId}"...`);
    try {
      await invoke('clean_repo_cache', { repoId });
      uiStore.addToast(`Cache cleaned for "${repoId}"`, 'success');
    } catch (e) {
      uiStore.addToast(`Failed to clean cache: ${e}`, 'error');
    } finally {
      statusStore.clearBusy();
    }
  }

  async function addRepo() {
    if (!addUrl.trim()) return;
    addLoading = true;
    // Adding a repository lets its maintainer run code as root on every
    // future update. The backend gates the add on `confirmed` and returns a
    // CONFIRMATION_REQUIRED advisory (not an error) when it is absent.
    try {
      const result: string = await invoke('add_repo', {
        url: addUrl.trim(),
        confirmed: false,
      });
      if (result.startsWith('CONFIRMATION_REQUIRED:')) {
        addLoading = false;
        uiStore.confirm(
          'Add This Repository?',
          result.slice('CONFIRMATION_REQUIRED:'.length).trim(),
          () => addRepoConfirmed(),
          true
        );
        return;
      }
      finishAddRepo(result);
    } catch (e) {
      uiStore.addToast(`Failed to add repo: ${e}`, 'error');
      statusStore.setLastCommand(`dnf config-manager addrepo --from-repofile=${addUrl}`, 1, false);
    } finally {
      addLoading = false;
    }
  }

  async function addRepoConfirmed() {
    statusStore.setBusy('Adding repository…');
    try {
      const result: string = await invoke('add_repo', {
        url: addUrl.trim(),
        confirmed: true,
      });
      finishAddRepo(result);
    } catch (e) {
      uiStore.addToast(`Failed to add repo: ${e}`, 'error');
      statusStore.setLastCommand(`dnf config-manager addrepo --from-repofile=${addUrl}`, 1, false);
    } finally {
      statusStore.clearBusy();
    }
  }

  // Treats a successful add_repo result: refreshes the list and surfaces the
  /// unsigned-repo warning (appended by the backend when gpgcheck=0 is found)
  /// inline instead of hiding it in a success toast.
  function finishAddRepo(result: string) {
    if (result.includes('WARNING: This repository does not use GPG signature verification')) {
      uiStore.addToast('Repository configuration added, but its GPG check is disabled — updates from this source will not be authenticated', 'warning');
    } else {
      // Configuration success is not metadata success: at this point only a
      // .repo/.sources file exists. Reachability (mirror up, metadata
      // downloadable) is not verified until the user runs "Validate" — the
      // toast must not claim a healthy, usable repository.
      uiStore.addToast('Repository configuration added — its metadata was not verified yet. Use "Validate" to confirm the repo is reachable.', 'info');
    }
    showAddDialog = false;
    const addedUrl = addUrl;
    addUrl = '';
    loadRepos();
    statusStore.setLastCommand(`dnf config-manager addrepo --from-repofile=${addedUrl}`, 0, true);
  }

  async function makecache() {
    statusStore.setBusy('Running dnf makecache…');
    try {
      await invoke('run_makecache');
      uiStore.addToast('dnf makecache completed', 'success');
      statusStore.setLastCommand('dnf makecache', 0, true);
    } catch (e) {
      uiStore.addToast(`makecache failed: ${e}`, 'error');
      statusStore.setLastCommand('dnf makecache', 1, false);
    } finally {
      statusStore.clearBusy();
    }
  }

  function openEditDrawer(repo: RepoEntry) {
    selectedRepo = repo;
    editName = repo.name;
    editBaseurl = repo.baseurl;
    editMetalink = repo.metalink || '';
    editMirrorlist = repo.mirrorlist || '';
    editGpgcheck = repo.gpgcheck;
    editPriority = repo.priority;
    speedResults = [];
    testingSpeeds = false;
    editOpen = true;
  }

  async function saveRepo() {
    if (!selectedRepo) return;
    if (selectedRepo.system_owned) {
      uiStore.addToast('This repository file belongs to the distribution and is read-only here. You can still enable or disable it.', 'info');
      return;
    }
    saving = true;
    statusStore.setBusy('Saving repository changes…');
    try {
      await invoke('save_repo_details', {
        repoId: selectedRepo.id,
        filePath: selectedRepo.file_path,
        name: editName,
        baseurl: editBaseurl,
        metalink: editMetalink ? editMetalink : null,
        mirrorlist: editMirrorlist ? editMirrorlist : null,
        gpgcheck: editGpgcheck,
        priority: editPriority !== null ? editPriority : null,
      });
      uiStore.addToast(`Repository "${selectedRepo.id}" updated`, 'success');
      editOpen = false;
      await loadRepos();
      statusStore.setLastCommand(`dnf5 repo info --all ${selectedRepo.id} --json`, 0, true);
    } catch (e) {
      uiStore.addToast(`Failed to save repository: ${e}`, 'error');
      statusStore.setLastCommand(`dnf5 repo info --all ${selectedRepo.id} --json`, 1, false);
    } finally {
      saving = false;
      statusStore.clearBusy();
    }
  }

  async function testSpeeds() {
    testingSpeeds = true;
    speedResults = [];
    try {
      speedResults = await invoke<SpeedResult[]>('test_repo_mirror_speeds', {
        baseurl: editBaseurl,
        mirrorlist: editMirrorlist ? editMirrorlist : null,
        metalink: editMetalink ? editMetalink : null,
      });
      uiStore.addToast('Mirror speed test completed', 'success');
    } catch (e) {
      uiStore.addToast(`Failed to test speeds: ${e}`, 'error');
    } finally {
      testingSpeeds = false;
    }
  }

  $effect(() => {
    loadRepos();
  });
</script>

<div class="module-page"> 
  <PageHeader
    title="Repo Manager"
    subtitle="Repositories dnf5 uses — enable, disable and health-check them"
   
  >
    <div style="display:flex; align-items:center; gap:10px; flex-wrap: wrap;">
      <TabGroup
        size="sm"
        tabs={[
          { id: 'repos', label: 'System Repos' },
          { id: 'copr', label: 'Community (COPR / PPA)' }
        ]}
        bind:activeTab={activeTab}
        onchange={(id) => activeTab = id as any}
      />

      {#if activeTab === 'repos'}
        <Button
          variant="outline"
          size="sm"
          onclick={runDiagnostics}
          disabled={validating || loading}
          title="Probe every mirror for latency, HTTP errors, repomd integrity and syntax"
        >
          <Activity size={14} class={validating ? 'animate-spin-slow' : ''} />
          {validating ? 'Validating…' : 'Validate'}
        </Button>

        <Button variant="primary" size="sm" onclick={() => showAddDialog = true}>
          <Plus size={14} /> Add Repo
        </Button>

        <KebabMenu>
          <button class="menu-item" onclick={makecache} disabled={loading}>
            <RefreshCw size={14} /> Update Metadata Cache
          </button>
          <button class="menu-item" onclick={loadRepos} disabled={loading}>
            <RefreshCw size={14} class={loading ? 'animate-spin-slow' : ''} /> Refresh Repo List
          </button>
        </KebabMenu>
      {/if}
    </div>
  </PageHeader>

  {#if activeTab === 'copr'}
    <CoprBrowser />
  {:else}

  {#if loadError}
    <div class="card" style="padding: 14px 18px; margin-bottom: 16px; display: flex; align-items: flex-start; gap: 12px; border: 1px solid var(--color-border);">
      <AlertTriangle size={18} style="color: var(--color-warning); flex-shrink: 0; margin-top: 2px;" />
      <div>
        <div style="font-weight: 700; font-size: 13.5px; color: var(--color-text-primary); margin-bottom: 4px;">
          Repository management unavailable
        </div>
        <div style="font-size: 13px; color: var(--color-text-secondary);">
          {loadError}
        </div>
      </div>
    </div>
  {/if}

  <!-- Probe result: one line, and only when something is actually wrong -->
  {#if issueCount > 0}
    <div class="diagnostics-alert" role="alert">
      <AlertTriangle size={15} />
      <strong>{issueCount} repositories need attention</strong>
      <span class="diagnostics-detail">
        {#if unreachableReposCount > 0}{unreachableReposCount} unreachable{/if}{#if unreachableReposCount > 0 && slowReposCount > 0} · {/if}{#if slowReposCount > 0}{slowReposCount} slow{/if}
      </span>
      <div class="diagnostics-actions">
        {#if activeDeadReposCount > 0}
          <Button
            variant="outline"
            size="xs"
            onclick={disableAllDeadRepos}
            title="Disable every enabled repository that failed the probe, so dnf cannot hang on it"
          >
            Disable {activeDeadReposCount} dead
          </Button>
        {/if}
        <Button variant="ghost" size="xs" onclick={runDiagnostics} disabled={validating}>
          <RefreshCw size={12} class={validating ? 'animate-spin-slow' : ''} /> Re-validate
        </Button>
      </div>
    </div>
  {/if}

  <!-- Filters and search: one compact row, so the table keeps the page -->
  <div class="controls-row">
    <FilterChips
      options={statusFilters.map(option => ({ ...option, count: statusCounts[option.id] }))}
      bind:value={statusFilter}
      label="Filter repositories by state"
    />

    <div class="tab-actions">
      <SearchBar
        bind:value={filter}
        count={filteredRepos.length}
        total={repos.length}
        placeholder="Filter by name, ID, host or file…"
        style="min-width:200px; max-width:380px; margin:0;"
      />
    </div>
  </div>

<RepoList
{ariaSort}
{cleanCacheForRepo}
{confirmDeleteRepo}
{confirmRemoveOwnerPackage}
{deleteBlockReason}
{filter}
{filteredRepos}
{getDiagnosticForRepo}
{loadError}
{loading}
{openEditDrawer}
{openRepoContextMenu}
{originBadge}
{ownerPackageActionLabel}
{ownerPackageRemovable}
{ownerPackageTip}
{repoSource}
bind:showAddDialog
{sortAsc}
{sortBy}
{sortIndicator}
{sortKey}
{statusFilter}
{testSpeeds}
{toggleRepo}
{togglingId}
{visibleRepos}
/>
{/if}
</div>

<!-- Right-click menu for a repository row: same actions as the Actions column. -->
<ContextMenu
  bind:isOpen={repoMenu.open}
  x={repoMenu.x}
  y={repoMenu.y}
  icon={Database}
  title={repoMenu.repo?.name ?? 'Repository'}
  subtitle={repoMenu.repo?.id ?? ''}
  badge={repoMenuBadge}
  items={repoContextItems}
/>

<svelte:window onkeydown={(e) => { 
  if (e.key === 'Escape') {
    if (showAddDialog) showAddDialog = false;
    if (editOpen) editOpen = false;
  }
}} />

{#if showAddDialog}
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <div
    use:portal
    class="modal-backdrop"
    onclick={(e) => { if(e.target === e.currentTarget) showAddDialog = false; }}
    role="dialog"
    aria-modal="true"
    tabindex="-1"
    onkeydown={(e) => e.key === 'Escape' && (showAddDialog = false)}
  >
    <div class="modal" style="width: 400px; max-width: calc(100vw - 32px);">
      <h3 style="margin-top:0; color:var(--color-text-primary);">Add Repository</h3>
      <p style="font-size:13px; color:var(--color-text-muted); margin-bottom:16px;">
        Enter the URL for the repository configuration file (e.g. .repo file) or baseurl.
      </p>
      
      <div style="margin-bottom:20px;">
        <Input
          id="add-repo-url"
          bind:value={addUrl}
          label="Repository URL"
          placeholder="https://example.com/repo.repo"
          onkeydown={(e) => e.key === 'Enter' && addRepo()}
        />
      </div>

      <div style="display:flex; justify-content:flex-end; gap:8px;">
        <Button variant="outline" onclick={() => showAddDialog = false} disabled={addLoading}>Cancel</Button>
        <Button variant="primary" onclick={addRepo} disabled={addLoading || !addUrl.trim()}>
          {#if addLoading}<RefreshCw size={14} class="animate-spin-slow" />{/if}
          Add
        </Button>
      </div>
    </div>
  </div>
{/if}

<RepoEditDrawer
{confirmDeleteRepo}
{confirmRemoveOwnerPackage}
{deleteBlockReason}
bind:editBaseurl
bind:editGpgcheck
bind:editMetalink
bind:editMirrorlist
bind:editName
bind:editOpen
bind:editPriority
{ownerPackageActionLabel}
{ownerPackageRemovable}
{ownerPackageTip}
{saveRepo}
{saving}
{selectedRepo}
{speedResults}
{testSpeeds}
{testingSpeeds}
/>

<style>
.diagnostics-alert {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 12px;
    margin-bottom: 12px;
    background: var(--color-warning-muted);
    border-left: 3px solid var(--color-warning);
    border-radius: 8px;
    font-size: 12px;
    color: var(--color-text-secondary);
  }
.diagnostics-alert strong {
    color: var(--color-text-primary);
    font-weight: 600;
  }
.diagnostics-detail {
    color: var(--color-text-muted);
  }
.diagnostics-actions {
    margin-left: auto;
    display: flex;
    align-items: center;
    gap: 8px;
  }
</style>
