<script lang="ts">
  import SearchBar from '../../components/ui/SearchBar.svelte';
  import Select from '../../components/ui/Select.svelte';
  import TabGroup from '../../components/ui/TabGroup.svelte';
  import { tableFeatures } from '../../actions/tableFeatures';
  import Button from '../../components/ui/Button.svelte';
  import Input from '../../components/ui/Input.svelte';
  import Badge from '../../components/ui/Badge.svelte';
  import Toggle from '../../components/ui/Toggle.svelte';
  import SideDrawer from '../../components/SideDrawer.svelte';
  import EmptyState from '../../components/ui/EmptyState.svelte';

  import { invoke } from '@tauri-apps/api/core';
  import { Terminal, Variable, FolderOpen, Eye, RefreshCw, Plus, Trash2, Sparkles, Copy, Check, X, Pencil } from '@lucide/svelte';
  import { Save, AlertTriangle, CheckCircle2, XCircle, ChevronDown, ChevronRight } from '@lucide/svelte';
  import { FileCode, ArchiveRestore, Folder } from '@lucide/svelte';
  import { uiStore } from '../../stores/ui.svelte.ts';
  import { statusStore } from '../../stores/status.svelte.ts';
  import { aiStore } from '../../stores/aiStore.svelte.ts';
  import { redactSensitiveData } from '../../utils/aiRedaction';
  import PageHeader from '../../components/PageHeader.svelte';

  let { addVarForm = $bindable(), showAddVarDrawer = $bindable(), confirmDeleteVar, conflictMap, editingVar = $bindable(), filteredGroups, isGroupExpanded, liveValuesMap, profileFiles, saveEditVar, saveVar, savingVar, showLiveValues, startAddVar, startEditVar, toggleGroup, varsLoading }: any = $props();

  function closeAddVar() {
    showAddVarDrawer = false;
    addVarForm = null;
  }

  $effect(() => {
    if (!showAddVarDrawer && addVarForm) addVarForm = null;
  });
</script>

      <div class="tab-section" style="padding: 0; display: flex; flex-direction: column; flex: 1; min-height: 0;">
        {#if addVarForm}
          <SideDrawer
            bind:isOpen={showAddVarDrawer}
            title="Add exported variable"
            subtitle="Append an export line to a shell profile file"
            width="500px"
          >
            <div class="add-var-drawer">
              <div class="drawer-field">
                <label class="field-label" for="shell-new-var-name">Variable name</label>
                <input
                  type="text"
                  bind:value={addVarForm.name}
                  placeholder="e.g. JAVA_HOME"
                  class="mono-input"
                  id="shell-new-var-name"
                  autocomplete="off"
                  spellcheck="false"
                />
                <span class="field-hint">Letters, numbers, and underscores; cannot start with a digit.</span>
              </div>

              <div class="drawer-field">
                <label class="field-label" for="shell-new-var-value">Value</label>
                <input
                  type="text"
                  bind:value={addVarForm.value}
                  placeholder="e.g. /usr/lib/jvm/java-21"
                  class="mono-input"
                  id="shell-new-var-value"
                  autocomplete="off"
                  spellcheck="false"
                />
              </div>

              <div class="drawer-field">
                <label class="field-label" for="shell-new-var-target">Target profile file</label>
                <Select bind:value={addVarForm.targetFile} id="shell-new-var-target">
                  {#each profileFiles as f}
                    <option value={f.path}>{f.display_name}</option>
                  {/each}
                </Select>
                <span class="field-hint">The export line will be appended to this file.</span>
              </div>

              {#if addVarForm.name || addVarForm.value}
                <div class="preview-line">
                  Preview: <code>export {addVarForm.name || 'NAME'}="{addVarForm.value}"</code>
                </div>
              {/if}

              <div class="drawer-actions">
                <Button variant="ghost" onclick={closeAddVar}>Cancel</Button>
                <Button
                  variant="primary"
                  onclick={saveVar}
                  disabled={savingVar || !addVarForm.name.trim() || !addVarForm.targetFile}
                  id="shell-save-new-var"
                >
                  {#if savingVar}<div class="spinner-sm"></div>{:else}<Save size={14} />{/if}
                  Save variable
                </Button>
              </div>
            </div>
          </SideDrawer>
        {/if}

        {#if varsLoading}
          <div class="center-state"><div class="spinner"></div> Loading...</div>
        {:else if filteredGroups.length === 0}
          <div class="empty-state">No exported variables found in profile files</div>
        {:else}
          <div class="shell-groups-list module-content-scroll" style="flex: 1; min-height: 0; border: none; border-radius: 0; padding-bottom: 24px;">
            {#each filteredGroups as group}
              <div class="shell-group-card">
                <div
                  class="sg-header"
                  role="button"
                  tabindex="0"
                  aria-expanded={isGroupExpanded(group.source_path)}
                  aria-controls={`sg-body-${group.source_path}`}
                  onclick={() => toggleGroup(group.source_path)}
                  onkeydown={(e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); toggleGroup(group.source_path); } }}
                  id={`shell-group-${group.source_path}`}
                >
                  <span class="sg-chevron" class:expanded={isGroupExpanded(group.source_path)}>
                    {#if isGroupExpanded(group.source_path)}<ChevronDown size={16} />{:else}<ChevronRight size={16} />{/if}
                  </span>
                  <span class="sg-icon-chip" class:system={group.is_system}>
                    <FileCode size={13} />
                  </span>
                  <span class="sg-name">{group.display_name}</span>
                  <div class="sg-badges">
                    {#if group.is_system}
                      <span class="user-badge system-badge">system</span>
                    {:else}
                      <span class="user-badge">user</span>
                    {/if}
                    <span class="var-count">{group.vars.length} var{group.vars.length !== 1 ? 's' : ''}</span>
                  </div>
                </div>

                {#if isGroupExpanded(group.source_path)}
                  <div class="sg-content" id={`sg-body-${group.source_path}`}>
                    <div class="sg-table-header">
                      <div class="col-name">NAME</div>
                      <div class="col-value">DEFINED VALUE</div>
                      {#if showLiveValues}<div class="col-value">LIVE VALUE</div>{/if}
                      <div class="col-actions">ACTIONS</div>
                    </div>
                    
                    {#each group.vars as v}
                      {@const conflicts = conflictMap.get(v.name) ?? []}
                      {@const liveVal = liveValuesMap.get(v.name)}
                      {@const outOfSync = showLiveValues && liveVal !== undefined && liveVal !== v.value}
                      
                      <div class="sg-row">
                        <div class="col-name">
                          <div class="name-line">
                            {#if editingVar?.v === v}
                              <input class="sg-input" bind:value={editingVar.newName} aria-label="Variable name" />
                            {:else}
                              <span class="var-name-text">{v.name}</span>
                              {#if conflicts.length > 1}
                                <Badge variant="warning" title={`Defined in ${conflicts.length} files: ${conflicts.join(', ')}`}>
                                  ×{conflicts.length}
                                </Badge>
                              {/if}
                            {/if}
                          </div>
                          <span class="var-source" title={`${group.source_path}:${v.line_number}`}>
                            {group.display_name}:{v.line_number}
                          </span>
                        </div>
                        <div class="col-value">
                          {#if editingVar?.v === v}
                            <input class="sg-input" bind:value={editingVar.newValue} />
                          {:else}
                            <input class="sg-input" value={v.value || ''} readonly />
                          {/if}
                        </div>
                        {#if showLiveValues}
                          <div class="col-value">
                            {#if liveVal !== undefined}
                              <input class="sg-input" value={liveVal || ''} readonly style="color: {outOfSync ? 'var(--color-warning)' : 'var(--color-success)'}" />
                            {:else}
                              <span class="text-muted">—</span>
                            {/if}
                          </div>
                        {/if}
                        <div class="col-actions">
                          {#if editingVar?.v === v}
                            <Button variant="ghost" size="sm" class="row-action" aria-label="Save change" title="Save change" disabled={savingVar} onclick={saveEditVar}>
                              {#if savingVar}<div class="spinner-sm"></div>{:else}<Save size={14} />{/if}
                            </Button>
                            <Button variant="ghost" size="sm" class="row-action" aria-label="Cancel edit" title="Cancel" onclick={() => (editingVar = null)}>
                              <XCircle size={14} />
                            </Button>
                          {:else}
                            <Button variant="ghost" size="sm" class="row-action" aria-label={`Edit ${v.name}`} title="Edit variable" onclick={() => startEditVar(v)}>
                              <Pencil size={14} />
                            </Button>
                            <Button variant="ghost" size="sm" class="row-action danger" aria-label={`Delete ${v.name}`} title="Delete variable" onclick={() => confirmDeleteVar(v)}>
                              <Trash2 size={14} />
                            </Button>
                          {/if}
                        </div>
                      </div>
                    {/each}

                    <div class="sg-add-row" role="button" tabindex="0" onclick={() => startAddVar(group.source_path)} onkeydown={(e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); startAddVar(group.source_path); } }}>
                      <Plus size={14} /> Add another variable to {group.display_name}
                    </div>
                  </div>
                {/if}
              </div>
            {/each}
          </div>
        {/if}
      </div>
    <!-- ══ PATH MANAGER ════════════════════════════════════════════════════ -->
    

<style>

.tab-section { padding: 16px; display: flex; flex-direction: column; gap: 12px; flex: 1; min-height: 0; }
.spinner {
    width: 22px; height: 22px;
    border: 2px solid rgba(255,255,255,0.1);
    border-top-color: var(--color-accent);
    border-radius: 50%;
    animation: spin 0.8s linear infinite;
  }
.spinner-sm {
    width: 13px; height: 13px;
    border: 2px solid rgba(255,255,255,0.1);
    border-top-color: var(--color-accent);
    border-radius: 50%;
    animation: spin 0.8s linear infinite;
    flex-shrink: 0;
  }
.center-state {
    display: flex; align-items: center; justify-content: center;
    gap: 10px; padding: 48px; color: var(--color-text-muted);
  }
.empty-state {
    padding: 40px; text-align: center; color: var(--color-text-muted);
    display: flex; flex-direction: column; align-items: center; gap: 12px;
    font-size: 13px;
  }
.text-muted { color: var(--color-text-muted) !important; }
.add-var-drawer {
    display: flex;
    flex-direction: column;
    gap: 16px;
    padding: 2px 0;
  }
.drawer-field {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
.field-label {
    font-size: 11.5px;
    font-weight: 600;
    color: var(--color-text-secondary);
  }
.field-hint {
    font-size: 10.5px;
    color: var(--color-text-muted);
    line-height: 1.4;
  }
.mono-input { font-family: var(--font-mono); font-size: 12.5px; }
.preview-line {
    padding: 9px 12px;
    background: var(--color-bg-raised);
    border: 1px solid var(--color-border);
    border-radius: 8px;
    font-size: 11.5px;
    color: var(--color-text-muted);
    word-break: break-all;
  }
.preview-line code { color: var(--color-accent); font-family: var(--font-mono); }
.drawer-actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    padding-top: 12px;
    border-top: 1px solid var(--color-border);
    margin-top: 2px;
  }
.shell-groups-list {
    display: flex;
    flex-direction: column;
    gap: 16px;
    padding-bottom: 24px;
  }
.shell-group-card {
    background: var(--color-bg-card);
    border: 1px solid var(--color-border);
    border-radius: 12px;
    overflow: hidden;
    flex-shrink: 0;
    box-shadow: 0 1px 3px rgba(0, 0, 0, 0.05);
  }
.sg-header {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 16px;
    cursor: pointer;
    background: var(--color-bg-raised);
    border-bottom: 1px solid var(--color-border);
    transition: background 0.2s;
  }
.sg-header[aria-expanded="false"] {
    border-bottom: none;
  }
.sg-header:hover {
    background: var(--color-bg-hover);
  }
.sg-header:focus-visible {
    outline: 2px solid var(--color-accent);
    outline-offset: -2px;
  }
.sg-chevron {
    display: grid;
    place-items: center;
    color: var(--color-text-muted);
    transition: color 0.15s;
    flex-shrink: 0;
  }
.sg-chevron.expanded {
    color: var(--color-accent);
  }
.sg-icon-chip {
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    border-radius: 6px;
    background: var(--color-module-icon-bg);
    border: 1px solid var(--color-module-icon-border);
    color: var(--color-accent);
    flex-shrink: 0;
  }
.sg-icon-chip.system {
    background: var(--color-warning-muted);
    border-color: rgba(245, 158, 11, 0.25);
    color: var(--color-warning);
  }
.sg-name {
    font-family: var(--font-mono);
    font-weight: 700;
    font-size: 14px;
    color: var(--color-text-primary);
  }
.sg-badges {
    margin-left: auto;
    display: flex;
    align-items: center;
    gap: 12px;
  }
.user-badge {
    background: var(--color-bg-base);
    border: 1px solid var(--color-border);
    color: var(--color-text-secondary);
    padding: 4px 12px;
    border-radius: 12px;
    font-size: 11px;
    font-weight: 600;
  }
.var-count {
    font-size: 12px;
    color: var(--color-text-muted);
  }
.sg-table-header {
    display: flex;
    padding: 10px 20px;
    background: var(--color-bg-base);
    border-bottom: 1px solid var(--color-border);
    font-size: 11px;
    font-weight: 600;
    color: var(--color-text-muted);
    letter-spacing: 0.05em;
  }
.sg-row {
    display: flex;
    align-items: center;
    padding: 10px 20px;
    border-bottom: 1px solid var(--color-border);
  }
.sg-row:last-child {
    border-bottom: none;
  }
.col-name { width: 250px; min-width: 0; flex-shrink: 0; font-family: var(--font-mono); font-weight: 600; color: var(--color-text-primary); font-size: 13px; }
.name-line { display: flex; align-items: center; gap: 6px; min-width: 0; }
.var-name-text { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.var-source { display: block; margin-top: 1px; font-family: var(--font-mono); font-size: 10px; font-weight: 500; color: var(--color-text-muted); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.col-value { flex: 1; padding-right: 20px; min-width: 0; }
.col-actions { width: 84px; flex-shrink: 0; display: flex; justify-content: flex-end; gap: 4px; }
.col-actions :global(.row-action) { width: 30px; height: 30px; min-width: 30px; padding: 0; background: var(--color-bg-raised); border: 1px solid var(--color-border-subtle); color: var(--color-text-secondary); }
.col-actions :global(.row-action:hover:not(:disabled)) { background: var(--color-bg-hover); border-color: var(--color-border); color: var(--color-text-primary); }
.col-actions :global(.row-action.danger:hover:not(:disabled)) { background: var(--color-error-muted); color: var(--color-error); }
.sg-input {
    width: 100%;
    background: var(--color-bg-base);
    border: 1px solid var(--color-border);
    border-radius: 6px;
    padding: 8px 12px;
    color: var(--color-text-primary);
    font-family: var(--font-mono);
    font-size: 13px;
    outline: none;
    transition: all 0.2s;
  }
.sg-input:focus, .sg-input:not([readonly]) {
    border-color: var(--color-accent);
    color: var(--color-text-primary);
    background: var(--color-bg-surface);
  }
.sg-add-row {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 8px;
    padding: 14px 20px;
    color: var(--color-text-secondary);
    font-size: 13px;
    font-weight: 600;
    cursor: pointer;
    transition: color 0.2s;
  }
.sg-add-row:hover {
    color: var(--color-accent);
  }
.user-badge.system-badge {
    background: var(--color-warning-muted);
    border-color: color-mix(in srgb, var(--color-warning) 30%, transparent);
    color: var(--color-warning);
  }
</style>
