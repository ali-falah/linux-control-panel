<script lang="ts">
  import { onMount, tick } from 'svelte';
  import Button from '../components/ui/Button.svelte';
  import Badge from '../components/ui/Badge.svelte';
  import EmptyState from '../components/ui/EmptyState.svelte';
  import KpiCard from '../components/ui/KpiCard.svelte';
  import SearchBar from '../components/ui/SearchBar.svelte';

  import { invoke } from '@tauri-apps/api/core';
  import { open } from '@tauri-apps/plugin-dialog';
  import {
    FileText, Variable, Plus, Trash2, RefreshCw, Save, FolderOpen,
    AlertTriangle, Info, ShieldCheck, Layers
  } from '@lucide/svelte';
  import { uiStore } from '../stores/ui.svelte.ts';
  import { statusStore } from '../stores/status.svelte.ts';
  import PageHeader from '../components/PageHeader.svelte';
  import ConfigDiffModal from '../components/ConfigDiffModal.svelte';
  import EnvEditor from './env-manager/EnvEditor.svelte';

  type LineKind = 'entry' | 'comment' | 'blank' | 'raw';

  interface EnvLine {
    kind: LineKind;
    text: string;
    key: string;
    value: string;
  }

  interface EnvFile {
    path: string;
    lines: EnvLine[];
  }

  let lines = $state<EnvLine[]>([]);
  let originalLines = $state<EnvLine[]>([]);
  let filePath = $state('/etc/environment');
  let loading = $state(true);
  let loaded = $state(false);
  let loadError = $state('');
  let saving = $state(false);
  let showDiffModal = $state(false);
  let filterQuery = $state('');

  // ── Document model ────────────────────────────────────────────────────
  const KEY_PATTERN = /^[A-Za-z_][A-Za-z0-9_]*$/;

  function escapeValue(value: string): string {
    return value.replace(/\\/g, '\\\\').replace(/"/g, '\\"');
  }

  /** Same shape the backend writes, so the preview is the real file text. */
  function serializeDocument(list: EnvLine[]): string {
    if (list.length === 0) return '';
    return list
      .map((line) => (line.kind === 'entry' ? `${line.key}="${escapeValue(line.value)}"` : line.text))
      .join('\n') + '\n';
  }

  const entryRows = $derived(
    lines
      .map((line, index) => ({ line, index }))
      .filter((row) => row.line.kind === 'entry')
  );

  const preservedLines = $derived(
    lines.filter((line) => line.kind === 'comment' || line.kind === 'raw')
  );

  const visibleRows = $derived.by(() => {
    const query = filterQuery.trim().toLowerCase();
    if (!query) return entryRows;
    return entryRows.filter(
      (row) =>
        row.line.key.toLowerCase().includes(query) ||
        row.line.value.toLowerCase().includes(query)
    );
  });

  const keyCounts = $derived.by(() => {
    const counts = new Map<string, number>();
    for (const row of entryRows) {
      const key = row.line.key.trim();
      if (key) counts.set(key, (counts.get(key) ?? 0) + 1);
    }
    return counts;
  });

  const duplicateKeys = $derived(
    entryRows.filter((row) => (keyCounts.get(row.line.key.trim()) ?? 0) > 1)
  );

  const invalidRows = $derived(
    entryRows.filter((row) => !KEY_PATTERN.test(row.line.key.trim()))
  );

  const hasChanges = $derived(
    serializeDocument(lines) !== serializeDocument(originalLines)
  );

  const statusValue = $derived(
    invalidRows.length > 0 || duplicateKeys.length > 0
      ? 'Invalid'
      : hasChanges
        ? 'Unsaved'
        : 'Saved'
  );

  const canSave = $derived(
    hasChanges && invalidRows.length === 0 && duplicateKeys.length === 0
  );

  // ── Data ──────────────────────────────────────────────────────────────
  function copyLines(source: EnvLine[]): EnvLine[] {
    return source.map((line) => ({
      kind: line.kind,
      text: line.text,
      key: line.key,
      value: line.value
    }));
  }

  async function loadFile() {
    loading = true;
    statusStore.setBusy('Reading /etc/environment…');
    try {
      const file = await invoke<EnvFile>('read_env_file');
      filePath = file.path || '/etc/environment';
      lines = file.lines;
      originalLines = copyLines(file.lines);
      loadError = '';
      statusStore.setLastCommand('cat /etc/environment', 0, true);
    } catch (error) {
      loadError = String(error);
      uiStore.addToast(`Could not read /etc/environment: ${error}`, 'error');
      statusStore.setLastCommand('cat /etc/environment', 1, false);
    } finally {
      loading = false;
      loaded = true;
      statusStore.clearBusy();
    }
  }

  function requestReload() {
    if (!hasChanges) {
      loadFile();
      return;
    }
    uiStore.confirm(
      'Discard unsaved changes?',
      'You have unsaved changes to /etc/environment. Reloading will discard them.',
      () => loadFile(),
      true
    );
  }

  async function addVar() {
    lines = [...lines, { kind: 'entry', text: '', key: '', value: '' }];
    await tick();
    document.getElementById(`env-key-${lines.length - 1}`)?.focus();
  }

  function removeVar(index: number) {
    lines = lines.filter((_, i) => i !== index);
  }

  async function browseFile(index: number) {
    try {
      const selected = await open({ multiple: false });
      if (selected && typeof selected === 'string') {
        lines[index].value = selected;
      }
    } catch (error) {
      uiStore.addToast(`Could not open the file dialog: ${error}`, 'error');
    }
  }

  function confirmSave() {
    if (!canSave) return;
    showDiffModal = true;
  }

  async function doSave() {
    if (!canSave) return;
    saving = true;
    statusStore.setBusy('Saving /etc/environment…');
    try {
      await invoke('write_env_file', { lines: copyLines(lines) });
      statusStore.setLastCommand('pkexec … write /etc/environment', 0, true);
      uiStore.addToast('/etc/environment saved', 'success');
      showDiffModal = false;
      await loadFile();
    } catch (error) {
      const message = String(error);
      if (message.includes('Admin mode is off')) {
        uiStore.addToast('Turn on Admin mode in the status bar to save system files.', 'warning');
      } else {
        uiStore.addToast(`Could not save /etc/environment: ${message}`, 'error');
      }
      statusStore.setLastCommand('pkexec … write /etc/environment', 1, false);
    } finally {
      saving = false;
      statusStore.clearBusy();
    }
  }

  onMount(() => {
    loadFile();
  });
</script>

<div class="module-page">
  <PageHeader
    title="Environment"
    subtitle="System-wide variables from /etc/environment"
   
  >
    {#if invalidRows.length > 0 || duplicateKeys.length > 0}
      <Badge variant="error">Needs attention</Badge>
    {:else if hasChanges}
      <Badge variant="warning">Unsaved changes</Badge>
    {:else if loaded}
      <Badge variant="muted">Saved</Badge>
    {/if}
    <button class="header-refresh-btn" onclick={requestReload} disabled={loading || saving}>
      <RefreshCw size={14} class={loading ? 'animate-spin-slow' : ''} /> Reload
    </button>
    <Button
      size="sm"
      variant="primary"
      onclick={confirmSave}
      disabled={loading || saving || !canSave}
      title={canSave ? 'Review and save changes' : 'No valid changes to save'}
    >
      <Save size={14} /> Save Changes
    </Button>
  </PageHeader>

<EnvEditor
{KEY_PATTERN}
{addVar}
{browseFile}
{duplicateKeys}
{entryRows}
bind:filterQuery
{invalidRows}
{keyCounts}
{lines}
{loadError}
{loadFile}
{loaded}
{loading}
{preservedLines}
{removeVar}
{statusValue}
{visibleRows}
/>

  <ConfigDiffModal
    bind:show={showDiffModal}
    filePath={filePath}
    title="Review /etc/environment changes"
    oldContent={serializeDocument(originalLines)}
    newContent={serializeDocument(lines)}
    warningMessage="Global environment changes take effect for all users on their next login or reboot."
    isSaving={saving}
    onconfirm={doSave}
    oncancel={() => (showDiffModal = false)}
  />
</div>

<style>

</style>
