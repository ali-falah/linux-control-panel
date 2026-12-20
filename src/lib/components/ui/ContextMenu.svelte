<script lang="ts">
  import type { LucideIcon } from '@lucide/svelte';
  import { portal } from '../../actions/portal.ts';
  import type { Snippet } from 'svelte';
  import { nextMenuIndex } from '../../utils/menuNavigation';

  export interface ContextMenuItem {
    label: string;
    icon?: LucideIcon;
    action?: () => void;
    danger?: boolean;
    disabled?: boolean;
    divider?: boolean;
    color?: string;
    shortcut?: string;
    title?: string;
  }

  let {
    isOpen = $bindable(false),
    x = 0,
    y = 0,
    title = '',
    subtitle = '',
    badge = undefined,
    badges: badgeList = undefined,
    icon: HeaderIcon = undefined,
    items = [],
    minWidth = '250px',
    maxWidth = '320px',
    headerSnippet = undefined,
    children = undefined,
    onclose = undefined,
  }: {
    isOpen: boolean;
    x: number;
    y: number;
    title?: string;
    subtitle?: string;
    badge?: { text: string; variant?: 'success' | 'info' | 'warning' | 'error' | 'muted'; color?: string };
    badges?: Array<{ text: string; variant?: 'success' | 'info' | 'warning' | 'error' | 'muted'; color?: string }>;
    icon?: LucideIcon;
    items?: ContextMenuItem[];
    minWidth?: string;
    maxWidth?: string;
    headerSnippet?: Snippet;
    children?: Snippet;
    onclose?: () => void;
  } = $props();

  let menuEl = $state<HTMLElement | null>(null);
  // The effect below owns the final position — these are only starting values
  let clampedX = $state(0);
  let clampedY = $state(0);
  // Svelte flushes the new menu into the DOM between the click listener on the
  // trigger and the one on window. The very click that opened this menu would
  // therefore reach the outside-click handler with the menu already mounted and
  // close it again — a real click could never keep the menu open.
  let ignoreOutsideClick = false;

  $effect(() => {
    if (!isOpen) {
      ignoreOutsideClick = false;
      return;
    }
    ignoreOutsideClick = true;
    const timer = setTimeout(() => {
      ignoreOutsideClick = false;
    }, 0);
    return () => clearTimeout(timer);
  });

  function close() {
    isOpen = false;
    onclose?.();
  }

  $effect(() => {
    if (isOpen) {
      // Calculate coordinates with boundary clamping
      const width = menuEl?.offsetWidth || 260;
      const height = menuEl?.offsetHeight || 340;
      const winW = typeof window !== 'undefined' ? window.innerWidth : 1200;
      const winH = typeof window !== 'undefined' ? window.innerHeight : 800;

      clampedX = Math.max(10, Math.min(x, winW - width - 14));
      clampedY = Math.max(10, Math.min(y, winH - height - 14));
    }
  });

  function menuItems(): HTMLElement[] {
    return Array.from(
      menuEl?.querySelectorAll<HTMLElement>('.context-menu-item:not(:disabled)') ?? [],
    );
  }

  function handleMenuKeydown(event: KeyboardEvent) {
    const items = menuItems();
    if (items.length === 0) return;
    const current = items.indexOf(document.activeElement as HTMLElement);
    if (event.key === 'ArrowDown') {
      event.preventDefault();
      items[nextMenuIndex(current, items.length, 'down')].focus();
    } else if (event.key === 'ArrowUp') {
      event.preventDefault();
      items[nextMenuIndex(current, items.length, 'up')].focus();
    } else if (event.key === 'Home') {
      event.preventDefault();
      items[0].focus();
    } else if (event.key === 'End') {
      event.preventDefault();
      items[items.length - 1].focus();
    } else if (event.key === 'Tab') {
      const first = items[0];
      const last = items[items.length - 1];
      if (event.shiftKey && document.activeElement === first) {
        event.preventDefault();
        last.focus();
      } else if (!event.shiftKey && document.activeElement === last) {
        event.preventDefault();
        first.focus();
      }
    }
  }

  function handleItemClick(item: ContextMenuItem) {
    if (item.disabled || item.divider) return;
    close();
    try {
      const result: unknown = item.action?.();
      // an async action that rejects would otherwise disappear silently
      if (result instanceof Promise) {
        result.catch((error) => console.error('Menu action failed:', error));
      }
    } catch (error) {
      console.error('Menu action failed:', error);
    }
  }

  $effect(() => {
    if (isOpen) {
      setTimeout(() => menuItems()[0]?.focus(), 0);
    }
  });
</script>

<svelte:window 
  onclick={(e) => {
    if (ignoreOutsideClick) return;
    if (isOpen && menuEl && e.target instanceof Node && !menuEl.contains(e.target)) {
      close();
    }
  }}
  oncontextmenu={(e) => {
    if (ignoreOutsideClick) return;
    if (isOpen && menuEl && e.target instanceof Node && !menuEl.contains(e.target)) {
      close();
    }
  }}
  onkeydown={(e) => {
    if (isOpen && e.key === 'Escape') {
      close();
    }
  }}
/>

{#if isOpen}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    use:portal
    bind:this={menuEl}
    class="custom-context-menu"
    style="position: fixed; left: {clampedX}px; top: {clampedY}px; z-index: 99999; min-width: {minWidth}; max-width: {maxWidth};"
    onclick={(e) => e.stopPropagation()}
    oncontextmenu={(e) => e.stopPropagation()}
    onkeydown={handleMenuKeydown}
    role="menu"
    tabindex="-1"
  >
    {#if headerSnippet}
      {@render headerSnippet()}
    {:else if title}
      <div class="context-menu-header">
        <div class="header-left">
          {#if HeaderIcon}
            <HeaderIcon size={14} class="header-icon" />
          {/if}
          <span class="header-title" title={title}>{title}</span>
        </div>
        {#if badgeList && badgeList.length > 0}
          <div class="header-badges">
            {#each badgeList as entry}
              <span
                class="badge {entry.variant ? `badge-${entry.variant}` : 'badge-info'}"
                style={entry.color ? `background: ${entry.color}22; color: ${entry.color};` : ''}
              >
                {entry.text}
              </span>
            {/each}
          </div>
        {:else if badge}
          <span 
            class="badge {badge.variant ? `badge-${badge.variant}` : 'badge-info'}" 
            style={badge.color ? `background: ${badge.color}22; color: ${badge.color};` : ''}
          >
            {badge.text}
          </span>
        {/if}
      </div>
      {#if subtitle}
        <div class="context-menu-subtitle">{subtitle}</div>
      {/if}
      <div class="context-menu-divider"></div>
    {/if}

    {#if children}
      {@render children()}
    {/if}

    {#if items && items.length > 0}
      <div class="context-menu-items">
        {#each items as item}
          {#if item.divider}
            <div class="context-menu-divider"></div>
          {:else}
            {@const ItemIcon = item.icon}
            <button
              type="button"
              class="context-menu-item"
              class:text-danger={item.danger}
              disabled={item.disabled}
              title={item.title}
              onclick={() => handleItemClick(item)}
              role="menuitem"
            >
              {#if ItemIcon}
                <ItemIcon size={14} style={item.color ? `color: ${item.color};` : ''} />
              {/if}
              <span class="item-label">{item.label}</span>
              {#if item.shortcut}
                <span class="item-shortcut">{item.shortcut}</span>
              {/if}
            </button>
          {/if}
        {/each}
      </div>
    {/if}
  </div>
{/if}

<style>
  .custom-context-menu {
    background: rgba(15, 23, 42, 0.95);
    border: 1px solid var(--color-border);
    border-radius: 10px;
    padding: 6px;
    box-shadow: 0 16px 36px rgba(0, 0, 0, 0.55), 0 0 0 1px rgba(255, 255, 255, 0.05);
    display: flex;
    flex-direction: column;
    gap: 2px;
    max-height: calc(100vh - 24px);
    overflow-y: auto;
  }

  :global(body > .custom-context-menu),
  :global(.custom-context-menu.portal-mounted) {
    animation: contextMenuFade 0.12s cubic-bezier(0.16, 1, 0.3, 1);
  }

  :global(html.light-mode) .custom-context-menu {
    background: #FFFFFF !important;
    border-color: #E2E8F0 !important;
    box-shadow: 0 12px 32px rgba(0, 0, 0, 0.14), 0 0 0 1px rgba(0, 0, 0, 0.05) !important;
  }

  @keyframes contextMenuFade {
    from {
      opacity: 0;
    }
    to {
      opacity: 1;
    }
  }

  .context-menu-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 6px 8px;
    gap: 8px;
  }

  .header-left {
    display: flex;
    align-items: center;
    gap: 6px;
    overflow: hidden;
  }

  .header-badges {
    display: flex;
    align-items: center;
    gap: 4px;
    flex-shrink: 0;
  }

  :global(.custom-context-menu .header-icon) {
    color: var(--color-accent);
    flex-shrink: 0;
  }

  .header-title {
    font-size: 12px;
    font-weight: 700;
    color: var(--color-text-primary);
    font-family: var(--font-mono);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .context-menu-subtitle {
    padding: 0 8px 6px;
    font-size: 11px;
    color: var(--color-text-secondary);
    font-family: var(--font-mono);
  }

  .context-menu-divider {
    height: 1px;
    background: var(--color-border);
    margin: 4px 0;
    opacity: 0.8;
  }

  .context-menu-items {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .context-menu-item {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 7px 10px;
    border-radius: 6px;
    background: transparent;
    border: none;
    color: var(--color-text-primary);
    font-size: 12px;
    font-weight: 500;
    cursor: pointer;
    text-align: left;
    width: 100%;
    transition: background 0.12s ease, color 0.12s ease;
  }

  .context-menu-item:hover:not(:disabled) {
    background: rgba(255, 255, 255, 0.08);
  }

  :global(html.light-mode) .context-menu-item:hover:not(:disabled) {
    background: #F1F5F9 !important;
  }

  .context-menu-item:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }

  .context-menu-item.text-danger {
    color: var(--color-error);
  }

  .context-menu-item.text-danger:hover:not(:disabled) {
    background: rgba(239, 68, 68, 0.12);
  }

  .item-label {
    flex: 1;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .item-shortcut {
    font-size: 10.5px;
    color: var(--color-text-muted);
    font-family: var(--font-mono);
    margin-left: 8px;
  }
</style>
