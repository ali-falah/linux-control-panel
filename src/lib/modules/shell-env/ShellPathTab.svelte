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

  let { addPathEntry, addPathForm = $bindable(), showAddPathDrawer = $bindable(), confirmRemovePath, pathEntries, pathLoading, profileFiles, shortPath }: any = $props();

  function closeAddPath() {
    showAddPathDrawer = false;
    addPathForm = null;
  }

  $effect(() => {
    if (!showAddPathDrawer && addPathForm) addPathForm = null;
  });
</script>

      <div class="tab-section" style="display:flex; flex-direction:column; flex:1; min-height:0; padding: 0;">

        <div style="display:flex; flex-direction:column; padding: 0; gap: 12px; flex: 1; min-height:0;">
        {#if addPathForm}
          <SideDrawer
            bind:isOpen={showAddPathDrawer}
            title="Add PATH entry"
            subtitle="Append a directory to $PATH in a profile file"
            width="500px"
          >
            <div class="add-path-drawer">
              <div class="drawer-field">
                <label class="field-label" for="shell-path-dir">Directory</label>
                <input
                  type="text"
                  bind:value={addPathForm.directory}
                  placeholder="e.g. /usr/local/go/bin"
                  class="mono-input"
                  id="shell-path-dir"
                  autocomplete="off"
                  spellcheck="false"
                />
                <span class="field-hint">Use an absolute path. Missing directories are highlighted in the table.</span>
              </div>

              <div class="drawer-field">
                <label class="field-label" for="shell-path-target">Append to</label>
                <Select bind:value={addPathForm.profile_path} id="shell-path-target">
                  {#each profileFiles as f}
                    <option value={f.path}>{f.display_name}</option>
                  {/each}
                </Select>
                <span class="field-hint">Adds an <code>export PATH="$PATH:…"</code> line to this profile file.</span>
              </div>

              {#if addPathForm.directory}
                <div class="preview-line">
                  Preview: <code>export PATH="$PATH:{addPathForm.directory}"</code>
                </div>
              {/if}

              <div class="drawer-actions">
                <Button variant="ghost" onclick={closeAddPath}>Cancel</Button>
                <Button
                  variant="primary"
                  onclick={addPathEntry}
                  disabled={!addPathForm.directory.trim() || !addPathForm.profile_path}
                  id="shell-save-path"
                >
                  <Save size={14} /> Save PATH entry
                </Button>
              </div>
            </div>
          </SideDrawer>
        {/if}

        {#if pathLoading}
          <div class="center-state"><div class="spinner"></div></div>
        {:else if pathEntries.length === 0}
          <div class="empty-state">$PATH is empty or could not be parsed</div>
        {:else}
          <div class="table-wrap module-content-scroll" style="margin:0; border:none; border-radius:12px; flex:1; min-height:0; border: 1px solid var(--color-border);">
            <table use:tableFeatures>
              <thead>
                <tr>
                  <th>#</th>
                  <th>Directory</th>
                  <th>Source file</th>
                  <th style="text-align:center">Exists</th>
                  <th style="text-align:right">Actions</th>
                </tr>
              </thead>
              <tbody>
                {#each pathEntries as entry, i}
                  <tr class:path-missing={!entry.exists}>
                    <td class="path-index">{i + 1}</td>
                    <td>
                      <div class="path-dir-row">
                        <Folder size={13} style="flex-shrink:0;color:var(--color-text-muted)" />
                        <code class="path-dir {!entry.exists ? 'text-error' : ''}">{entry.directory}</code>
                        {#if !entry.exists}
                          <AlertTriangle size={12} style="color:var(--color-error);flex-shrink:0" />
                        {/if}
                      </div>
                    </td>
                    <td>
                      {#if entry.source_path}
                        <span class="source-badge">{shortPath(entry.source_path)}</span>
                      {:else}
                        <span class="text-muted">—</span>
                      {/if}
                    </td>
                    <td style="text-align:center">
                      {#if entry.exists}
                        <CheckCircle2 size={14} style="color:var(--color-success)" />
                      {:else}
                        <XCircle size={14} style="color:var(--color-error)" />
                      {/if}
                    </td>
                    <td style="text-align:right">
                      {#if entry.source_path}
                        <Button variant="danger" size="sm" onclick={() => confirmRemovePath(entry)} id={`shell-rm-path-${i}`}>
                          <Trash2 size={11} /> Remove
                        </Button>
                      {:else}
                        <span class="text-muted text-xs">system</span>
                      {/if}
                    </td>
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
          <div class="path-legend">
            <XCircle size={12} style="color:var(--color-error)" /> Red = directory does not exist on disk
          </div>
          {/if}
        </div><!-- module-content-scroll -->
      </div><!-- tab-section -->

    <!-- ══ PROFILE FILES ══════════════════════════════════════════════════ -->
    

<style>

.tab-section { padding: 16px; display: flex; flex-direction: column; gap: 12px; flex: 1; min-height: 0; }
.spinner {
    width: 22px; height: 22px;
    border: 2px solid rgba(255,255,255,0.1);
    border-top-color: var(--color-accent);
    border-radius: 50%;
    animation: spin 0.8s linear infinite;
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
.source-badge {
    display: inline-block;
    font-size: 10px;
    color: var(--color-text-muted);
    font-family: var(--font-mono);
    padding: 1px 5px;
    background: rgba(255,255,255,0.04);
    border-radius: 4px;
    margin-left: 6px;
  }
.text-muted { color: var(--color-text-muted) !important; }
.text-xs { font-size: 11px; }
.add-path-drawer {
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
.field-hint code {
    font-family: var(--font-mono);
    font-size: 10px;
    color: var(--color-text-secondary);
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
.path-index { color: var(--color-text-muted); font-size: 11px; width: 30px; }
.path-dir-row { display: flex; align-items: center; gap: 8px; }
.path-dir { font-family: var(--font-mono); font-size: 12px; color: var(--color-text-primary); }
.path-missing td { opacity: 0.75; }
.path-legend { font-size: 11px; color: var(--color-text-muted); display: flex; align-items: center; gap: 5px; }
</style>
