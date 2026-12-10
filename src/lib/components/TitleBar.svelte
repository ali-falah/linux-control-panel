<script lang="ts">
  import { onMount } from 'svelte';
  import { Minimize2, Minus, Square, X } from '@lucide/svelte';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { uiStore } from '../stores/ui.svelte.ts';
  import BreadcrumbNav from './BreadcrumbNav.svelte';

  let isMaximized = $state(false);

  const maximizeLabel = $derived(isMaximized ? 'Restore window' : 'Maximize window');

  function isTauri(): boolean {
    return '__TAURI_INTERNALS__' in window;
  }

  function isControl(target: EventTarget | null): boolean {
    return target instanceof Element && !!target.closest('button, a, [role="button"], input, select, textarea');
  }

  // Manual data-tauri-drag-region replacement (Tauri v2 docs): drive dragging
  // and double-click maximize from mousedown so the native drag handler cannot
  // consume the second press.
  function handleTitleBarMouseDown(event: MouseEvent) {
    if (event.buttons !== 1 || isControl(event.target) || !isTauri()) return;
    if (event.detail === 2) void toggleMaximizeWindow();
    else void startDraggingWindow();
  }

  onMount(() => {
    // The window APIs only exist inside Tauri. In a plain browser there is no
    // native window to control, so leave the placeholder state untouched.
    if (!isTauri()) return;

    let disposed = false;
    let unlisten: (() => void) | undefined;

    const syncMaximized = async () => {
      try {
        isMaximized = await getCurrentWindow().isMaximized();
      } catch (error) {
        uiStore.handleError(error, 'Failed to read the window state.');
      }
    };

    void syncMaximized();
    getCurrentWindow()
      .onResized(() => { void syncMaximized(); })
      .then((fn) => {
        if (disposed) fn();
        else unlisten = fn;
      })
      .catch((error) => uiStore.handleError(error, 'Failed to listen for window resizes.'));

    return () => {
      disposed = true;
      unlisten?.();
    };
  });

  async function startDraggingWindow() {
    try {
      await getCurrentWindow().startDragging();
    } catch (error) {
      uiStore.handleError(error, 'Failed to start dragging the window.');
    }
  }

  async function minimizeWindow() {
    try {
      await getCurrentWindow().minimize();
    } catch (error) {
      uiStore.handleError(error, 'Failed to minimize the window.');
    }
  }

  async function toggleMaximizeWindow() {
    try {
      await getCurrentWindow().toggleMaximize();
      isMaximized = await getCurrentWindow().isMaximized();
    } catch (error) {
      uiStore.handleError(error, 'Failed to maximize the window.');
    }
  }

  async function closeWindow() {
    try {
      await getCurrentWindow().close();
    } catch (error) {
      uiStore.handleError(error, 'Failed to close the window.');
    }
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<header
  class="title-bar"
  aria-label="Window title bar"
  onmousedown={handleTitleBarMouseDown}
>
  <!-- The real page navigation lives here, once, for every module. -->
  <div class="title-left">
    <BreadcrumbNav />
  </div>

  <!-- Middle empty space: dragging and double-click are handled by the
       titlebar's mousedown listener (no data-tauri-drag-region). -->
  <div class="drag-region"></div>

  <div class="window-controls" role="group" aria-label="Window controls">
    <button
      type="button"
      class="window-btn"
      onclick={minimizeWindow}
      aria-label="Minimize window"
      title="Minimize"
    >
      <Minus size={15} />
    </button>
    <button
      type="button"
      class="window-btn"
      onclick={toggleMaximizeWindow}
      aria-label={maximizeLabel}
      title={maximizeLabel}
    >
      {#if isMaximized}
        <Minimize2 size={14} />
      {:else}
        <Square size={13} />
      {/if}
    </button>
    <button
      type="button"
      class="window-btn close-btn"
      onclick={closeWindow}
      aria-label="Close window"
      title="Close"
    >
      <X size={15} />
    </button>
  </div>
</header>

<style>
  .title-bar {
    display: flex;
    align-items: center;
    height: 36px;
    flex-shrink: 0;
    background: var(--color-bg-base);
    border-bottom: 1px solid var(--color-border-subtle);
    box-shadow: 0 4px 12px -10px var(--color-border);
    user-select: none;
  }

  .title-left {
    display: flex;
    align-items: center;
    padding-left: 12px;
    min-width: 0;
    flex: 0 1 auto;
  }

  .drag-region {
    flex: 1;
    min-width: 0;
    height: 100%;
  }

  .window-controls {
    display: flex;
    align-items: center;
    height: 100%;
    flex-shrink: 0;
  }

  .window-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 38px;
    height: 100%;
    padding: 0;
    border: none;
    background: transparent;
    color: var(--color-text-muted);
    cursor: pointer;
    transition: background 0.15s ease, color 0.15s ease;
  }

  .window-btn:hover {
    background: var(--color-bg-hover);
    color: var(--color-text-primary);
  }

  .window-btn:focus-visible {
    outline: 2px solid var(--color-accent);
    outline-offset: -2px;
  }

  .close-btn:hover {
    background: var(--color-error);
    color: #fff;
  }
</style>
