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

  

  type WwwEntry = any;

  let { confirmDeleteWww, createDir, doRename, expandedPaths, formatSize, handleWwwContextMenu, loadWww, newDirName = $bindable(), newDirParent = $bindable(), renameValue = $bindable(), renamingEntry = $bindable(), selectedWwwEntry, showNewDirForm = $bindable(), uploadFile, viewWwwFile, wwwEntries, wwwFileContent, wwwFileLoading, wwwLoading, wwwWrapLines = $bindable() }: any = $props();
</script>

{#snippet wwwTreeNode(entry: WwwEntry, depth: number)}
  <div class="tree-node" style="padding-left: {depth * 14 + 6}px">
    <button
      class="tree-item {selectedWwwEntry?.path === entry.path ? 'tree-selected' : ''}"
      onclick={() => viewWwwFile(entry)}
      oncontextmenu={(e) => handleWwwContextMenu(e, entry)}
      id={`nginx-www-${entry.path}`}
      title="Click to view • Right-click for options"
    >
      {#if entry.is_dir}
        <span class="tree-arrow">
          {#if expandedPaths.has(entry.path)}<ChevronDown size={12} />{:else}<ChevronRight size={12} />{/if}
        </span>
        <FolderOpen size={14} class="tree-icon folder" />
      {:else}
        <span class="tree-arrow-spacer"></span>
        <FileText size={14} class="tree-icon file" />
      {/if}

      {#if renamingEntry?.path === entry.path}
        <!-- svelte-ignore a11y_autofocus -->
        <input
          class="rename-input"
          bind:value={renameValue}
          onkeydown={(e) => { if (e.key === 'Enter') doRename(); if (e.key === 'Escape') renamingEntry = null; }}
          onclick={(e) => e.stopPropagation()}
          id={`nginx-rename-${entry.path}`}
          autofocus
        />
      {:else}
        <span class="tree-name">{entry.name}</span>
      {/if}

      {#if !entry.is_dir}
        <span class="tree-size">{formatSize(entry.size)}</span>
      {/if}
    </button>
  </div>
  {#if entry.is_dir && expandedPaths.has(entry.path)}
    {#each entry.children as child}
      {@render wwwTreeNode(child, depth + 1)}
    {/each}
  {/if}
{/snippet}

        <div class="www-layout">
          <!-- Tree -->
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <div class="www-tree" oncontextmenu={(e) => handleWwwContextMenu(e, null)}>
            <!-- Tree Header Toolbar -->
            <div class="www-tree-header">
              <span class="www-tree-title">
                <FolderOpen size={14} class="text-accent" />
                <span>/var/www Root</span>
              </span>
              <div class="www-tree-header-actions">
                <Button 
                  variant="ghost" 
                  size="xs"
                  onclick={() => { showNewDirForm = true; newDirParent = '/var/www'; }} 
                  title="New Folder" 
                  id="nginx-new-folder-top"
                >
                  <FolderPlus size={12} />
                </Button>
                <Button 
                  variant="ghost" 
                  size="xs"
                  onclick={() => uploadFile('/var/www')} 
                  title="Upload File" 
                  id="nginx-upload-top"
                >
                  <Upload size={12} />
                </Button>
                <Button 
                  variant="ghost" 
                  size="xs"
                  onclick={loadWww} 
                  title="Refresh Files" 
                  id="nginx-refresh-www-top"
                >
                  <RefreshCw size={12} class={wwwLoading ? 'animate-spin-slow' : ''} />
                </Button>
              </div>
            </div>

            {#if showNewDirForm}
              <div class="new-dir-form">
                <input type="text" bind:value={newDirName} placeholder="Folder name..." id="nginx-new-dir-name" />
                <Button variant="primary" size="xs" onclick={createDir} id="nginx-create-dir">Create</Button>
                <Button variant="ghost" size="xs" onclick={() => (showNewDirForm = false)}>✕</Button>
              </div>
            {/if}
            {#if wwwLoading}
              <div class="center-state"><div class="spinner-sm"></div></div>
            {:else if wwwEntries.length === 0}
              <div class="empty-state">/var/www is empty or does not exist</div>
            {:else}
              <div class="tree-list">
                {#each wwwEntries as entry}
                  {@render wwwTreeNode(entry, 0)}
                {/each}
              </div>
            {/if}
          </div>

          <!-- File / Folder Viewer -->
          <div class="www-viewer">
            {#if selectedWwwEntry && !selectedWwwEntry.is_dir}
              <div class="viewer-header">
                <div class="viewer-header-info">
                  <FileText size={15} class="text-accent" />
                  <span class="editor-filename">{selectedWwwEntry.name}</span>
                  <span class="badge badge-muted">{formatSize(selectedWwwEntry.size)}</span>
                  <span class="viewer-path-tag" title="Click to copy path" role="button" tabindex="0" onclick={() => { navigator.clipboard.writeText(selectedWwwEntry!.path); uiStore.addToast('Copied path', 'info'); }} onkeydown={(e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); navigator.clipboard.writeText(selectedWwwEntry!.path); uiStore.addToast('Copied path', 'info'); } }}>
                    {selectedWwwEntry.path}
                  </span>
                </div>
                <div class="header-actions">
                  <Button 
                    variant="outline" 
                    class="btn-sm" 
                    onclick={() => { renamingEntry = selectedWwwEntry; renameValue = selectedWwwEntry!.name; }} 
                    title="Rename File"
                  >
                    <Edit3 size={12} /> Rename
                  </Button>
                  <Button 
                    variant="outline" 
                    class="btn-sm" 
                    onclick={() => { navigator.clipboard.writeText(selectedWwwEntry!.path); uiStore.addToast('Copied path to clipboard', 'info'); }} 
                    title="Copy Path"
                  >
                    <Copy size={12} /> Copy Path
                  </Button>
                  <Button 
                    variant="danger" 
                    class="btn-sm" 
                    onclick={() => confirmDeleteWww(selectedWwwEntry!)} 
                    id="nginx-delete-www-selected"
                  >
                    <Trash2 size={12} /> Delete
                  </Button>
                </div>
              </div>

              {#if wwwFileLoading}
                <div class="center-state"><div class="spinner"></div></div>
              {:else}
                {@const lines = (wwwFileContent || '').split('\n')}
                <div class="file-reader-frame">
                  <!-- Meta Status Toolbar -->
                  <div class="file-reader-meta">
                    <div class="file-reader-meta-info">
                      <span class="file-stat-chip"><FileText size={11} /> {lines.length} lines</span>
                      <span class="file-stat-chip">{formatSize(selectedWwwEntry.size)}</span>
                      <span class="file-stat-chip">{(wwwFileContent || '').length.toLocaleString()} chars</span>
                    </div>
                    <div class="file-reader-tools">
                      <button 
                        type="button" 
                        class="reader-tool-btn" 
                        class:active={wwwWrapLines}
                        onclick={() => wwwWrapLines = !wwwWrapLines}
                        title="Toggle Line Wrap"
                      >
                        <WrapText size={12} />
                        <span>Wrap</span>
                      </button>
                      <button 
                        type="button" 
                        class="reader-tool-btn" 
                        onclick={() => { navigator.clipboard.writeText(wwwFileContent || ''); uiStore.addToast('Copied content to clipboard', 'info'); }}
                        title="Copy full file content"
                      >
                        <Copy size={12} />
                        <span>Copy Content</span>
                      </button>
                    </div>
                  </div>

                  <!-- Code Viewport with Gutter -->
                  <div class="file-code-viewport" class:wrap-lines={wwwWrapLines}>
                    <div class="code-rows-container">
                      {#each lines as line, i}
                        <div class="code-row">
                          <div class="gutter-num" aria-hidden="true">{i + 1}</div>
                          <div class="code-line">{line || '\u00A0'}</div>
                        </div>
                      {/each}
                    </div>
                  </div>
                </div>
              {/if}
            {:else if selectedWwwEntry && selectedWwwEntry.is_dir}
              <div class="viewer-header">
                <div class="viewer-header-info">
                  <FolderOpen size={15} class="text-accent" />
                  <span class="editor-filename">{selectedWwwEntry.name}</span>
                  <span class="badge badge-info">{selectedWwwEntry.children ? selectedWwwEntry.children.length : 0} items</span>
                  <span class="viewer-path-tag">{selectedWwwEntry.path}</span>
                </div>
                <div class="header-actions">
                  <Button 
                    variant="outline" 
                    class="btn-sm" 
                    onclick={() => { showNewDirForm = true; newDirParent = selectedWwwEntry!.path; }} 
                    title="New Subfolder"
                  >
                    <FolderPlus size={12} /> Subfolder
                  </Button>
                  <Button 
                    variant="outline" 
                    class="btn-sm" 
                    onclick={() => uploadFile(selectedWwwEntry!.path)} 
                    title="Upload File Here"
                  >
                    <Upload size={12} /> Upload
                  </Button>
                  <Button 
                    variant="outline" 
                    class="btn-sm" 
                    onclick={() => { renamingEntry = selectedWwwEntry; renameValue = selectedWwwEntry!.name; }} 
                    title="Rename Folder"
                  >
                    <Edit3 size={12} /> Rename
                  </Button>
                  <Button 
                    variant="danger" 
                    class="btn-sm" 
                    onclick={() => confirmDeleteWww(selectedWwwEntry!)} 
                    id="nginx-delete-www-dir"
                  >
                    <Trash2 size={12} /> Delete
                  </Button>
                </div>
              </div>
              <div class="folder-overview-body">
                <div class="folder-quick-shortcuts">
                  <div class="shortcut-card" role="button" tabindex="0" onclick={() => { showNewDirForm = true; newDirParent = selectedWwwEntry!.path; }} onkeydown={(e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); showNewDirForm = true; newDirParent = selectedWwwEntry!.path; } }}>
                    <FolderPlus size={20} class="text-accent" />
                    <span>Create Subfolder</span>
                  </div>
                  <div class="shortcut-card" role="button" tabindex="0" onclick={() => uploadFile(selectedWwwEntry!.path)} onkeydown={(e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); uploadFile(selectedWwwEntry!.path); } }}>
                    <Upload size={20} class="text-accent" />
                    <span>Upload File</span>
                  </div>
                </div>
                <p class="ov-since" style="margin-top:16px;">Right-click any file or directory in the tree to access quick contextual actions.</p>
              </div>
            {:else}
              <div class="editor-empty">
                <FolderOpen size={44} style="color:var(--color-accent); opacity:0.7;" />
                <p style="font-weight:600; font-size:14px; margin-top:8px;">No File Selected</p>
                <p class="ov-since">Select a file from the tree to view contents, or right-click any item to open context actions.</p>
              </div>
            {/if}
          </div>
        </div>

      <!-- ══ LOGS ══════════════════════════════════════════════════════════ -->

<style>
.spinner {
    width: 24px; height: 24px;
    border: 2px solid var(--color-border);
    border-top-color: var(--color-accent);
    border-radius: 50%;
    animation: spin 0.8s linear infinite;
  }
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
.empty-state {
    padding: 32px;
    text-align: center;
    color: var(--color-text-muted);
    font-size: 13px;
  }
.ov-since {
    font-size: 11.5px;
    color: var(--color-text-secondary);
    margin: 0;
  }
.header-actions { display: flex; gap: 8px; }
.editor-filename {
    display: flex;
    align-items: center;
    gap: 6px;
    font-family: var(--font-mono);
    font-size: 13px;
    color: var(--color-text-primary);
    font-weight: 600;
  }
.editor-empty {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 12px;
    color: var(--color-text-muted);
  }
.www-layout { display: flex; height: 100%; overflow: hidden; background: var(--color-bg-base); }
.www-tree {
    width: 290px;
    min-width: 290px;
    border-right: 1px solid var(--color-border);
    display: flex;
    flex-direction: column;
    overflow-y: auto;
    background: var(--color-bg-card);
    padding: 0;
    user-select: none;
  }
.www-tree-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 10px 14px;
    border-bottom: 1px solid var(--color-border);
    background: var(--color-bg-raised);
    flex-shrink: 0;
  }
.www-tree-title {
    display: flex;
    align-items: center;
    gap: 7px;
    font-size: 12px;
    font-weight: 700;
    color: var(--color-text-primary);
  }
.www-tree-header-actions {
    display: flex;
    align-items: center;
    gap: 4px;
  }
.new-dir-form {
    display: flex;
    gap: 6px;
    padding: 8px 12px;
    align-items: center;
    border-bottom: 1px solid var(--color-border);
    background: rgba(0, 218, 243, 0.05);
  }
.new-dir-form input { flex: 1; padding: 4px 8px; font-size: 11.5px; border-radius: 4px; }
.tree-list { display: flex; flex-direction: column; padding: 6px 0; }
.tree-node {
    display: flex;
    align-items: center;
    position: relative;
  }
.tree-item {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 5px 10px 5px 0;
    border: none;
    background: transparent;
    color: var(--color-text-secondary);
    font-size: 12px;
    font-family: var(--font-sans);
    cursor: pointer;
    text-align: left;
    min-width: 0;
    border-radius: 5px;
    margin: 1px 4px;
    transition: all 0.12s ease;
  }
.tree-item:hover { 
    background: var(--color-bg-raised);
    color: var(--color-text-primary); 
  }
.tree-item.tree-selected { 
    background: rgba(0, 218, 243, 0.12); 
    color: var(--color-accent); 
    font-weight: 500;
  }
.tree-arrow { width: 14px; display: flex; align-items: center; justify-content: center; opacity: 0.7; }
.tree-arrow-spacer { width: 14px; flex-shrink: 0; }
.tree-item.tree-selected :global(.tree-icon):global(.file) { color: var(--color-accent); }
.tree-name { flex: 1; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.tree-size { font-size: 10px; color: var(--color-text-muted); font-family: var(--font-mono); flex-shrink: 0; }
.rename-input { font-size: 11px; padding: 2px 6px; width: 120px; border-radius: 4px; }
.www-viewer {
    flex: 1;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    min-width: 0;
    background: var(--color-bg-base);
  }
.viewer-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 10px 16px;
    border-bottom: 1px solid var(--color-border);
    flex-shrink: 0;
    gap: 12px;
    background: var(--color-bg-card);
  }
.viewer-header-info {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    flex: 1;
  }
.viewer-path-tag {
    font-family: var(--font-mono);
    font-size: 10.5px;
    color: var(--color-text-muted);
    background: var(--color-bg-raised);
    padding: 2px 7px;
    border-radius: 4px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    cursor: pointer;
  }
.viewer-path-tag:hover { color: var(--color-accent); background: rgba(0, 218, 243, 0.08); }
.folder-overview-body {
    padding: 24px;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    height: 100%;
  }
.folder-quick-shortcuts {
    display: flex;
    gap: 16px;
  }
.shortcut-card {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 10px;
    padding: 20px 24px;
    border-radius: 10px;
    background: var(--color-bg-card);
    border: 1px solid var(--color-border);
    cursor: pointer;
    transition: all 0.15s ease;
    font-size: 12px;
    font-weight: 500;
    color: var(--color-text-primary);
  }
.shortcut-card:hover {
    border-color: var(--color-accent);
    transform: translateY(-2px);
    box-shadow: 0 6px 20px rgba(0, 0, 0, 0.3);
  }
.file-reader-frame {
    flex: 1;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    background: var(--color-bg-card);
    min-height: 0;
  }
.file-reader-meta {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 6px 14px;
    background: var(--color-bg-raised);
    border-bottom: 1px solid var(--color-border);
    flex-shrink: 0;
    gap: 10px;
    flex-wrap: wrap;
  }
.file-reader-meta-info {
    display: flex;
    align-items: center;
    gap: 6px;
  }
.file-stat-chip {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-family: var(--font-mono);
    font-size: 10.5px;
    color: var(--color-text-muted);
    background: var(--color-bg-base);
    padding: 2px 7px;
    border-radius: 4px;
    border: 1px solid var(--color-border);
  }
.file-reader-tools {
    display: flex;
    align-items: center;
    gap: 6px;
  }
.reader-tool-btn {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 3px 8px;
    font-size: 11px;
    font-family: var(--font-sans);
    color: var(--color-text-secondary);
    background: var(--color-bg-base);
    border: 1px solid var(--color-border);
    border-radius: 5px;
    cursor: pointer;
    transition: all 0.12s ease;
  }
.reader-tool-btn:hover {
    color: var(--color-text-primary);
    border-color: var(--color-accent);
    background: var(--color-active-bg);
  }
.reader-tool-btn.active {
    color: var(--color-accent);
    border-color: var(--color-accent);
    background: var(--color-active-bg);
    font-weight: 600;
  }
.file-code-viewport {
    flex: 1;
    display: flex;
    flex-direction: column;
    overflow: auto;
    background: var(--color-bg-card);
    font-family: var(--font-mono);
    font-size: 12.5px;
    line-height: 1.65;
  }
.code-rows-container {
    display: flex;
    flex-direction: column;
    width: 100%;
    min-width: fit-content;
    padding: 8px 0;
  }
.code-row {
    display: flex;
    align-items: flex-start;
    width: 100%;
    transition: background 0.1s ease;
  }
.code-row:hover {
    background: var(--color-bg-raised);
  }
.code-row .gutter-num {
    padding: 0 12px 0 10px;
    min-width: 48px;
    text-align: right;
    user-select: none;
    color: var(--color-text-muted);
    font-size: 11px;
    opacity: 0.6;
    border-right: 1px solid var(--color-border);
    background: var(--color-bg-base);
    flex-shrink: 0;
    line-height: 1.65;
  }
.code-row .code-line {
    flex: 1;
    padding: 0 16px 0 12px;
    color: var(--color-text-primary);
    white-space: pre;
    font-family: var(--font-mono);
    font-size: 12.5px;
    line-height: 1.65;
  }
.file-code-viewport.wrap-lines .code-row .code-line {
    white-space: pre-wrap;
    word-break: break-all;
  }
@keyframes pulse {0%, 100% { opacity: 1; transform: scale(1); }50% { opacity: 0.5; transform: scale(0.9); }
}
:global(.tree-icon) { flex-shrink: 0; }
:global(.tree-icon.file) { color: var(--color-text-muted); }
:global(.tree-icon.folder) { color: #f59e0b; }
</style>
