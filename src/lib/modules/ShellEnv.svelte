<script lang="ts">
  import SearchBar from '../components/ui/SearchBar.svelte';
  import Select from '../components/ui/Select.svelte';
  import TabGroup from '../components/ui/TabGroup.svelte';
  import { tableFeatures } from '../actions/tableFeatures';
  import Button from '../components/ui/Button.svelte';
  import Input from '../components/ui/Input.svelte';
  import Badge from '../components/ui/Badge.svelte';
  import Toggle from '../components/ui/Toggle.svelte';
  import SideDrawer from '../components/SideDrawer.svelte';
  import EmptyState from '../components/ui/EmptyState.svelte';

  import { invoke } from '@tauri-apps/api/core';
  import { Terminal, Variable, FolderOpen, Eye, RefreshCw, Plus, Trash2, Sparkles, Copy, Check, X, Pencil } from '@lucide/svelte';
  import { Save, AlertTriangle, CheckCircle2, XCircle, ChevronDown, ChevronRight } from '@lucide/svelte';
  import { FileCode, ArchiveRestore, Folder } from '@lucide/svelte';
  import { uiStore } from '../stores/ui.svelte.ts';
  import { statusStore } from '../stores/status.svelte.ts';
  import { aiStore } from '../stores/aiStore.svelte.ts';
  import { redactSensitiveData } from '../utils/aiRedaction';
  import PageHeader from '../components/PageHeader.svelte';
  import ShellVariablesTab from './shell-env/ShellVariablesTab.svelte';
  import ShellPathTab from './shell-env/ShellPathTab.svelte';
  import ShellProfileFilesTab from './shell-env/ShellProfileFilesTab.svelte';
  import ShellPreviewTab from './shell-env/ShellPreviewTab.svelte';

  // ─── AI Terminal Assistant State ──────────────────────────────────────────
  let showAiAssistant = $state(false);
  let aiPrompt = $state('');
  let aiLoading = $state(false);
  let aiResponse = $state<{ generated_command: string; explanation: string; safety_level: string } | null>(null);
  let copiedCommand = $state(false);

  async function handleGenerateCommand() {
    if (!aiPrompt.trim()) return;
    aiLoading = true;
    aiResponse = null;
    try {
      const res = await invoke<any>('ai_generate_terminal_command', {
        prompt: redactSensitiveData(aiPrompt.trim()),
        settings: aiStore.getSettingsPayload(),
      });
      aiResponse = res;
    } catch (e: any) {
      uiStore.addToast(`AI Generation failed: ${e}`, 'error');
    } finally {
      aiLoading = false;
    }
  }

  function copyCommand(cmd: string) {
    navigator.clipboard.writeText(cmd);
    copiedCommand = true;
    setTimeout(() => copiedCommand = false, 2000);
    uiStore.addToast('Copied to clipboard', 'info');
  }

  // ─── Types ─────────────────────────────────────────────────────────────────

  interface ShellVar {
    name: string; value: string; raw_line: string;
    line_number: number; source_path: string; live_value: string | null;
  }
  interface ShellVarGroup {
    source_path: string; display_name: string; is_system: boolean; vars: ShellVar[];
  }
  interface ProfileFile {
    path: string; display_name: string; last_modified: string;
    writable: boolean; line_count: number; is_system: boolean;
  }
  interface PathEntry { directory: string; source_path: string | null; exists: boolean; }
  interface ShellBackup { backup_path: string; original_path: string; timestamp: string; filename: string; }
  interface LiveEnvVar {
    name: string; live_value: string; defined_value: string | null;
    in_sync: boolean; source_path: string | null;
  }

  // ─── State ─────────────────────────────────────────────────────────────────

  let activeTab = $state<'variables' | 'path' | 'files' | 'preview'>(
    uiStore.targetSubTab && ['variables', 'path', 'files', 'preview'].includes(uiStore.targetSubTab)
      ? (uiStore.targetSubTab as any)
      : 'variables'
  );
  if (uiStore.targetSubTab && ['variables', 'path', 'files', 'preview'].includes(uiStore.targetSubTab)) {
    uiStore.targetSubTab = null;
  }

  // Variables tab
  let varGroups = $state<ShellVarGroup[]>([]);
  let varsLoading = $state(false);
  // Explicit per-group open/close choice (true = expanded). Groups with no
  // entry follow the default: collapsed — except while filtering, where they
  // auto-open so the matches are actually visible.
  let groupStates = $state<Record<string, boolean>>({});
  let editingVar = $state<{ v: ShellVar; newName: string; newValue: string } | null>(null);
  let addVarForm = $state<{ targetFile: string; name: string; value: string } | null>(null);
  let showAddVarDrawer = $state(false);
  let savingVar = $state(false);
  let filterVars = $state('');
  let variableFilter = $state<'all' | 'files' | 'conflicts'>('all');
  let showLiveValues = $state(false);
  let liveValuesMap = $state<Map<string, string>>(new Map());
  let loadingLive = $state(false);

  // PATH tab
  let pathEntries = $state<PathEntry[]>([]);
  let pathLoading = $state(false);
  let addPathForm = $state<{ directory: string; profile_path: string } | null>(null);
  let showAddPathDrawer = $state(false);
  let profileFiles = $state<ProfileFile[]>([]);

  // Files tab
  let filesLoading = $state(false);
  let selectedFile = $state<ProfileFile | null>(null);
  let fileLoadToken = 0;
  let fileContent = $state('');
  let savedFileContent = $state('');
  let fileEditorLoading = $state(false);
  let fileSaving = $state(false);
  let backups = $state<ShellBackup[]>([]);
  let backupsLoading = $state(false);
  let showBackupsFor = $state<string | null>(null);
  let showBackupsDrawer = $state(false);
  let profileFileSearch = $state('');
  let backupSearch = $state('');
  let newProfileDName = $state('');
  let showNewFileForm = $state(false);
  let wordWrap = $state(true);

  let filteredProfileFiles = $derived.by(() => {
    if (!profileFileSearch.trim()) return profileFiles;
    const q = profileFileSearch.toLowerCase().trim();
    return profileFiles.filter(f =>
      f.display_name.toLowerCase().includes(q) ||
      f.path.toLowerCase().includes(q)
    );
  });

  let filteredBackups = $derived.by(() => {
    let list = backups;
    if (showBackupsFor && showBackupsFor !== 'all') {
      list = list.filter(b => b.original_path === showBackupsFor);
    }
    if (!backupSearch.trim()) return list;
    const q = backupSearch.toLowerCase().trim();
    return list.filter(b =>
      b.filename.toLowerCase().includes(q) ||
      b.original_path.toLowerCase().includes(q) ||
      b.timestamp.toLowerCase().includes(q)
    );
  });

  // Preview tab
  let liveEnv = $state<LiveEnvVar[]>([]);
  let previewLoading = $state(false);
  let filterLive = $state('');
  let showOnlyUnsynced = $state(false);
  let selectedSourceFile = $state('');

  // ─── Computed ─────────────────────────────────────────────────────────────

  const conflictMap = $derived.by(() => {
    const m = new Map<string, string[]>();
    for (const g of varGroups) {
      for (const v of g.vars) {
        const arr = m.get(v.name) ?? [];
        arr.push(g.source_path);
        m.set(v.name, arr);
      }
    }
    return m;
  });

  const filteredGroups = $derived.by(() => {
    let groups = varGroups;

    if (variableFilter === 'files') {
      groups = groups.filter(g => g.vars.length > 0);
    } else if (variableFilter === 'conflicts') {
      groups = groups
        .map(g => ({
          ...g,
          vars: g.vars.filter(v => (conflictMap.get(v.name)?.length ?? 0) > 1),
        }))
        .filter(g => g.vars.length > 0);
    }

    if (!filterVars.trim()) return groups;

    const q = filterVars.toLowerCase();
    return groups
      .map(g => ({
        ...g,
        vars: g.vars.filter(
          v =>
            v.name.toLowerCase().includes(q) ||
            v.value.toLowerCase().includes(q),
        ),
      }))
      .filter(g => g.vars.length > 0);
  });

  const filteredLiveEnv = $derived(
    liveEnv.filter(v => {
      if (showOnlyUnsynced && v.in_sync) return false;
      if (filterLive) {
        return (
          v.name.toLowerCase().includes(filterLive.toLowerCase()) ||
          v.live_value.toLowerCase().includes(filterLive.toLowerCase())
        );
      }
      return true;
    })
  );

  const hasFileChanges = $derived(fileContent !== savedFileContent);

  const totalVars = $derived(varGroups.reduce((count, group) => count + group.vars.length, 0));
  const filesWithExports = $derived(varGroups.filter(group => group.vars.length > 0).length);
  const conflictNames = $derived(
    [...conflictMap].filter(([, sources]) => sources.length > 1).length
  );


  // ─── Init ──────────────────────────────────────────────────────────────────

  $effect(() => {
    loadVarGroups();
    loadProfileFiles();
  });

  $effect(() => {
    if (activeTab === 'path' && pathEntries.length === 0) loadPathEntries();
  });

  // Leaving the module unmounts the file editor and would discard the draft.
  $effect(() => {
    if (!hasFileChanges) return;
    return uiStore.registerLeaveGuard(() => hasFileChanges);
  });

  // ─── Variables tab ─────────────────────────────────────────────────────────

  async function loadVarGroups() {
    varsLoading = true;
    statusStore.setBusy('Parsing profile files…');
    try {
      varGroups = await invoke<ShellVarGroup[]>('shell_parse_all_exports');
      groupStates = {}; // all groups start collapsed
      statusStore.setLastCommand('grep -r "export" /etc/profile.d ~/.bashrc', 0, true);
    } catch (e) {
      uiStore.addToast(`Failed to parse profiles: ${e}`, 'error');
      statusStore.setLastCommand('grep -r "export" /etc/profile.d ~/.bashrc', 1, false);
    } finally {
      varsLoading = false;
      statusStore.clearBusy();
    }
  }

  async function loadLiveValues() {
    loadingLive = true;
    try {
      // One login-shell run returns every value; the old code started one
      // `printenv` per variable.
      const live = await invoke<LiveEnvVar[]>('shell_get_live_env');
      liveValuesMap = new Map(live.map(entry => [entry.name, entry.live_value]));
    } catch (e) {
      uiStore.addToast(`Failed to read live values: ${e}`, 'error');
    } finally {
      loadingLive = false;
    }
  }

  function isGroupExpanded(path: string) {
    if (path in groupStates) return groupStates[path];
    return filterVars.trim().length > 0 || variableFilter !== 'all';
  }

  function toggleGroup(path: string) {
    groupStates[path] = !isGroupExpanded(path);
  }

  function startAddVar(targetFile: string) {
    addVarForm = { targetFile, name: '', value: '' };
    showAddVarDrawer = true;
  }

  function startEditVar(v: ShellVar) {
    editingVar = { v, newName: v.name, newValue: v.value };
  }

  async function saveVar() {
    if (!addVarForm) return;
    if (!addVarForm.name.trim() || !addVarForm.targetFile) {
      uiStore.addToast('Name and target file are required', 'warning');
      return;
    }
    savingVar = true;
    statusStore.setBusy(`Writing export to ${addVarForm.targetFile}…`);
    try {
      await invoke('shell_write_var', {
        path: addVarForm.targetFile,
        name: addVarForm.name.trim(),
        value: addVarForm.value,
        oldLine: null,
        lineNumber: 0,
      });
      uiStore.addToast(`Added export ${addVarForm.name} ✓`, 'success');
      statusStore.setLastCommand(`echo "export ${addVarForm.name}=..." >> ${addVarForm.targetFile}`, 0, true);
      addVarForm = null;
      showAddVarDrawer = false;
      await loadVarGroups();
    } catch (e) {
      uiStore.addToast(`Failed to save: ${e}`, 'error');
      statusStore.setLastCommand(`echo "export ${addVarForm?.name ?? ''}=..." >> ${addVarForm?.targetFile ?? ''}`, 1, false);
    } finally {
      savingVar = false;
      statusStore.clearBusy();
    }
  }

  async function saveEditVar() {
    if (!editingVar) return;
    savingVar = true;
    statusStore.setBusy('Rewriting export line…');
    try {
      await invoke('shell_write_var', {
        path: editingVar.v.source_path,
        name: editingVar.newName.trim(),
        value: editingVar.newValue,
        oldLine: editingVar.v.raw_line,
        lineNumber: editingVar.v.line_number,
      });
      uiStore.addToast(`Updated ${editingVar.newName} ✓`, 'success');
      statusStore.setLastCommand(`sed -i 's/.../.../' ${editingVar?.v.source_path ?? ''}`, 0, true);
      editingVar = null;
      await loadVarGroups();
    } catch (e) {
      uiStore.addToast(`Failed to save: ${e}`, 'error');
      statusStore.setLastCommand(`sed -i 's/.../.../' ${editingVar?.v.source_path ?? ''}`, 1, false);
    } finally {
      savingVar = false;
      statusStore.clearBusy();
    }
  }

  function confirmDeleteVar(v: ShellVar) {
    uiStore.confirm(
      'Delete Variable',
      `Remove "export ${v.name}" from ${v.source_path}?\n\nThis will delete the line:\n${v.raw_line}`,
      async () => {
        try {
          await invoke('shell_delete_var', {
            path: v.source_path,
            rawLine: v.raw_line,
            lineNumber: v.line_number,
          });
          uiStore.addToast(`Deleted ${v.name} ✓`, 'success');
          statusStore.setLastCommand(`sed -i '/${v.name}=/d' ${v.source_path}`, 0, true);
          await loadVarGroups();
        } catch (e) {
          uiStore.addToast(`Delete failed: ${e}`, 'error');
          statusStore.setLastCommand(`sed -i '/${v.name}=/d' ${v.source_path}`, 1, false);
        }
      },
      true,
    );
  }

  // ─── PATH tab ──────────────────────────────────────────────────────────────

  async function loadPathEntries() {
    pathLoading = true;
    statusStore.setBusy('Parsing $PATH…');
    try {
      pathEntries = await invoke<PathEntry[]>('shell_parse_path');
      statusStore.setLastCommand('echo $PATH | tr ":" "\\n"', 0, true);
    } catch (e) {
      uiStore.addToast(`Failed to parse PATH: ${e}`, 'error');
      statusStore.setLastCommand('echo $PATH | tr ":" "\\n"', 1, false);
    } finally {
      pathLoading = false;
      statusStore.clearBusy();
    }
  }

  function startAddPath() {
    addPathForm = { directory: '', profile_path: profileFiles[0]?.path ?? '' };
    showAddPathDrawer = true;
  }

  async function addPathEntry() {
    if (!addPathForm?.directory.trim() || !addPathForm?.profile_path) {
      uiStore.addToast('Directory and target profile are required', 'warning');
      return;
    }
    try {
      await invoke('shell_add_path_entry', {
        directory: addPathForm.directory.trim(),
        profilePath: addPathForm.profile_path,
      });
      uiStore.addToast(`Added ${addPathForm.directory} to PATH ✓`, 'success');
      statusStore.setLastCommand(`echo 'export PATH="$PATH:${addPathForm.directory}"' >> ${addPathForm.profile_path}`, 0, true);
      addPathForm = null;
      showAddPathDrawer = false;
      await loadPathEntries();
    } catch (e) {
      uiStore.addToast(`Failed to add PATH entry: ${e}`, 'error');
      statusStore.setLastCommand(`echo 'export PATH="$PATH:${addPathForm?.directory ?? ''}"' >> ${addPathForm?.profile_path ?? ''}`, 1, false);
    }
  }

  function confirmRemovePath(entry: PathEntry) {
    if (!entry.source_path) {
      uiStore.addToast('Cannot remove: source file unknown', 'warning');
      return;
    }
    uiStore.confirm(
      'Remove PATH Entry',
      `Remove "${entry.directory}" from $PATH?\nThis will remove the matching line from ${entry.source_path}.`,
      async () => {
        try {
          await invoke('shell_remove_path_entry', {
            directory: entry.directory,
            profilePath: entry.source_path,
          });
          uiStore.addToast(`Removed ${entry.directory} from PATH ✓`, 'success');
          statusStore.setLastCommand(`sed -i 's|${entry.directory}||g' ${entry.source_path}`, 0, true);
          await loadPathEntries();
        } catch (e) {
          uiStore.addToast(`Remove failed: ${e}`, 'error');
          statusStore.setLastCommand(`sed -i 's|${entry.directory}||g' ${entry.source_path}`, 1, false);
        }
      },
      true,
    );
  }

  // ─── Files tab ─────────────────────────────────────────────────────────────

  async function loadProfileFiles() {
    filesLoading = true;
    try {
      profileFiles = await invoke<ProfileFile[]>('shell_list_profile_files');
      statusStore.setLastCommand('ls /etc/profile /etc/profile.d/* ~/.bashrc ~/.bash_profile', 0, true);
    } catch (e) {
      uiStore.addToast(`Failed to list profile files: ${e}`, 'error');
      statusStore.setLastCommand('ls /etc/profile /etc/profile.d/* ~/.bashrc ~/.bash_profile', 1, false);
    } finally {
      filesLoading = false;
    }
  }

  async function openFile(f: ProfileFile) {
    const token = ++fileLoadToken;
    fileEditorLoading = true;
    try {
      const content = await invoke<string>('shell_read_profile_file', { path: f.path });
      // A slower read from a previously-clicked file must not overwrite the
      // file the user selected last.
      if (token !== fileLoadToken) return;
      // Only switch the editor once the content is in hand. Switching first
      // would pair the old file's text with the new file's path, and Save
      // would write it to the wrong profile.
      selectedFile = f;
      fileContent = content;
      savedFileContent = content;
      statusStore.setLastCommand(`cat ${f.path}`, 0, true);
    } catch (e) {
      if (token !== fileLoadToken) return;
      uiStore.addToast(`Cannot read ${f.path}: ${e}`, 'error');
      statusStore.setLastCommand(`cat ${f.path}`, 1, false);
    } finally {
      if (token === fileLoadToken) fileEditorLoading = false;
    }
  }

  function selectFile(f: ProfileFile) {
    if (selectedFile?.path === f.path) return;
    if (hasFileChanges) {
      uiStore.confirm(
        'Unsaved File Changes',
        `${selectedFile?.display_name ?? 'The current file'} has unsaved changes. Opening ${f.display_name} will discard them. Continue?`,
        () => void openFile(f),
        true
      );
      return;
    }
    void openFile(f);
  }

  async function saveFile() {
    if (!selectedFile) return;
    fileSaving = true;
    statusStore.setBusy(`Saving ${selectedFile.display_name}…`);
    try {
      await invoke('shell_write_profile_file', { path: selectedFile.path, content: fileContent });
      uiStore.addToast(`Saved ${selectedFile.display_name} ✓`, 'success');
      statusStore.setLastCommand(`echo "..." > ${selectedFile.path}`, 0, true);
      savedFileContent = fileContent;
    } catch (e) {
      uiStore.addToast(`Save failed: ${e}`, 'error');
      statusStore.setLastCommand(`echo "..." > ${selectedFile.path}`, 1, false);
    } finally {
      fileSaving = false;
      statusStore.clearBusy();
    }
  }

  async function loadBackups() {
    backupsLoading = true;
    try {
      backups = await invoke<ShellBackup[]>('shell_list_backups');
      statusStore.setLastCommand('ls /etc/profile.d/backups', 0, true);
    } catch (e) {
      uiStore.addToast(`Failed to load backups: ${e}`, 'error');
      statusStore.setLastCommand('ls /etc/profile.d/backups', 1, false);
    } finally {
      backupsLoading = false;
    }
  }

  function confirmRestoreBackup(bk: ShellBackup) {
    uiStore.confirm(
      'Restore Backup',
      `Restore "${bk.filename}" to "${bk.original_path}"?\nCurrent file will be backed up first.`,
      async () => {
        try {
          await invoke('shell_restore_backup', { backupPath: bk.backup_path, originalPath: bk.original_path });
          uiStore.addToast('Backup restored ✓', 'success');
          statusStore.setLastCommand(`cp ${bk.backup_path} ${bk.original_path}`, 0, true);
          if (selectedFile?.path === bk.original_path) {
            fileContent = await invoke<string>('shell_read_profile_file', { path: bk.original_path });
            savedFileContent = fileContent;
          }
        } catch (e) {
          uiStore.addToast(`Restore failed: ${e}`, 'error');
          statusStore.setLastCommand(`cp ${bk.backup_path} ${bk.original_path}`, 1, false);
        }
      },
    );
  }

  function openBackupsVault(forFile?: string) {
    showBackupsFor = forFile || 'all';
    backupSearch = '';
    loadBackups();
    showBackupsDrawer = true;
  }

  async function createProfileDFile() {
    if (!newProfileDName.trim()) {
      uiStore.addToast('Enter a file name', 'warning');
      return;
    }
    try {
      const path = await invoke<string>('shell_create_profile_d_file', { name: newProfileDName });
      uiStore.addToast(`Created ${path} ✓`, 'success');
      statusStore.setLastCommand(`touch /etc/profile.d/${newProfileDName}.sh`, 0, true);
      showNewFileForm = false;
      newProfileDName = '';
      await loadProfileFiles();
    } catch (e) {
      uiStore.addToast(`Create failed: ${e}`, 'error');
      statusStore.setLastCommand(`touch /etc/profile.d/${newProfileDName}.sh`, 1, false);
    }
  }

  // ─── Preview tab ───────────────────────────────────────────────────────────

  async function loadLiveEnv() {
    previewLoading = true;
    statusStore.setBusy('Running bash -l -c env…');
    try {
      liveEnv = await invoke<LiveEnvVar[]>('shell_get_live_env');
      statusStore.setLastCommand('bash -l -c env', 0, true);
    } catch (e) {
      uiStore.addToast(`Failed to get live env: ${e}`, 'error');
      statusStore.setLastCommand('bash -l -c env', 1, false);
    } finally {
      previewLoading = false;
      statusStore.clearBusy();
    }
  }

  async function sourceFile(f: ProfileFile) {
    statusStore.setBusy(`source ${f.path}…`);
    try {
      const vars = await invoke<LiveEnvVar[]>('shell_source_file', { path: f.path });
      // merge into liveEnv
      const map = new Map(liveEnv.map(v => [v.name, v]));
      for (const v of vars) map.set(v.name, v);
      liveEnv = [...map.values()];
      uiStore.addToast(`Sourced ${f.display_name} ✓`, 'success');
      statusStore.setLastCommand(`source ${f.path}`, 0, true);
    } catch (e) {
      uiStore.addToast(`Source failed: ${e}`, 'error');
      statusStore.setLastCommand(`source ${f.path}`, 1, false);
    } finally {
      statusStore.clearBusy();
    }
  }

  // ─── Helpers ───────────────────────────────────────────────────────────────

  function shortPath(p: string): string {
    const home = p.match(/^\/home\/[^/]+/);
    return home ? p.replace(home[0], '~') : p;
  }
</script>

<!-- ─── Page ────────────────────────────────────────────────────────────── -->
<div class="module-page">
  <!-- Header -->
  <PageHeader
    title="Shell Environment"
    subtitle="Exports, PATH and startup files for your login shell"
   
  >
    <TabGroup
      size="sm"
      tabs={[
        { id: 'variables', label: 'Variables', icon: Variable, count: totalVars },
        { id: 'path', label: 'PATH', icon: FolderOpen, count: pathEntries.length },
        { id: 'files', label: 'Profile Files', icon: FileCode, count: profileFiles.length },
        { id: 'preview', label: 'Live Preview', icon: Eye }
      ]}
      bind:activeTab={activeTab}
    />
    {#if uiStore.advancedFeatures && aiStore.enabled && !showAiAssistant}
      <Button variant="ghost" size="sm" onclick={() => showAiAssistant = true} title="Open the AI terminal assistant">
        <Sparkles size={14} style="color: var(--color-accent);" /> AI command
      </Button>
    {/if}
  </PageHeader>

  {#if uiStore.advancedFeatures && aiStore.enabled && showAiAssistant}
    <section class="ai-card">
      <div class="ai-head">
        <div class="ai-title">
          <Sparkles size={15} />
          <span>AI terminal assistant</span>
          <Badge variant="muted">natural language</Badge>
        </div>
        <button
          type="button"
          class="ai-close"
          onclick={() => (showAiAssistant = false)}
          title="Hide the assistant"
          aria-label="Hide the assistant"
        >
          <X size={14} />
        </button>
      </div>

      <div class="ai-row">
        <input
          class="input ai-input"
          type="text"
          bind:value={aiPrompt}
          onkeydown={(e) => e.key === 'Enter' && handleGenerateCommand()}
          placeholder="e.g. find log files over 100 MB from the last 7 days"
          aria-label="Describe the command you need"
        />
        <Button variant="primary" size="sm" onclick={handleGenerateCommand} disabled={aiLoading || !aiPrompt.trim()}>
          {#if aiLoading}<RefreshCw size={13} class="animate-spin-slow" />{:else}<Sparkles size={13} />{/if}
          Generate
        </Button>
      </div>

      {#if aiResponse}
        <div class="ai-result">
          <div class="ai-result-head">
            <span>Generated command</span>
            <Badge variant={aiResponse.safety_level === 'safe' ? 'success' : 'error'}>
              {aiResponse.safety_level}
            </Badge>
          </div>
          <div class="ai-command">
            <code>{aiResponse.generated_command}</code>
            <Button variant="outline" size="xs" onclick={() => copyCommand(aiResponse?.generated_command ?? '')}>
              {#if copiedCommand}<Check size={12} />{:else}<Copy size={12} />{/if} Copy
            </Button>
          </div>
          <p class="ai-explain">{aiResponse.explanation}</p>
        </div>
      {/if}
    </section>
  {/if}

  <div class="controls-row">
    {#if activeTab === 'variables'}
      <div class="var-summary" aria-label="Filter variables">
        <button
          type="button"
          class="summary-stat"
          class:active={variableFilter === 'all'}
          aria-pressed={variableFilter === 'all'}
          onclick={() => { variableFilter = 'all'; filterVars = ''; }}
          title="Show all variables"
        >
          <Variable size={12} /><strong>{totalVars}</strong> {totalVars === 1 ? 'var' : 'vars'}
        </button>
        <span class="summary-divider"></span>
        <button
          type="button"
          class="summary-stat"
          class:active={variableFilter === 'files'}
          aria-pressed={variableFilter === 'files'}
          onclick={() => { variableFilter = variableFilter === 'files' ? 'all' : 'files'; }}
          title="Show only files with exported variables"
        >
          <FileCode size={12} /><strong>{filesWithExports}</strong> {filesWithExports === 1 ? 'file' : 'files'}
        </button>
        <span class="summary-divider"></span>
        <button
          type="button"
          class="summary-stat"
          class:warn={conflictNames > 0}
          class:active={variableFilter === 'conflicts'}
          aria-pressed={variableFilter === 'conflicts'}
          onclick={() => { variableFilter = variableFilter === 'conflicts' ? 'all' : 'conflicts'; }}
          title="Show only variables defined in more than one file"
        >
          <AlertTriangle size={12} /><strong>{conflictNames}</strong> {conflictNames === 1 ? 'conflict' : 'conflicts'}
        </button>
      </div>
    {/if}
    <div class="tab-actions" class:preview-actions={activeTab === 'preview'}>
      {#if activeTab === 'variables'}
        <button class="header-refresh-btn" onclick={loadVarGroups} disabled={varsLoading}>
          <RefreshCw size={13} class={varsLoading ? 'animate-spin-slow' : ''} /> Refresh
        </button>
        <SearchBar bind:value={filterVars} placeholder="Filter variables…" style="margin:0; width:220px" />
        <Button variant="outline" size="sm" onclick={() => { showLiveValues = !showLiveValues; if (showLiveValues) loadLiveValues(); }}>
          <Eye size={14} /> {showLiveValues ? 'Hide live values' : 'Live values'}
        </Button>
        <Button variant="primary" size="sm" onclick={() => startAddVar(profileFiles[0]?.path || '')}>
          <Plus size={13} /> Add Variable
        </Button>
      {:else if activeTab === 'path'}
        <button class="header-refresh-btn" onclick={loadPathEntries} disabled={pathLoading} id="shell-reload-path">
          <RefreshCw size={14} class={pathLoading ? 'animate-spin-slow' : ''} /> Refresh
        </button>
        <Button variant="primary" onclick={startAddPath} id="shell-add-path">
          <Plus size={14} /> Add Entry
        </Button>
      {:else if activeTab === 'files'}
        <button class="header-refresh-btn" onclick={loadProfileFiles} disabled={filesLoading} id="shell-reload-files"><RefreshCw size={14} class={filesLoading ? 'animate-spin-slow' : ''} /> Refresh</button>
        <Button variant="primary" onclick={() => (showNewFileForm = !showNewFileForm)} id="shell-new-profile-d">
          <Plus size={14} /> New File
        </Button>
      {:else if activeTab === 'preview'}
        <div class="preview-filter-group">
          {#if liveEnv.length > 0}
            <SearchBar
              bind:value={filterLive}
              placeholder="Filter variables…"
              style="width: 220px; flex: 0 1 220px; min-width: 160px; margin: 0"
            />
            <div class="toggle-label-row">
              <Toggle
                checked={showOnlyUnsynced}
                onToggle={(value) => (showOnlyUnsynced = value)}
                aria-label="Show only out-of-sync variables"
              />
              <span>Show out-of-sync only</span>
            </div>
            <span class="preview-count">{filteredLiveEnv.length} / {liveEnv.length} vars</span>
          {/if}
        </div>
        <div class="preview-source-actions">
          <span class="text-muted text-xs">Source:</span>
          <Select bind:value={selectedSourceFile} size="sm" style="width: 150px;">
            <option value="">Select file…</option>
            {#each profileFiles as f}
              <option value={f.path}>{f.display_name}</option>
            {/each}
          </Select>
          <Button variant="outline" size="sm" disabled={!selectedSourceFile} onclick={() => { const f = profileFiles.find(pf => pf.path === selectedSourceFile); if(f) sourceFile(f); }}>
            Source
          </Button>
          <Button variant="primary" size="sm" onclick={loadLiveEnv} disabled={previewLoading} id="shell-load-env">
            {#if previewLoading}<div class="spinner-sm"></div>{:else}<RefreshCw size={13} />{/if}
            Preview env
          </Button>
        </div>
      {/if}
    </div>
  </div>

  <div class="tab-content">

    <!-- ══ VARIABLES ══════════════════════════════════════════════════════ -->
    {#if activeTab === 'variables'}
<ShellVariablesTab
bind:addVarForm
bind:showAddVarDrawer
{confirmDeleteVar}
{conflictMap}
bind:editingVar
{filteredGroups}
{isGroupExpanded}
{liveValuesMap}
{profileFiles}
{saveEditVar}
{saveVar}
{savingVar}
{showLiveValues}
{startAddVar}
{startEditVar}
{toggleGroup}
{varsLoading}
/>{:else if activeTab === 'path'}
<ShellPathTab
{addPathEntry}
bind:addPathForm
bind:showAddPathDrawer
{confirmRemovePath}
{pathEntries}
{pathLoading}
{profileFiles}
{shortPath}
/>{:else if activeTab === 'files'}
<ShellProfileFilesTab
bind:backupSearch
{backups}
{backupsLoading}
{confirmRestoreBackup}
{createProfileDFile}
bind:fileContent
{fileEditorLoading}
{fileSaving}
{filesLoading}
{filteredBackups}
{filteredProfileFiles}
{hasFileChanges}
{loadBackups}
bind:newProfileDName
{openBackupsVault}
bind:profileFileSearch
{saveFile}
{selectFile}
{selectedFile}
bind:showBackupsDrawer
bind:showBackupsFor
bind:showNewFileForm
bind:wordWrap
/>{:else if activeTab === 'preview'}
<ShellPreviewTab
{filteredLiveEnv}
{liveEnv}
{loadLiveEnv}
{previewLoading}
{shortPath}
/>
    {/if}

  </div><!-- end tab-content -->
</div>

<style>
:global(.tab-btn) {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 10px 16px;
    border: none;
    border-bottom: 2px solid transparent;
    background: transparent;
    color: var(--color-text-secondary);
    font-size: 13px;
    font-weight: 500;
    font-family: var(--font-sans);
    cursor: pointer;
    transition: all 0.2s ease;
    white-space: nowrap;
    margin-bottom: -1px;
  }
:global(.tab-btn:hover) { color: var(--color-text-primary); }
:global(.tab-btn.active) { color: var(--color-accent-soft); border-bottom-color: var(--color-accent); }
.tab-content { flex: 1; display: flex; flex-direction: column; overflow: hidden; min-height: 0; }
.tab-actions.preview-actions { justify-content: space-between; flex-wrap: wrap; row-gap: 8px; }
.preview-filter-group {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
    min-width: 0;
  }
.preview-source-actions {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-left: auto;
    flex-shrink: 0;
  }
.toggle-label-row {
    display: flex; align-items: center; gap: 8px;
    padding: 6px 11px;
    border-radius: 8px;
    background: var(--color-bg-raised);
    font-size: 11.5px; color: var(--color-text-secondary);
    white-space: nowrap;
  }
.preview-count {
    padding: 6px 11px;
    border-radius: 8px;
    background: var(--color-bg-raised);
    font-family: var(--font-mono);
    font-size: 10.5px; color: var(--color-text-muted);
    white-space: nowrap;
  }
.spinner-sm {
    width: 13px; height: 13px;
    border: 2px solid rgba(255,255,255,0.1);
    border-top-color: var(--color-accent);
    border-radius: 50%;
    animation: spin 0.8s linear infinite;
  }
:global(.group-add-btn) { flex-shrink: 0; padding: 4px 8px; }
:global(.ml-auto) { margin-left: auto; }
:global(.out-of-sync) { background: rgba(245,158,11,0.05); }
:global(.icon-ok) { color: var(--color-success); flex-shrink: 0; }
.var-summary {
    display: inline-flex;
    align-items: center;
    height: 30px;
    padding: 0 3px;
    border-radius: 8px;
    background: var(--color-bg-raised);
    border: 1px solid var(--color-border-subtle);
    flex-shrink: 0;
  }
.summary-stat {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 0 8px;
    height: 26px;
    border: none;
    border-radius: 6px;
    background: transparent;
    font-family: var(--font-sans);
    font-size: 11px;
    color: var(--color-text-muted);
    white-space: nowrap;
    cursor: pointer;
    transition: background 0.15s ease, color 0.15s ease;
  }
.summary-stat:hover { background: var(--color-bg-hover); color: var(--color-text-primary); }
.summary-stat:focus-visible { outline: 2px solid var(--color-accent); outline-offset: 1px; }
.summary-stat.active { background: color-mix(in srgb, var(--color-accent) 12%, transparent); color: var(--color-accent); }
.summary-stat.active :global(svg), .summary-stat.active strong { color: var(--color-accent); }
.summary-stat :global(svg) { color: var(--color-text-muted); }
.summary-stat strong {
    font-family: var(--font-mono);
    font-size: 12px;
    color: var(--color-text-primary);
  }
.summary-stat.warn { color: var(--color-warning); }
.summary-stat.warn :global(svg) { color: var(--color-warning); }
.summary-stat.warn strong { color: var(--color-warning); }
.summary-stat.warn.active { background: color-mix(in srgb, var(--color-warning) 12%, transparent); color: var(--color-warning); }
.summary-divider {
    width: 1px;
    height: 14px;
    background: var(--color-border);
  }
.ai-card {
    display: flex; flex-direction: column; gap: 10px;
    padding: 12px 14px;
    background: var(--color-bg-card);
    border: 1px solid var(--color-border);
    border-radius: 12px;
    flex-shrink: 0;
  }
.ai-head {
    display: flex; align-items: center; justify-content: space-between; gap: 10px;
  }
.ai-title {
    display: flex; align-items: center; gap: 8px;
    font-size: 12.5px; font-weight: 650; color: var(--color-text-primary);
    min-width: 0;
  }
.ai-title :global(svg) { color: var(--color-accent); }
.ai-close {
    display: grid; place-items: center;
    width: 24px; height: 24px;
    border: none; border-radius: 6px;
    background: transparent; color: var(--color-text-muted);
    cursor: pointer;
  }
.ai-close:hover { background: var(--color-bg-hover); color: var(--color-text-primary); }
.ai-row { display: flex; align-items: center; gap: 8px; }
.ai-input { flex: 1; min-width: 0; height: 34px; font-size: 12px; }
.ai-result {
    display: flex; flex-direction: column; gap: 8px;
    padding: 10px 12px;
    border: 1px solid var(--color-border-subtle);
    border-radius: 9px;
    background: var(--color-bg-input);
  }
.ai-result-head {
    display: flex; align-items: center; justify-content: space-between; gap: 10px;
    font-size: 10.5px; font-weight: 600;
    letter-spacing: 0.04em; text-transform: uppercase;
    color: var(--color-text-muted);
  }
.ai-command {
    display: flex; align-items: center; justify-content: space-between; gap: 10px;
    font-family: var(--font-mono); font-size: 12px;
    color: var(--color-accent);
    overflow-wrap: anywhere;
  }
.ai-command code { overflow-wrap: anywhere; }
.ai-explain {
    margin: 0;
    font-size: 11.5px; line-height: 1.45;
    color: var(--color-text-secondary);
  }
</style>
