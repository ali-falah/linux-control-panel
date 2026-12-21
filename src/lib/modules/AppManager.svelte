<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { listen, type UnlistenFn } from '@tauri-apps/api/event';
  import { onMount, tick } from 'svelte';
  import {
    AppWindow, Search, RefreshCw, Trash2, Terminal, X,
    Layers, AlertTriangle, CheckCircle, Play, FolderOpen, Copy,
    Info, Package, Smartphone, ImagePlus, History, Eye
  } from '@lucide/svelte';
  import { open as openDialog } from '@tauri-apps/plugin-dialog';
  import Button from '../components/ui/Button.svelte';
  import Card from '../components/ui/Card.svelte';
  import PageHeader from '../components/PageHeader.svelte';
  import SearchBar from '../components/ui/SearchBar.svelte';
  import FilterChips from '../components/ui/FilterChips.svelte';
  import Select from '../components/ui/Select.svelte';
  import Toggle from '../components/ui/Toggle.svelte';
  import ToggleButton from '../components/ui/ToggleButton.svelte';
  import Badge from '../components/ui/Badge.svelte';
  import EmptyState from '../components/ui/EmptyState.svelte';
  import Table from '../components/ui/Table.svelte';
  import KebabMenu from '../components/KebabMenu.svelte';
  import ContextMenu, { type ContextMenuItem } from '../components/ui/ContextMenu.svelte';
  import { tableFeatures } from '../actions/tableFeatures';
  import { uiStore } from '../stores/ui.svelte.ts';
  import { statusStore } from '../stores/status.svelte.ts';
  import AppManagerTable from './app-manager/AppManagerTable.svelte';
  import AppManagerDetails from './app-manager/AppManagerDetails.svelte';
  import AppManagerProgress from './app-manager/AppManagerProgress.svelte';

  interface DesktopApp {
    name: string;
    exec: string;
    source: string;
    package_id: string | null;
    file_path: string;
    size_bytes?: number;
    sizeBytes?: number;
    removable?: boolean;
    hidden?: boolean;
    installDate?: number;
    version?: string;
    /** Inlined `data:` URL of the entry's icon, when one could be resolved. */
    icon?: string | null;
    /** AppImage only: the user desktop entry merged into this row, if any. */
    desktop_path?: string | null;
    install_date?: number;
  }

  interface AppMeta {
    size_bytes: number;
    install_date: number;
    version: string;
  }

  interface AppDetails {
    version: string;
    description: string;
    files: string[];
  }

  interface FlatpakApp {
    name: string;
    app_id: string;
    version: string;
    origin: string;
    installation: string;
  }

  interface RpmPackage {
    name: string;
    version: string;
    arch: string;
    summary: string;
  }

  interface DuplicateEntry {
    common_name: string;
    flatpak: FlatpakApp | null;
    rpm: RpmPackage | null;
    recommendation: string;
  }

  interface FlatpakPermissions {
    network: boolean;
    ipc: boolean;
    fallback_x11: boolean;
    x11: boolean;
    wayland: boolean;
    pulseaudio: boolean;
    gpu: boolean;
    host_files: boolean;
    home_files: boolean;
  }

  type SourceFilter = 'All' | 'RPM' | 'Flatpak' | 'AppImage' | 'Waydroid' | 'Duplicates';
  type SortOption = 'name' | 'source' | 'size' | 'date';
  type DetailTab = 'details' | 'permissions' | 'dependencies';

  const SOURCE_FILTERS: SourceFilter[] = [
    'All', 'RPM', 'Flatpak', 'AppImage', 'Waydroid', 'Duplicates',
  ];

  let apps = $state<DesktopApp[]>([]);
  let duplicates = $state<DuplicateEntry[]>([]);
  let loading = $state(false);
  let filter = $state('');
  let sortBy = $state<SortOption>('name');
  let sortDir = $state<'asc' | 'desc'>('asc');
  /** `NoDisplay`/`Hidden` entries are excluded by default; the toggle reveals them. */
  let showHidden = $state(false);
  let lastScannedAt = $state<Date | null>(null);

  let sourceFilter = $state<SourceFilter>(
    uiStore.appSourceFilter && SOURCE_FILTERS.includes(uiStore.appSourceFilter as SourceFilter)
      ? (uiStore.appSourceFilter as SourceFilter)
      : uiStore.targetSubTab && SOURCE_FILTERS.includes(uiStore.targetSubTab as SourceFilter)
        ? (uiStore.targetSubTab as SourceFilter)
        : 'All'
  );
  if (uiStore.appSourceFilter) uiStore.appSourceFilter = null;
  if (uiStore.targetSubTab && SOURCE_FILTERS.includes(uiStore.targetSubTab as SourceFilter)) {
    uiStore.targetSubTab = null;
  }

  // ─── Load ──────────────────────────────────────────────────────────────────

  async function loadApps() {
    loading = true;
    statusStore.setBusy('Scanning applications…');
    try {
      const [appsResult, duplicatesResult, appimagesResult] = await Promise.all([
        invoke<DesktopApp[]>('list_desktop_apps'),
        invoke<DuplicateEntry[]>('detect_duplicates').catch(() => []),
        invoke<DesktopApp[]>('scan_local_appimages').catch(() => []),
      ]);

      // A desktop entry merged into its AppImage row must not stay in the list
      // as a second, Local row for the same application.
      const mergedDesktopPaths = new Set(
        appimagesResult
          .map((app) => app.desktop_path)
          .filter((path): path is string => Boolean(path))
      );
      let next: DesktopApp[] = [...appsResult, ...appimagesResult]
        .filter((app) => !mergedDesktopPaths.has(app.file_path))
        .map((app) => ({
          ...app,
          sizeBytes: app.size_bytes ?? 0,
          installDate: app.install_date || undefined,
        }));

      // One batched metadata call keeps the table stable while it loads: the
      // old per-row `get_app_meta` promises used to reorder the list mid-scan.
      const requests: { package_id: string; source: string }[] = [];
      const requestIndexes: number[] = [];
      next.forEach((app, index) => {
        if (app.package_id && (app.source === 'RPM' || app.source === 'Flatpak')) {
          requests.push({ package_id: app.package_id, source: app.source });
          requestIndexes.push(index);
        }
      });
      if (requests.length > 0) {
        try {
          const metas = await invoke<AppMeta[]>('get_app_metas', { items: requests });
          next = next.slice();
          requestIndexes.forEach((appIndex, metaIndex) => {
            const meta = metas[metaIndex];
            if (!meta) return;
            next[appIndex] = {
              ...next[appIndex],
              sizeBytes: meta.size_bytes,
              installDate: meta.install_date,
              version: meta.version,
            };
          });
        } catch (error) {
          console.warn('Could not load application metadata', error);
        }
      }

      apps = next;
      duplicates = duplicatesResult;
      lastScannedAt = new Date();
    } catch (e) {
      uiStore.addToast(`Failed to load applications: ${e}`, 'error');
    } finally {
      loading = false;
      statusStore.clearBusy();
    }
  }

  // ─── Derived views ─────────────────────────────────────────────────────────

  const baseApps = $derived(showHidden ? apps : apps.filter((app) => !app.hidden));
  const hiddenCount = $derived(apps.filter((app) => app.hidden).length);

  const sourceCounts = $derived.by(() => {
    const counts: Record<string, number> = {
      All: baseApps.length,
      Duplicates: duplicates.length,
    };
    for (const app of baseApps) {
      counts[app.source] = (counts[app.source] ?? 0) + 1;
    }
    return counts;
  });

  const sourceFilterOptions = $derived.by(() =>
    (['All', 'RPM', 'Flatpak', 'AppImage', 'Waydroid', 'Duplicates'] as SourceFilter[])
      .filter((id) => id !== 'Waydroid' || (sourceCounts.Waydroid ?? 0) > 0)
      .map((id) => ({ id, label: sourceFilterLabel(id), count: sourceCounts[id] ?? 0 }))
  );

  const filteredApps = $derived.by(() => {
    const query = filter.trim().toLowerCase();
    const direction = sortDir === 'asc' ? 1 : -1;
    const list = baseApps.filter((app) => {
      const matchesName =
        !query ||
        app.name.toLowerCase().includes(query) ||
        (app.package_id ?? '').toLowerCase().includes(query) ||
        app.file_path.toLowerCase().includes(query);
      const matchesSource = sourceFilter === 'All' || app.source === sourceFilter;
      return matchesName && matchesSource;
    });
    list.sort((a, b) => {
      let result = 0;
      if (sortBy === 'name') result = a.name.localeCompare(b.name);
      else if (sortBy === 'source') result = a.source.localeCompare(b.source);
      else if (sortBy === 'size') result = (a.sizeBytes ?? 0) - (b.sizeBytes ?? 0);
      else if (sortBy === 'date') result = (a.installDate ?? 0) - (b.installDate ?? 0);
      if (result === 0) result = a.name.localeCompare(b.name);
      return result * direction;
    });
    return list;
  });

  const filteredDuplicates = $derived.by(() => {
    const query = filter.trim().toLowerCase();
    if (!query) return duplicates;
    return duplicates.filter(
      (duplicate) =>
        duplicate.common_name.toLowerCase().includes(query) ||
        (duplicate.flatpak?.app_id ?? '').toLowerCase().includes(query) ||
        (duplicate.rpm?.name ?? '').toLowerCase().includes(query)
    );
  });

  const dependencyGroups = $derived.by(() => {
    const packages: string[] = [];
    const system: string[] = [];
    for (const dependency of dependencies) {
      if (dependency.includes('(') || dependency.startsWith('/')) system.push(dependency);
      else packages.push(dependency);
    }
    return { packages, system };
  });

  function isRemovable(app: DesktopApp) {
    return app.removable !== false;
  }

  function sourceFilterLabel(id: SourceFilter) {
    if (id === 'RPM') return 'Native';
    if (id === 'Flatpak') return 'Flatpak';
    if (id === 'AppImage') return 'AppImage';
    if (id === 'Waydroid') return 'Waydroid';
    if (id === 'Duplicates') return 'Duplicates';
    return 'All';
  }

  function sourceLabel(source: string) {
    return source === 'RPM' ? 'Native' : source;
  }

  /** The context-menu header accepts a narrower set than Badge. */
  function contextBadgeVariant(source: string): 'info' | 'muted' | 'warning' | 'success' {
    const variant = sourceVariant(source);
    return variant === 'outline' ? 'muted' : variant;
  }

  function sourceVariant(source: string): 'info' | 'muted' | 'warning' | 'success' | 'outline' {
    if (source === 'RPM') return 'info';
    if (source === 'Flatpak') return 'muted';
    if (source === 'AppImage') return 'warning';
    if (source === 'Waydroid') return 'success';
    return 'outline';
  }

  function appIcon(app: DesktopApp) {
    if (app.source === 'RPM') return Package;
    if (app.source === 'Flatpak') return Layers;
    if (app.source === 'Waydroid') return Smartphone;
    if (app.source === 'Local') return Terminal;
    return AppWindow;
  }

  function formatBytes(bytes?: number) {
    if (!bytes) return '—';
    const units = ['B', 'KB', 'MB', 'GB', 'TB'];
    const exponent = Math.min(Math.floor(Math.log(bytes) / Math.log(1024)), units.length - 1);
    return `${parseFloat((bytes / Math.pow(1024, exponent)).toFixed(2))} ${units[exponent]}`;
  }

  function formatDate(unixSeconds?: number) {
    if (!unixSeconds) return '—';
    return new Date(unixSeconds * 1000).toLocaleDateString();
  }

  function toggleSort(column: SortOption) {
    if (sortBy === column) {
      sortDir = sortDir === 'asc' ? 'desc' : 'asc';
    } else {
      sortBy = column;
      sortDir = column === 'size' || column === 'date' ? 'desc' : 'asc';
    }
  }

  // ─── Side panel ────────────────────────────────────────────────────────────

  let selectedAppForDetails = $state<DesktopApp | null>(null);
  let appDetails = $state<AppDetails | null>(null);
  let loadingDetails = $state(false);
  let showMoreFiles = $state(false);
  let activeDetailTab = $state<DetailTab>('details');

  let flatpakPermissions = $state<FlatpakPermissions | null>(null);
  let loadingPermissions = $state(false);
  /** package_id the loaded permission set belongs to — never another app's. */
  let flatpakPermissionsOwner = $state<string | null>(null);

  let dependencies = $state<string[]>([]);
  let loadingDependencies = $state(false);

  /** Increments on every drawer load so a slower read cannot land on a newer app. */
  let detailsLoadToken = 0;

  let appimageShortcutEnabled = $state(false);
  let registeringShortcut = $state(false);
  let readingIcon = $state(false);
  let deletingAppImage = $state(false);

  const PERMISSIONS: { key: keyof FlatpakPermissions; label: string; hint: string }[] = [
    { key: 'network', label: 'Network access', hint: 'Access the local network and the internet' },
    { key: 'ipc', label: 'Inter-process communication', hint: 'Share memory and signals with other processes' },
    { key: 'wayland', label: 'Wayland', hint: 'Native Wayland display support' },
    { key: 'x11', label: 'X11', hint: 'Legacy X11 display support' },
    { key: 'fallback_x11', label: 'Fallback X11', hint: 'X11 only when Wayland is unavailable' },
    { key: 'pulseaudio', label: 'Audio (PulseAudio)', hint: 'Sound output and microphone access' },
    { key: 'gpu', label: 'GPU access', hint: 'Hardware accelerated rendering' },
    { key: 'host_files', label: 'All host files', hint: 'Read and write every file on the system' },
    { key: 'home_files', label: 'Home folder', hint: 'Read and write files in your home folder' },
  ];

  async function openDetails(app: DesktopApp) {
    const token = ++detailsLoadToken;
    selectedAppForDetails = app;
    appDetails = null;
    loadingDetails = true;
    showMoreFiles = false;
    activeDetailTab = 'details';
    dependencies = [];
    flatpakPermissions = null;
    flatpakPermissionsOwner = null;
    // Flags from a previous app's in-flight reads must not linger on this one.
    loadingDependencies = false;
    loadingPermissions = false;
    appimageShortcutEnabled = app.source === 'AppImage' && Boolean(app.package_id);

    // An AppImage has no package record; its panel describes the file itself.
    const detailRequest =
      app.package_id && app.source !== 'AppImage'
        ? invoke<AppDetails>('get_app_details', {
            packageId: app.package_id,
            source: app.source,
          }).catch((error) => ({ version: 'Unknown', description: String(error), files: [] }))
        : Promise.resolve({
            version: '',
            description: '',
            files: [] as string[],
          });

    const details = await detailRequest;
    // A slower read for a previously-opened app must not replace the app the
    // user selected last.
    if (token !== detailsLoadToken) return;
    appDetails = details;
    loadingDetails = false;

    if (app.source === 'RPM' || app.source === 'Flatpak') {
      loadingDependencies = true;
      invoke<string[]>('get_app_dependencies', {
        packageId: app.package_id,
        source: app.source,
      })
        .then((result) => {
          if (token === detailsLoadToken) dependencies = result;
        })
        .catch((error) => console.error('Failed to load dependencies', error))
        .finally(() => {
          if (token === detailsLoadToken) loadingDependencies = false;
        });
    }

    if (app.source === 'Flatpak' && app.package_id) {
      loadingPermissions = true;
      invoke<FlatpakPermissions>('get_flatpak_permissions', { appId: app.package_id })
        .then((result) => {
          if (token !== detailsLoadToken) return;
          flatpakPermissions = result;
          flatpakPermissionsOwner = app.package_id;
        })
        .catch((error) => console.error('Failed to load Flatpak permissions', error))
        .finally(() => {
          if (token === detailsLoadToken) loadingPermissions = false;
        });
    }
  }

  function closeDetails() {
    // Drop anything still in flight for this drawer.
    detailsLoadToken++;
    selectedAppForDetails = null;
    appDetails = null;
    dependencies = [];
    flatpakPermissions = null;
    flatpakPermissionsOwner = null;
  }

  async function toggleFlatpakPermission(key: keyof FlatpakPermissions, value: boolean) {
    // Write only to the app whose permission switches are on screen.
    const appId = flatpakPermissionsOwner;
    if (!appId || !flatpakPermissions || appId !== selectedAppForDetails?.package_id) return;
    const previous = flatpakPermissions[key];
    flatpakPermissions[key] = value;
    try {
      await invoke('set_flatpak_permission', {
        appId,
        permission: key,
        enable: value,
      });
      uiStore.addToast(
        `${PERMISSIONS.find((entry) => entry.key === key)?.label ?? key}: ${value ? 'allowed' : 'blocked'}`,
        'success'
      );
    } catch (error) {
      // Only roll back the switch that belongs to this request.
      if (flatpakPermissions && flatpakPermissionsOwner === appId) {
        flatpakPermissions[key] = previous;
      }
      uiStore.addToast(`Failed to change the permission: ${error}`, 'error');
    }
  }

  // ─── AppImage actions ──────────────────────────────────────────────────────

  /**
   * Re-read the AppImage rows after a menu-entry or icon change. Scanning them
   * again (it is cheap) gives the row the real desktop entry name, icon and
   * package ID, including one another tool created for the same file.
   */
  async function refreshAppImageRow(execPath: string) {
    const refreshed = await invoke<DesktopApp[]>('scan_local_appimages');
    const updated = refreshed.find((entry) => entry.file_path === execPath);
    if (!updated) return;
    const normalized = {
      ...updated,
      sizeBytes: updated.size_bytes ?? 0,
      installDate: updated.install_date || undefined,
    };
    apps = apps.map((entry) =>
      entry.file_path === execPath ? { ...entry, ...normalized } : entry
    );
    if (selectedAppForDetails?.file_path === execPath) {
      selectedAppForDetails = { ...selectedAppForDetails, ...normalized };
      appimageShortcutEnabled = Boolean(updated.package_id);
    }
  }

  async function setAppImageShortcut(app: DesktopApp, enabled: boolean, icon?: string | null) {
    if (registeringShortcut) return;
    registeringShortcut = true;
    // Creating an entry without a picked icon runs the AppImage's runtime to
    // read its `.DirIcon`; that can take a few seconds, so say so.
    const readsIcon = enabled && !icon;
    if (readsIcon) statusStore.setBusy('Reading the icon from the AppImage…');
    try {
      await invoke('register_appimage', {
        name: app.name,
        execPath: app.exec,
        icon: icon ?? null,
        createShortcut: enabled,
      });
      await refreshAppImageRow(app.file_path).catch((error) => {
        console.warn('Could not refresh the AppImage row', error);
      });
      uiStore.addToast(
        enabled ? 'Added to the applications menu' : 'Removed from the applications menu',
        'success'
      );
    } catch (error) {
      uiStore.addToast(`Could not update the menu entry: ${error}`, 'error');
    } finally {
      registeringShortcut = false;
      if (readsIcon) statusStore.clearBusy();
    }
  }

  async function readAppImageIcon(app: DesktopApp) {
    if (readingIcon) return;
    readingIcon = true;
    statusStore.setBusy('Reading the icon from the AppImage…');
    try {
      const icon = await invoke<string | null>('read_appimage_icon', {
        execPath: app.file_path,
        force: true,
      });
      if (!icon) {
        uiStore.addToast('This AppImage does not contain an icon.', 'info');
        return;
      }
      apps = apps.map((entry) =>
        entry.file_path === app.file_path ? { ...entry, icon } : entry
      );
      if (selectedAppForDetails?.file_path === app.file_path) {
        selectedAppForDetails = { ...selectedAppForDetails, icon };
      }
      uiStore.addToast('Read the icon from the AppImage', 'success');
    } catch (error) {
      uiStore.addToast(`Could not read the icon: ${error}`, 'error');
    } finally {
      readingIcon = false;
      statusStore.clearBusy();
    }
  }

  async function chooseAppImageIcon(app: DesktopApp) {
    const selected = await openDialog({
      multiple: false,
      directory: false,
      // XPM cannot be drawn by the webview, so it is not offered.
      filters: [{ name: 'Images', extensions: ['png', 'svg'] }],
    });
    if (!selected || Array.isArray(selected)) return;
    await setAppImageShortcut(app, true, selected);
  }

  function confirmDeleteAppImage(app: DesktopApp) {
    uiStore.confirm(
      'Delete AppImage',
      [
        `Permanently delete "${app.name}"?`,
        '',
        `File: ${app.file_path}`,
        app.package_id ? 'The applications-menu entry is removed too.' : '',
        '',
        'The file is deleted from disk and cannot be restored.',
      ]
        .filter((line) => line !== '')
        .join('\n'),
      () => deleteAppImage(app),
      true
    );
  }

  async function deleteAppImage(app: DesktopApp) {
    deletingAppImage = true;
    statusStore.setBusy(`Deleting ${app.name}…`);
    try {
      await invoke('delete_appimage', { execPath: app.file_path });
      if (selectedAppForDetails?.file_path === app.file_path) closeDetails();
      uiStore.addToast(`Deleted ${app.name}`, 'success');
      await loadApps();
    } catch (error) {
      uiStore.addToast(`Could not delete the AppImage: ${error}`, 'error');
    } finally {
      deletingAppImage = false;
      statusStore.clearBusy();
    }
  }

  // ─── Launch / reveal / copy ────────────────────────────────────────────────

  async function launchApp(app: DesktopApp) {
    try {
      uiStore.addToast(`Launching ${app.name}…`, 'info');
      await invoke('launch_desktop_app', { filePath: app.file_path });
    } catch (error) {
      uiStore.addToast(`Failed to launch: ${error}`, 'error');
    }
  }

  async function revealFile(app: DesktopApp) {
    try {
      await invoke('reveal_in_file_manager', { path: app.file_path });
    } catch {
      await navigator.clipboard.writeText(app.file_path);
      uiStore.addToast('Copied the file path instead', 'info');
    }
  }

  async function copyPackageId(app: DesktopApp) {
    const id = app.source === 'AppImage' ? app.file_path : app.package_id || app.name;
    await navigator.clipboard.writeText(id);
    uiStore.addToast(`Copied: ${id}`, 'info');
  }

  // ─── Uninstall ─────────────────────────────────────────────────────────────

  let uninstallLog = $state<string[]>([]);
  let uninstallingApp = $state<DesktopApp | null>(null);
  let isUninstalling = $state(false);
  let uninstallSucceeded = $state<boolean | null>(null);
  let progressOpen = $state(false);
  let logContainer = $state<HTMLElement | null>(null);

  const MAX_LOG_LINES = 500;

  function appendLog(line: string) {
    // A long dnf run can print thousands of lines; keep the drawer readable
    // and the DOM bounded.
    const next = [...uninstallLog, line];
    uninstallLog = next.length > MAX_LOG_LINES ? next.slice(-MAX_LOG_LINES) : next;
    queueMicrotask(async () => {
      await tick();
      if (logContainer) logContainer.scrollTop = logContainer.scrollHeight;
    });
  }

  function commandLabel(app: DesktopApp) {
    if (app.source === 'Flatpak') return `flatpak uninstall --user -y ${app.package_id}`;
    if (app.source === 'AppImage' || app.source === 'Local') return `rm ${app.file_path}`;
    return `dnf remove -y ${app.package_id}`;
  }

  function previewPackages(preview: string): string[] {
    const packages: string[] = [];
    let inTable = false;
    for (const raw of preview.split('\n')) {
      const line = raw.trim();
      const lower = line.toLowerCase();
      if (lower.startsWith('removing:')) {
        inTable = true;
        continue;
      }
      if (lower.startsWith('transaction summary')) {
        inTable = false;
        continue;
      }
      const apt = line.match(/^Remv\s+(\S+)/);
      if (apt) {
        packages.push(apt[1]);
        continue;
      }
      if (!inTable || !line || line.startsWith('=')) continue;
      if (lower.startsWith('package ') || lower.startsWith('removing ')) continue;
      const token = line.split(/\s+/)[0];
      if (/^[A-Za-z0-9]/.test(token)) packages.push(token);
    }
    return [...new Set(packages)].sort();
  }

  async function confirmUninstall(app: DesktopApp) {
    if (app.source === 'AppImage') {
      confirmDeleteAppImage(app);
      return;
    }
    if (!app.package_id) {
      uiStore.addToast('Cannot uninstall: the package ID is unknown', 'error');
      return;
    }
    if (!isRemovable(app)) {
      uiStore.addToast(
        'This launcher is installed system-wide and is not owned by a package, so it can only be removed by an administrator.',
        'warning'
      );
      return;
    }

    let expectedPreview: string | undefined;
    if (app.source === 'RPM') {
      try {
        expectedPreview = await invoke<string>('preview_rpm_removal', { name: app.package_id });
      } catch (error) {
        uiStore.addToast(`Could not prepare a safe removal preview: ${error}`, 'error');
        return;
      }
    }

    const packages = expectedPreview ? previewPackages(expectedPreview) : [];
    const systemWide = app.source === 'Flatpak' && app.file_path.includes('/var/lib/flatpak/');
    const summary: string[] = [`Remove "${app.name}"?`, ''];
    if (app.source === 'RPM') {
      summary.push(
        packages.length > 1
          ? `The package manager will remove this application and ${packages.length - 1} related package${packages.length === 2 ? '' : 's'}.`
          : 'The package manager will remove this application.'
      );
    } else if (app.source === 'Flatpak') {
      summary.push(`Flatpak will uninstall it from the ${systemWide ? 'system' : 'user'} installation.`);
    } else if (app.source === 'Local') {
      summary.push('The desktop launcher is removed. The program itself stays on disk.');
    } else {
      summary.push('The application is removed from the device.');
    }
    if (packages.length > 0) {
      summary.push('', `Packages in this transaction (${packages.length}):`);
      summary.push(...packages.slice(0, 10).map((name) => `• ${name}`));
      if (packages.length > 10) summary.push(`…and ${packages.length - 10} more`);
    }
    summary.push('', 'This cannot be undone.');

    uiStore.confirm('Uninstall application', summary.join('\n'), () => performUninstall(app, expectedPreview), true);
  }

  async function performUninstall(app: DesktopApp, expectedPreview?: string) {
    if (app.source !== 'Local' && !app.package_id) {
      uiStore.addToast('Cannot uninstall: the package ID is unknown', 'error');
      return;
    }

    closeDetails();
    uninstallingApp = app;
    isUninstalling = true;
    uninstallSucceeded = null;
    uninstallLog = [];
    progressOpen = true;
    appendLog(`Removing ${app.name} (${app.package_id || app.file_path})…`);
    statusStore.setBusy(`Removing ${app.name}…`);

    try {
      await invoke('uninstall_app', {
        packageId: app.package_id ?? '',
        source: app.source,
        expectedPreview,
        systemWide: app.source === 'Flatpak' && app.file_path.includes('/var/lib/flatpak/'),
        filePath: app.file_path,
      });
      uninstallSucceeded = true;
      appendLog(`Finished removing ${app.name}.`);
      statusStore.setLastCommand(commandLabel(app), 0, true);
      uiStore.addToast(`Removed ${app.name}`, 'success');
      await loadApps();
    } catch (error) {
      uninstallSucceeded = false;
      appendLog(`Error: ${error}`);
      statusStore.setLastCommand(commandLabel(app), 1, false);
      uiStore.addToast(`Removal failed: ${error}`, 'error');
    } finally {
      isUninstalling = false;
      statusStore.clearBusy();
    }
  }

  function viewInHistory() {
    progressOpen = false;
    uiStore.navigateTo('dnf-history', 'history');
  }

  // ─── Duplicates ────────────────────────────────────────────────────────────

  function confirmRemoveFlatpak(app: FlatpakApp) {
    uiStore.confirm(
      'Remove Flatpak app',
      `Remove "${app.name}" (${app.app_id}) from the ${app.installation} installation?\n\nThis cannot be undone.`,
      async () => {
        statusStore.setBusy(`Removing ${app.name}…`);
        try {
          await invoke('remove_flatpak', {
            appId: app.app_id,
            systemWide: app.installation === 'system',
          });
          uiStore.addToast(`Removed ${app.name}`, 'success');
          statusStore.setLastCommand(`flatpak uninstall -y ${app.app_id}`, 0, true);
          await loadApps();
        } catch (error) {
          uiStore.addToast(`Failed to remove the Flatpak: ${error}`, 'error');
          statusStore.setLastCommand(`flatpak uninstall -y ${app.app_id}`, 1, false);
        } finally {
          statusStore.clearBusy();
        }
      },
      true
    );
  }

  async function confirmRemoveRpm(pkg: RpmPackage) {
    let expectedPreview: string;
    try {
      expectedPreview = await invoke<string>('preview_rpm_removal', { name: pkg.name });
    } catch (error) {
      uiStore.addToast(`Could not prepare a safe removal preview: ${error}`, 'error');
      return;
    }
    const packages = previewPackages(expectedPreview);
    uiStore.confirm(
      'Remove native package',
      [
        `Remove "${pkg.name}" (${pkg.version})?`,
        packages.length > 0 ? '' : null,
        packages.length > 0 ? `Packages in this transaction (${packages.length}):` : null,
        ...packages.slice(0, 10).map((name) => `• ${name}`),
        packages.length > 10 ? `…and ${packages.length - 10} more` : null,
        '',
        'This cannot be undone.',
      ]
        .filter((line): line is string => line !== null)
        .join('\n'),
      async () => {
        statusStore.setBusy(`Removing ${pkg.name}…`);
        try {
          await invoke('remove_rpm', { name: pkg.name, expectedPreview });
          uiStore.addToast(`Removed ${pkg.name}`, 'success');
          statusStore.setLastCommand(`dnf remove -y ${pkg.name}`, 0, true);
          await loadApps();
        } catch (error) {
          uiStore.addToast(`Failed to remove the package: ${error}`, 'error');
          statusStore.setLastCommand(`dnf remove -y ${pkg.name}`, 1, false);
        } finally {
          statusStore.clearBusy();
        }
      },
      true
    );
  }

  // ─── Context menu ──────────────────────────────────────────────────────────

  let contextMenu = $state<{ open: boolean; x: number; y: number; app: DesktopApp | null }>({
    open: false,
    x: 0,
    y: 0,
    app: null,
  });

  function openContextMenu(event: MouseEvent, app: DesktopApp) {
    event.preventDefault();
    event.stopPropagation();
    contextMenu = { open: true, x: event.clientX, y: event.clientY, app };
  }

  const contextMenuItems = $derived.by((): ContextMenuItem[] => {
    const app = contextMenu.app;
    if (!app) return [];
    const items: ContextMenuItem[] = [
      { label: 'Launch', icon: Play, action: () => launchApp(app) },
      { label: 'Inspect details', icon: Info, action: () => openDetails(app) },
      { label: 'Show in file manager', icon: FolderOpen, action: () => revealFile(app) },
      { label: 'Copy package ID', icon: Copy, action: () => copyPackageId(app) },
      { label: '', divider: true },
    ];
    if (app.source === 'AppImage') {
      const hasEntry = Boolean(app.package_id);
      items.push({
        label: hasEntry ? 'Remove from applications menu' : 'Add to applications menu',
        icon: hasEntry ? X : ImagePlus,
        action: () => setAppImageShortcut(app, !hasEntry),
      });
      items.push({ label: 'Delete AppImage…', icon: Trash2, danger: true, action: () => confirmDeleteAppImage(app) });
    } else if (isRemovable(app)) {
      items.push({ label: 'Uninstall application…', icon: Trash2, danger: true, action: () => confirmUninstall(app) });
    } else {
      items.push({
        label: 'System-wide launcher — no package owner',
        icon: AlertTriangle,
        disabled: true,
      });
    }
    return items;
  });

  // ─── Init ──────────────────────────────────────────────────────────────────

  onMount(() => {
    loadApps();
    let disposed = false;
    let unlisten: UnlistenFn | undefined;
    listen<string>('uninstall-log', (event) => appendLog(event.payload))
      .then((stop) => {
        if (disposed) stop();
        else unlisten = stop;
      })
      .catch((error) => console.warn('Could not subscribe to removal output', error));
    return () => {
      disposed = true;
      unlisten?.();
    };
  });


</script>
<div class="module-page">
  <PageHeader title="App Manager" subtitle="Review and remove installed graphical applications">
    <span class="scan-summary">
      {#if loading}
        <RefreshCw size={13} class="animate-spin-slow" /> Scanning…
      {:else}
        {baseApps.length} apps{#if hiddenCount > 0} · {hiddenCount} hidden{/if}{#if lastScannedAt} · scanned {lastScannedAt.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })}{/if}
      {/if}
    </span>
    <button class="header-refresh-btn" onclick={loadApps} disabled={loading || isUninstalling || deletingAppImage}>
      <RefreshCw size={13} class={loading ? 'animate-spin-slow' : ''} /> Refresh
    </button>
  </PageHeader>

  {#if duplicates.length > 0 && sourceFilter !== 'Duplicates'}
    <div class="duplicate-banner">
      <span class="duplicate-text">
        <AlertTriangle size={15} />
        {duplicates.length} application{duplicates.length === 1 ? '' : 's'} installed twice (native and Flatpak).
      </span>
      <Button variant="outline" size="sm" onclick={() => (sourceFilter = 'Duplicates')}>
        Review duplicates
      </Button>
    </div>
  {/if}

  <div class="controls-row">
    <div class="controls-left">
      <SearchBar
        bind:value={filter}
        placeholder="Search applications…"
        disabled={isUninstalling || deletingAppImage}
        style="flex: 1; max-width: 320px;"
      />
      <FilterChips
        options={sourceFilterOptions}
        bind:value={sourceFilter}
        label="Filter applications by source"
        disabled={isUninstalling || deletingAppImage}
      />
      <ToggleButton
        bind:active={showHidden}
        title={showHidden
          ? 'Hide entries that the application menu does not show'
          : 'Show entries marked NoDisplay or Hidden'}
        disabled={isUninstalling || deletingAppImage}
      >
        <Eye size={12} />
        Hidden
        <span class="hidden-count">{hiddenCount}</span>
      </ToggleButton>
    </div>

    <div class="controls-right">
      <span class="result-count">
        {sourceFilter === 'Duplicates' ? filteredDuplicates.length : filteredApps.length} shown
      </span>
      <label class="sort-control">
        <span>Sort</span>
        <Select bind:value={sortBy} size="sm" ariaLabel="Sort applications">
          <option value="name">Name</option>
          <option value="source">Source</option>
          <option value="size">Size</option>
          <option value="date">Install date</option>
        </Select>
      </label>
      <button
        type="button"
        class="sort-direction"
        onclick={() => (sortDir = sortDir === 'asc' ? 'desc' : 'asc')}
        title={sortDir === 'asc' ? 'Sort ascending' : 'Sort descending'}
        aria-label={sortDir === 'asc' ? 'Sort ascending' : 'Sort descending'}
      >
        {sortDir === 'asc' ? '↑' : '↓'}
      </button>
    </div>
  </div>

<AppManagerTable
{appIcon}
{apps}
{confirmDeleteAppImage}
{confirmRemoveFlatpak}
{confirmRemoveRpm}
{confirmUninstall}
{copyPackageId}
{duplicates}
bind:filter
{filteredApps}
{filteredDuplicates}
{formatBytes}
{formatDate}
{hiddenCount}
{isRemovable}
{launchApp}
{loadApps}
{loading}
{openContextMenu}
{openDetails}
{revealFile}
{setAppImageShortcut}
{showHidden}
{sortBy}
{sortDir}
bind:sourceFilter
{sourceLabel}
{sourceVariant}
{toggleSort}
/>
</div>

<AppManagerDetails
{PERMISSIONS}
bind:activeDetailTab
{appDetails}
{appIcon}
{appimageShortcutEnabled}
{chooseAppImageIcon}
{closeDetails}
{confirmDeleteAppImage}
{confirmUninstall}
{deletingAppImage}
{dependencies}
{dependencyGroups}
{flatpakPermissions}
{flatpakPermissionsOwner}
{formatBytes}
{formatDate}
{isRemovable}
{isUninstalling}
{launchApp}
{loading}
{loadingDependencies}
{loadingDetails}
{loadingPermissions}
{readAppImageIcon}
{readingIcon}
{registeringShortcut}
{revealFile}
{selectedAppForDetails}
{setAppImageShortcut}
bind:showMoreFiles
{sourceLabel}
{sourceVariant}
{toggleFlatpakPermission}
/>

<AppManagerProgress
{isUninstalling}
bind:logContainer
bind:progressOpen
bind:uninstallLog
{uninstallSucceeded}
bind:uninstallingApp
{viewInHistory}
/>

<ContextMenu
  bind:isOpen={contextMenu.open}
  x={contextMenu.x}
  y={contextMenu.y}
  title={contextMenu.app?.name ?? ''}
  badge={contextMenu.app ? { text: sourceLabel(contextMenu.app.source), variant: contextBadgeVariant(contextMenu.app.source) } : undefined}
  items={contextMenuItems}
/>

<style>
.module-page {
    display: flex;
    flex-direction: column;
    height: 100%;
    position: relative;
    overflow: hidden;
  }
.scan-summary {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 11.5px;
    color: var(--color-text-muted);
    white-space: nowrap;
  }
.duplicate-banner {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    margin: 0;
    padding: 8px 14px;
    border: 1px solid rgba(245, 158, 11, 0.25);
    background: rgba(245, 158, 11, 0.05);
    border-radius: 8px;
    font-size: 12px;
  }
.duplicate-text {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    color: var(--color-text-primary);
  }
.duplicate-text :global(svg) {
    color: var(--color-warning);
  }
.controls-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    flex-wrap: wrap;
    flex-shrink: 0;
  }
.controls-left {
    display: flex;
    align-items: center;
    gap: 16px;
    flex-wrap: wrap;
    flex: 1;
    min-width: 280px;
  }
.controls-right {
    display: flex;
    align-items: center;
    gap: 10px;
  }
.result-count {
    font-size: 11.5px;
    color: var(--color-text-muted);
    white-space: nowrap;
  }
.sort-control {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 11.5px;
    color: var(--color-text-muted);
  }
.sort-direction {
    width: 28px;
    height: 28px;
    border-radius: 6px;
    border: 1px solid var(--color-border);
    background: var(--color-bg-input);
    color: var(--color-text-secondary);
    font-size: 13px;
    line-height: 1;
    cursor: pointer;
  }
.sort-direction:hover {
    color: var(--color-accent);
    border-color: var(--color-accent);
  }
.hidden-count {
    font-family: var(--font-mono);
    font-size: 10px;
    font-weight: 700;
    color: var(--color-text-muted);
    background: var(--color-bg-raised);
    border-radius: 999px;
    padding: 1px 6px;
    line-height: 1.3;
  }
@keyframes fade-in {
    from { opacity: 0; }
    to { opacity: 1; }
  }
@keyframes slide-in {
    from { transform: translateX(100%); }
    to { transform: translateX(0); }
  }
@keyframes drawer-in {
    from { opacity: 0; transform: translateY(12px); }
    to { opacity: 1; transform: translateY(0); }
  }
</style>
