<script lang="ts">
  import SearchBar from '../../components/ui/SearchBar.svelte';
  import FilterChips from '../../components/ui/FilterChips.svelte';
  import Select from '../../components/ui/Select.svelte';
  import TabGroup from '../../components/ui/TabGroup.svelte';
  import { untrack } from 'svelte';
  import { tableFeatures } from '../../actions/tableFeatures';
  import Button from '../../components/ui/Button.svelte';
  import Input from '../../components/ui/Input.svelte';
  import Card from '../../components/ui/Card.svelte';
  import Badge from '../../components/ui/Badge.svelte';
  import Table from '../../components/ui/Table.svelte';
  import Toggle from '../../components/ui/Toggle.svelte';
  import DatePicker from '../../components/ui/DatePicker.svelte';
  import ContextMenu from '../../components/ui/ContextMenu.svelte';
  import EmptyState from '../../components/ui/EmptyState.svelte';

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
  import { uiStore } from '../../stores/ui.svelte.ts';
  import { statusStore } from '../../stores/status.svelte.ts';
  import { aiStore } from '../../stores/aiStore.svelte.ts';
  import PageHeader from '../../components/PageHeader.svelte';
  import SideDrawer from '../../components/SideDrawer.svelte';
  import KebabMenu from '../../components/KebabMenu.svelte';
  import ConfigDiffModal from '../../components/ConfigDiffModal.svelte';
  import { portal } from '../../actions/portal.ts';

  

  let { configSaving, configs, editorContent = $bindable(), editorLoading, getDiff, hasChanges, saveConfig, selectConfig, selectedConfig, showDiff = $bindable(), sites, wordWrap = $bindable() }: any = $props();
</script>

        <div class="editor-layout">
          <!-- File List -->
          <div class="editor-sidebar">


            {#if editorLoading && configs.length === 0}
              <div class="center-state"><div class="spinner-sm"></div></div>
            {:else}
              {#each ['nginx', 'conf.d', 'sites-available'] as src}
                {@const group = configs.filter((c: any) => c.source === src)}
                {#if group.length > 0}
                  <div class="file-group-label">{src}</div>
                  {#each group as cfg}
                    <button
                      class="file-item"
                      class:selected={selectedConfig?.path === cfg.path}
                      onclick={() => selectConfig(cfg)}
                      id={`nginx-cfg-${cfg.path}`}
                    >
                      <FileCode size={12} />
                      <span>{cfg.name}</span>
                    </button>
                  {/each}
                {/if}
              {/each}
            {/if}


          </div>

          <!-- Editor Panel -->
          <div class="editor-main">
            {#if selectedConfig}
              <div class="editor-toolbar">
                <span class="editor-filename"><FileCode size={14} />{selectedConfig.name}</span>
                <div class="editor-tools">
                  <Button variant="ghost" class=" btn-sm" onclick={() => (wordWrap = !wordWrap)} id="nginx-word-wrap">
                    {wordWrap ? 'Wrap: On' : 'Wrap: Off'}
                  </Button>
                  {#if hasChanges()}
                    <Button variant="ghost" class=" btn-sm" onclick={() => (showDiff = !showDiff)} id="nginx-show-diff">
                      {showDiff ? 'Hide Diff' : 'Show Diff'}
                    </Button>
                  {/if}
                  <Button
                    variant="primary" class=" btn-sm"
                    onclick={saveConfig}
                    disabled={configSaving || !hasChanges()}
                    id="nginx-save-config"
                  >
                    {#if configSaving}<div class="spinner-sm"></div>{:else}<Save size={12} />{/if}
                    Save
                  </Button>
                </div>
              </div>

              {#if hasChanges()}
                <div class="unsaved-warning">
                  <AlertTriangle size={13} /> Unsaved changes — will run nginx -t before writing
                </div>
              {/if}

              {#if showDiff}
                <div class="diff-view">
                  {#each getDiff() as line}
                    <div class="diff-line diff-{line.type}">
                      <span class="diff-marker">{line.type === 'add' ? '+' : line.type === 'remove' ? '-' : ' '}</span>
                      <span class="diff-text">{line.text}</span>
                    </div>
                  {/each}
                </div>
              {:else}
                <textarea
                  class="code-editor"
                  class:wrap={wordWrap}
                  bind:value={editorContent}
                  spellcheck={false}
                  id="nginx-editor-textarea"
                ></textarea>
              {/if}
            {:else}
              <div class="editor-empty">
                <FileCode size={40} />
                <p>Select a config file to edit</p>
              </div>
            {/if}
          </div>

        </div>

      <!-- ══ WWW FILES ══════════════════════════════════════════════════════ -->

<style>
.spinner-sm {
    width: 14px; height: 14px;
    border: 2px solid var(--color-border);
    border-top-color: var(--color-accent);
    border-radius: 50%;
    animation: spin 0.8s linear infinite;
    flex-shrink: 0;
  }
.center-state {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 12px;
    padding: 48px;
    color: var(--color-text-muted);
  }
.editor-layout {
    display: flex;
    flex: 1;
    height: 100%;
    overflow: hidden;
  }
.editor-sidebar {
    width: 220px;
    min-width: 220px;
    border-right: 1px solid var(--color-border);
    display: flex;
    flex-direction: column;
    overflow-y: auto;
    padding: 8px 0;
    gap: 2px;
  }
.file-group-label {
    padding: 4px 12px;
    font-size: 10px;
    font-weight: 700;
    text-transform: uppercase;
    color: var(--color-text-muted);
    letter-spacing: 0.08em;
    margin-top: 6px;
  }
.file-item {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 7px 12px;
    border: none;
    background: transparent;
    color: var(--color-text-secondary);
    font-size: 12px;
    font-family: var(--font-mono);
    cursor: pointer;
    text-align: left;
    transition: background 0.15s, color 0.15s;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
.file-item:hover { background: var(--color-bg-hover); color: var(--color-text-primary); }
.file-item.selected { background: var(--color-active-bg); color: var(--color-accent-soft); }
.editor-main {
    flex: 1;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    min-width: 0;
  }
.editor-toolbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 10px 16px;
    border-bottom: 1px solid var(--color-border);
    flex-shrink: 0;
    gap: 12px;
  }
.editor-tools { display: flex; gap: 8px; align-items: center; }
.editor-filename {
    display: flex;
    align-items: center;
    gap: 6px;
    font-family: var(--font-mono);
    font-size: 13px;
    color: var(--color-text-primary);
    font-weight: 600;
  }
.unsaved-warning {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 6px 16px;
    background: var(--color-warning-muted);
    color: var(--color-warning);
    font-size: 12px;
    border-bottom: 1px solid rgba(245,158,11,0.2);
  }
.code-editor {
    flex: 1;
    resize: none;
    border: none;
    outline: none;
    background: rgba(0,0,0,0.25);
    color: var(--color-text-primary);
    font-family: var(--font-mono);
    font-size: 13px;
    line-height: 1.6;
    padding: 16px;
    overflow-y: auto;
  }
.code-editor.wrap { white-space: pre-wrap; word-break: break-all; }
.editor-empty {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 12px;
    color: var(--color-text-muted);
  }
.diff-view {
    flex: 1;
    overflow-y: auto;
    font-family: var(--font-mono);
    font-size: 12px;
    background: rgba(0,0,0,0.2);
    padding: 12px 0;
  }
.diff-line { display: flex; gap: 12px; padding: 1px 16px; }
.diff-line:global(.diff-add) { background: rgba(16,185,129,0.1); color: var(--color-success); }
.diff-line:global(.diff-remove) { background: rgba(244,63,94,0.1); color: var(--color-error); }
.diff-line:global(.diff-same) { color: var(--color-text-muted); }
.diff-marker { width: 14px; flex-shrink: 0; font-weight: 700; }
.diff-text { white-space: pre-wrap; word-break: break-all; }
@keyframes pulse {0%, 100% { opacity: 1; transform: scale(1); }50% { opacity: 0.5; transform: scale(0.9); }
}
</style>
