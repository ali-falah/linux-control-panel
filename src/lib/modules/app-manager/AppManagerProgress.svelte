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
  import Button from '../../components/ui/Button.svelte';
  import Card from '../../components/ui/Card.svelte';
  import PageHeader from '../../components/PageHeader.svelte';
  import SearchBar from '../../components/ui/SearchBar.svelte';
  import FilterChips from '../../components/ui/FilterChips.svelte';
  import Select from '../../components/ui/Select.svelte';
  import Toggle from '../../components/ui/Toggle.svelte';
  import ToggleButton from '../../components/ui/ToggleButton.svelte';
  import Badge from '../../components/ui/Badge.svelte';
  import EmptyState from '../../components/ui/EmptyState.svelte';
  import Table from '../../components/ui/Table.svelte';
  import KebabMenu from '../../components/KebabMenu.svelte';
  import ContextMenu, { type ContextMenuItem } from '../../components/ui/ContextMenu.svelte';
  import { tableFeatures } from '../../actions/tableFeatures';
  import { uiStore } from '../../stores/ui.svelte.ts';
  import { statusStore } from '../../stores/status.svelte.ts';

  let { isUninstalling, logContainer = $bindable(), progressOpen = $bindable(), uninstallLog = $bindable(), uninstallSucceeded, uninstallingApp = $bindable(), viewInHistory }: any = $props();
</script>

<!-- Removal progress drawer: the list stays visible while output streams in. -->
{#if progressOpen && uninstallingApp}
  <section class="progress-drawer" aria-label="Removal progress">
    <header class="drawer-header">
      <span class="drawer-title">
        {#if isUninstalling}
          <RefreshCw size={14} class="animate-spin-slow" />
          Removing {uninstallingApp.name}…
        {:else if uninstallSucceeded}
          <CheckCircle size={14} style="color:var(--color-success)" />
          Removed {uninstallingApp.name}
        {:else}
          <AlertTriangle size={14} style="color:var(--color-error)" />
          Removal failed
        {/if}
      </span>
      <button
        type="button"
        class="panel-close-btn"
        onclick={() => {
          progressOpen = false;
          uninstallLog = [];
          uninstallingApp = null;
        }}
        aria-label="Close progress"
      >
        <X size={16} />
      </button>
    </header>
    <div class="terminal-log" bind:this={logContainer}>
      {#each uninstallLog as line, index (index)}
        <div class="log-line">{line}</div>
      {/each}
    </div>
    <footer class="drawer-footer">
      {#if !isUninstalling && uninstallSucceeded && uninstallingApp.source === 'RPM'}
        <Button variant="outline" size="sm" onclick={viewInHistory}>
          <History size={13} /> View in History
        </Button>
      {/if}
      {#if !isUninstalling}
        <Button
          variant="primary"
          size="sm"
          onclick={() => {
            progressOpen = false;
            uninstallLog = [];
            uninstallingApp = null;
          }}
        >
          Done
        </Button>
      {/if}
    </footer>
  </section>
{/if}

<style>

.panel-close-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    padding: 4px;
    border: none;
    border-radius: 5px;
    background: transparent;
    color: var(--color-text-muted);
    cursor: pointer;
  }
.panel-close-btn:hover {
    color: var(--color-text-primary);
    background: var(--color-bg-hover, rgba(255, 255, 255, 0.06));
  }
.progress-drawer {
    position: fixed;
    right: 20px;
    bottom: 20px;
    width: min(560px, calc(100vw - 32px));
    max-height: 48vh;
    display: flex;
    flex-direction: column;
    background: var(--color-bg-card);
    border: 1px solid var(--color-border);
    border-radius: 12px;
    box-shadow: 0 18px 48px rgba(0, 0, 0, 0.45);
    z-index: 10000;
    overflow: hidden;
    animation: drawer-in 0.2s cubic-bezier(0.16, 1, 0.3, 1) both;
  }
.drawer-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 10px 14px;
    border-bottom: 1px solid var(--color-border);
    background: var(--color-bg-raised);
  }
.drawer-title {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    font-size: 12.5px;
    font-weight: 700;
    color: var(--color-text-primary);
  }
.terminal-log {
    flex: 1;
    min-height: 120px;
    overflow-y: auto;
    padding: 12px 14px;
    background: #0f111a;
    font-family: var(--font-mono);
    font-size: 11.5px;
    line-height: 1.5;
    color: #a6accd;
  }
.log-line {
    white-space: pre-wrap;
    word-break: break-word;
  }
.drawer-footer {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 8px;
    padding: 10px 14px;
    border-top: 1px solid var(--color-border);
    background: var(--color-bg-raised);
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

:global(html.light-mode) .progress-drawer { background: #ffffff; }
:global(html.light-mode) .drawer-header, :global(html.light-mode) .drawer-footer { background: #f8fafc; }
</style>
