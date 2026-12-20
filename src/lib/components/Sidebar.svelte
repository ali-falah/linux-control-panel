<script lang="ts">
  import { onMount, onDestroy, untrack } from 'svelte';
  import { Package, History, LayoutGrid, Layers, Settings2, Globe } from '@lucide/svelte';
  import { Users, Shield, Cpu, ShieldCheck, Clock, FileText, Server } from '@lucide/svelte';
  import { ChevronLeft, ChevronRight, Database, Terminal, ChevronDown } from '@lucide/svelte';
  import { Wifi, Activity, Search, LayoutDashboard, KeyRound, Network } from '@lucide/svelte';
  import { Sun, Moon, Settings, type LucideIcon } from '@lucide/svelte';
  import { uiStore, type TabId } from '../stores/ui.svelte.ts';
  import { isAdvancedOnly } from '../utils/tabInfo.ts';
  import { invoke } from '@tauri-apps/api/core';
  import { getVersion } from '@tauri-apps/api/app';
  import appIconMark from '../../assets/app-icon-mark.png';

  let appVersion = $state('...');
  let currentUsername = $state('user');
  let userInitial = $derived(currentUsername.charAt(0).toUpperCase());
  
  onMount(() => {
    getVersion().then(v => appVersion = `v${v}`).catch(() => appVersion = 'v0.0.0');
    invoke<string>('get_current_user')
      .then(u => { if (u) currentUsername = u; })
      .catch(() => {});
  });

  let searchQuery = $state('');
  let firstResultEl = $state<HTMLButtonElement | null>(null);

  function handleSearchKeydown(e: KeyboardEvent) {
    if (e.key === 'Tab' && searchQuery.trim()) {
      if (firstResultEl) {
        e.preventDefault();
        firstResultEl.focus();
      }
    }
  }

  // Svelte action to conditionally capture a ref for the first search result
  function captureFirstResult(node: HTMLButtonElement, isFirst: boolean) {
    if (isFirst) firstResultEl = node;
    return {
      update(newIsFirst: boolean) {
        if (newIsFirst) firstResultEl = node;
        else if (firstResultEl === node) firstResultEl = null;
      },
      destroy() {
        if (firstResultEl === node) firstResultEl = null;
      }
    };
  }

  let expandedCategory = $state<string>('');

  function toggleCategory(label: string) {
    expandedCategory = expandedCategory === label ? '' : label;
  }

  $effect(() => {
    const tab = uiStore.activeTab;
    if (tab && !uiStore.sidebarCollapsed) {
      untrack(() => {
        for (const group of visibleGroups) {
          if (group.items.some(i => i.id === tab)) {
            if (expandedCategory !== group.label) {
              expandedCategory = group.label;
            }
            break;
          }
        }
      });
    }
  });

  type Point = { x: number; y: number };

  const OPEN_DELAY_MS = 80;
  const CLOSE_DELAY_MS = 300;
  const TRIGGER_PADDING_PX = 8;
  const PANEL_PADDING_PX = 16;

  let hoveredGroup = $state<string | null>(null);
  let pinnedGroup = $state<string | null>(null);
  let openTimer: ReturnType<typeof setTimeout> | null = null;
  let closeTimer: ReturnType<typeof setTimeout> | null = null;
  let pendingGroup: string | null = null;
  let triangleAnchor: Point | null = null;
  const groupWrappers = new Map<string, HTMLElement>();

  function clearOpenTimer() {
    if (openTimer) {
      clearTimeout(openTimer);
      openTimer = null;
    }
    pendingGroup = null;
  }

  function clearCloseTimer() {
    if (closeTimer) {
      clearTimeout(closeTimer);
      closeTimer = null;
    }
  }

  function closeFlyout() {
    clearOpenTimer();
    clearCloseTimer();
    hoveredGroup = null;
    pinnedGroup = null;
    triangleAnchor = null;
  }

  function pointInPaddedRect(point: Point, rect: DOMRect, padding: number): boolean {
    return (
      point.x >= rect.left - padding &&
      point.x <= rect.right + padding &&
      point.y >= rect.top - padding &&
      point.y <= rect.bottom + padding
    );
  }

  function pointInTriangle(point: Point, a: Point, b: Point, c: Point): boolean {
    const sign = (p1: Point, p2: Point, p3: Point) =>
      (p1.x - p3.x) * (p2.y - p3.y) - (p2.x - p3.x) * (p1.y - p3.y);
    const d1 = sign(point, a, b);
    const d2 = sign(point, b, c);
    const d3 = sign(point, c, a);
    const hasNegative = d1 < 0 || d2 < 0 || d3 < 0;
    const hasPositive = d1 > 0 || d2 > 0 || d3 > 0;
    return !(hasNegative && hasPositive);
  }

  function isPointInSafeRegion(point: Point): boolean {
    const groupLabel = hoveredGroup;
    if (!groupLabel) return false;
    const wrapper = groupWrappers.get(groupLabel);
    if (!wrapper) return false;

    if (pointInPaddedRect(point, wrapper.getBoundingClientRect(), TRIGGER_PADDING_PX)) {
      return true;
    }

    const panel = wrapper.querySelector<HTMLElement>('.flyout-menu-panel');
    if (!panel) return false;
    const panelRect = panel.getBoundingClientRect();
    if (pointInPaddedRect(point, panelRect, PANEL_PADDING_PX)) return true;

    if (triangleAnchor) {
      const topLeft = { x: panelRect.left - PANEL_PADDING_PX, y: panelRect.top - PANEL_PADDING_PX };
      const bottomLeft = { x: panelRect.left - PANEL_PADDING_PX, y: panelRect.bottom + PANEL_PADDING_PX };
      if (pointInTriangle(point, triangleAnchor, topLeft, bottomLeft)) return true;
    }
    return false;
  }

  function scheduleClose() {
    if (!uiStore.sidebarCollapsed || pinnedGroup || !hoveredGroup) return;
    if (closeTimer) return;
    closeTimer = setTimeout(() => {
      closeTimer = null;
      if (pinnedGroup || !hoveredGroup) return;
      hoveredGroup = null;
      triangleAnchor = null;
    }, CLOSE_DELAY_MS);
  }

  function scheduleOpen(groupLabel: string) {
    if (!uiStore.sidebarCollapsed || pinnedGroup) return;
    if (hoveredGroup === groupLabel) {
      clearCloseTimer();
      return;
    }
    clearCloseTimer();
    clearOpenTimer();
    pendingGroup = groupLabel;
    openTimer = setTimeout(() => {
      openTimer = null;
      pendingGroup = null;
      if (pinnedGroup || !uiStore.sidebarCollapsed) return;
      clearCloseTimer();
      hoveredGroup = groupLabel;
    }, OPEN_DELAY_MS);
  }

  function handleGroupPointerEnter(groupLabel: string, event: PointerEvent) {
    if (!uiStore.sidebarCollapsed) return;
    groupWrappers.set(groupLabel, event.currentTarget as HTMLElement);
    triangleAnchor = { x: event.clientX, y: event.clientY };
    scheduleOpen(groupLabel);
  }

  function handleGroupPointerMove(groupLabel: string, event: PointerEvent) {
    if (!uiStore.sidebarCollapsed || hoveredGroup !== groupLabel) return;
    triangleAnchor = { x: event.clientX, y: event.clientY };
  }

  function handleGroupPointerLeave(groupLabel: string) {
    if (pendingGroup === groupLabel) clearOpenTimer();
    scheduleClose();
  }

  function handleFlyoutPointerEnter() {
    clearCloseTimer();
  }

  function handleFlyoutPointerLeave() {
    scheduleClose();
  }

  function handleCategoryClick(groupLabel: string, firstItemId: TabId, event: MouseEvent) {
    const wrapper = (event.currentTarget as HTMLElement).closest<HTMLElement>('.collapsed-cat-wrapper');
    if (wrapper) groupWrappers.set(groupLabel, wrapper);
    clearOpenTimer();
    clearCloseTimer();
    if (pinnedGroup === groupLabel) {
      closeFlyout();
      return;
    }
    pinnedGroup = groupLabel;
    hoveredGroup = groupLabel;
    triangleAnchor = { x: event.clientX, y: event.clientY };
    uiStore.setActiveTab(firstItemId);
  }

  function handleWindowPointerMove(event: PointerEvent) {
    if (!uiStore.sidebarCollapsed || !hoveredGroup || pinnedGroup) return;
    if (isPointInSafeRegion({ x: event.clientX, y: event.clientY })) {
      clearCloseTimer();
    } else {
      scheduleClose();
    }
  }

  function handleWindowPointerDown(event: PointerEvent) {
    if (!hoveredGroup && !pinnedGroup) return;
    const target = event.target;
    if (target instanceof Element && target.closest('.collapsed-cat-wrapper')) return;
    closeFlyout();
  }

  function handleWindowKeydown(event: KeyboardEvent) {
    if (event.key === 'Escape' && (hoveredGroup || pinnedGroup)) {
      closeFlyout();
    }
  }

  $effect(() => {
    if (!uiStore.sidebarCollapsed) closeFlyout();
  });

  onDestroy(() => {
    clearOpenTimer();
    clearCloseTimer();
  });

  const groups: {
    label: string;
    icon: LucideIcon;
    items: { id: TabId; label: string; icon: LucideIcon; desc?: string }[];
  }[] = [
    {
      label: 'Overview & Metrics',
      icon: LayoutDashboard,
      items: [
        { id: 'system-dashboard', label: 'Dashboard',  icon: LayoutDashboard, desc: 'System analytics overview' },
        { id: 'system-monitor',   label: 'Monitoring', icon: Activity, desc: 'Metrics & telemetry graphs' },
      ],
    },
    {
      label: 'Apps & Software',
      icon: Package,
      items: [
        { id: 'app-manager',   label: 'App Manager',    icon: LayoutGrid, desc: 'Flatpak, RPM & DEB applications' },
        { id: 'repo-manager',  label: 'Repo Manager',   icon: Database, desc: 'Repositories & Community Packages' },
        { id: 'dnf-history',   label: 'Packages & Updates', icon: Package, desc: 'Package history & updates' },
      ],
    },
    {
      label: 'Web & App Services',
      icon: Server,
      items: [
        { id: 'service-manager',  label: 'Service Manager',  icon: Settings2, desc: 'Systemd units & daemons' },
        { id: 'nginx-manager',    label: 'Nginx Manager',    icon: Server, desc: 'Web server & reverse proxy' },
        { id: 'pm2-manager',      label: 'PM2 Manager',      icon: Layers, desc: 'Node.js apps, clusters & logs' },
      ],
    },
    {
      label: 'Network & Remote',
      icon: Network,
      items: [
        { id: 'network-manager',  label: 'Advanced Network', icon: Network, desc: 'Interfaces, IP & DNS routing' },
        { id: 'hosts-manager',    label: 'Hosts Manager',    icon: Globe, desc: 'Local DNS & /etc/hosts' },
        { id: 'ssh-cert-manager', label: 'SSH & SSL Vault', icon: KeyRound, desc: 'SSH keys, access & TLS certs' },
      ],
    },
    {
      label: 'Security & Logs',
      icon: Shield,
      items: [
        { id: 'security-auditor', label: 'Security Auditor', icon: ShieldCheck, desc: 'CIS & STIG hardening' },
        { id: 'firewall-manager', label: 'Firewall Manager', icon: Shield, desc: 'UFW & Firewalld rules' },
        { id: 'journal-logs',     label: 'Journal Logs',     icon: FileText, desc: 'Systemd Journal logs' },
        { id: 'user-manager',     label: 'Users & Groups',   icon: Users, desc: 'User accounts & privileges' },
      ],
    },
    {
      label: 'System & Hardware',
      icon: Cpu,
      items: [
        { id: 'cron-manager',    label: 'Scheduled Tasks', icon: Clock, desc: 'Crontab jobs & timers' },
        { id: 'env-manager',     label: 'Environment',     icon: FileText, desc: 'System environment vars' },
        { id: 'shell-env',       label: 'Shell Environment', icon: Terminal, desc: 'Zsh / Bash profile config' },
      ],
    },
  ];

  let visibleGroups = $derived(
    groups
      .map(group => ({
        ...group,
        items: uiStore.advancedFeatures
          ? group.items
          : group.items.filter(item => !isAdvancedOnly(item.id))
      }))
      .filter(group => group.items.length > 0)
  );

  function getItemByTabId(id: TabId) {
    for (const g of visibleGroups) {
      const match = g.items.find(i => i.id === id);
      if (match) return match;
    }
    return null;
  }
</script>

<svelte:window
  onpointermove={handleWindowPointerMove}
  onpointerdown={handleWindowPointerDown}
  onkeydown={handleWindowKeydown}
/>

<aside
  class="sidebar"
  class:collapsed={uiStore.sidebarCollapsed}
  role="navigation"
  aria-label="Module navigation"
>
  <!-- Logo -->
  <button class="sidebar-logo" onclick={() => uiStore.toggleSidebar()} title={uiStore.sidebarCollapsed ? 'Expand sidebar' : 'Collapse sidebar'}>
    <span class="logo-icon" aria-hidden="true">
      <img src={appIconMark} alt="" class="logo-img" />
    </span>
    {#if !uiStore.sidebarCollapsed}
      <div class="logo-text">
        <span class="logo-title">Control Panel</span>
        <span class="logo-version">{appVersion}</span>
      </div>
      <div class="logo-chevron">
        <ChevronLeft size={16} />
      </div>
    {/if}
  </button>

  <div class="sidebar-divider"></div>

  <!-- Search Input -->
  {#if !uiStore.sidebarCollapsed}
    <div class="sidebar-search">
      <Search size={14} class="search-icon" />
      <input
        type="text"
        placeholder="Filter modules…"
        bind:value={searchQuery}
        onkeydown={handleSearchKeydown}
      />
    </div>
  {/if}

  <!-- Grouped Navigation -->
  <nav class="sidebar-nav">
    {#if uiStore.sidebarCollapsed}
      <!-- Collapsed Mode: Category Icons with Nested Flyout Menu -->
      <div class="collapsed-categories-list">
        {#each visibleGroups as group (group.label)}
          {@const isGroupActive = group.items.some(i => i.id === uiStore.activeTab)}
          <div
            class="collapsed-cat-wrapper"
            role="presentation"
            onpointerenter={(event) => handleGroupPointerEnter(group.label, event)}
            onpointermove={(event) => handleGroupPointerMove(group.label, event)}
            onpointerleave={() => handleGroupPointerLeave(group.label)}
          >
            <button
              class="collapsed-cat-btn"
              class:active={isGroupActive}
              onclick={(event) => handleCategoryClick(group.label, group.items[0].id, event)}
              aria-label={group.label}
              aria-haspopup="menu"
              aria-expanded={hoveredGroup === group.label}
            >
              <span class="collapsed-cat-icon" class:active={isGroupActive}>
                <group.icon size={18} />
              </span>
            </button>

            <!-- Nested Flyout Menu Panel -->
            {#if hoveredGroup === group.label}
              <div
                class="flyout-menu-panel"
                onpointerenter={handleFlyoutPointerEnter}
                onpointerleave={handleFlyoutPointerLeave}
                role="menu"
                tabindex="-1"
              >
                <div class="flyout-arrow"></div>
                <div class="flyout-header">
                  <span class="flyout-title">{group.label} Modules</span>
                </div>
                <div class="flyout-items">
                  {#each group.items as item}
                    {@const isItemActive = uiStore.activeTab === item.id}
                    <button
                      class="flyout-item"
                      class:active={isItemActive}
                      onclick={() => {
                        uiStore.setActiveTab(item.id);
                        closeFlyout();
                      }}
                      role="menuitem"
                    >
                      <span class="flyout-item-icon" class:active={isItemActive}>
                        <item.icon size={15} />
                      </span>
                      <div class="flyout-item-text">
                        <div style="display: flex; align-items: center; justify-content: space-between; gap: 8px;">
                          <span class="flyout-item-label">{item.label}</span>
                          {#if item.id === 'dnf-history' && uiStore.availableUpdatesCount > 0}
                            <span class="nav-badge">{uiStore.availableUpdatesCount}</span>
                          {/if}
                        </div>
                        {#if item.desc}
                          <span class="flyout-item-desc">{item.desc}</span>
                        {/if}
                      </div>
                    </button>
                  {/each}
                </div>
              </div>
            {/if}
          </div>
        {/each}

      </div>
    {:else}
      <!-- Expanded Mode -->
      {#each visibleGroups as group}
        {@const filteredItems = group.items.filter(i => i.label.toLowerCase().includes(searchQuery.toLowerCase()))}
        {@const isGroupActive = group.items.some(i => i.id === uiStore.activeTab)}
        {@const isExpanded = searchQuery.trim() !== '' || expandedCategory === group.label}
        {#if filteredItems.length > 0}
          {#if !searchQuery}
            <button 
              class="group-label-btn" 
              class:active-group={isGroupActive} 
              onclick={() => toggleCategory(group.label)}
            >
              <span class="group-label">{group.label}</span>
              <span class="group-chevron" class:expanded={isExpanded} class:active-chevron={isGroupActive}>
                <ChevronDown size={14} />
              </span>
            </button>
          {:else}
            <div class="group-sep"></div>
          {/if}

          <div class="group-items-wrapper" class:collapsed-anim={!isExpanded}>
            <div class="group-items">
              {#each filteredItems as item, itemIdx}
                {@const isActive = uiStore.activeTab === item.id}
                {@const isFirstResult = Boolean(searchQuery.trim()) && itemIdx === 0}
                <button
                  class="nav-item"
                  class:active={isActive}
                  onclick={() => { uiStore.setActiveTab(item.id); searchQuery = ''; }}
                  aria-current={isActive ? 'page' : undefined}
                  use:captureFirstResult={isFirstResult}
                >
                  <span class="nav-icon" class:active={isActive}>
                    <item.icon size={16} />
                  </span>
                  <span class="nav-label">{item.label}</span>
                  {#if item.id === 'dnf-history' && uiStore.availableUpdatesCount > 0}
                    <span class="nav-badge">{uiStore.availableUpdatesCount}</span>
                  {/if}
                </button>
              {/each}
            </div>
          </div>
        {/if}
      {/each}
    {/if}
  </nav>

  <!-- Bottom Profile & Gear Button Row (Always Anchored at the Bottom of Sidebar) -->
  <div class="sidebar-settings-anchor">
    {#if !uiStore.sidebarCollapsed}
      <div 
        class="profile-settings-row"
        onclick={() => uiStore.openSettingsModal()}
        role="button"
        tabindex="0"
        onkeydown={(e) => { if (e.key === 'Enter' || e.key === ' ') uiStore.openSettingsModal(); }}
        title="Open System Settings"
      >
        <div class="profile-info">
          <div class="avatar-circle">
            <span>{userInitial}</span>
            <span class="status-dot"></span>
          </div>
          <div class="profile-text">
            <span class="profile-name">{currentUsername}</span>
            <span class="profile-role">Linux user</span>
          </div>
        </div>
        <button 
          class="gear-btn" 
          onclick={(e) => { e.stopPropagation(); uiStore.openSettingsModal(); }}
          title="Open System Settings"
          aria-label="Settings"
        >
          <Settings size={16} />
        </button>
      </div>
    {:else}
      <!-- Collapsed Mode: Centered Settings Gear Button Anchored at Bottom -->
      <button
        class="collapsed-settings-anchor-btn"
        onclick={() => uiStore.openSettingsModal()}
        aria-label="Settings"
        title="Open System Settings"
      >
        <Settings size={18} />
      </button>
    {/if}
  </div>
</aside>

<style>.sidebar {
    display: flex;
    flex-direction: column;
    width: 220px;
    min-width: 220px;
    height: 100%;
    background: var(--color-sidebar-bg);
    border-right: 1px solid var(--color-sidebar-border);
    transition: width 0.22s cubic-bezier(0.25, 1, 0.5, 1),
                min-width 0.22s cubic-bezier(0.25, 1, 0.5, 1),
                padding 0.22s cubic-bezier(0.25, 1, 0.5, 1);
    position: relative;
    z-index: 100;
    overflow: hidden;
    padding: 12px 8px;
    gap: 0;
  }.sidebar.collapsed {
    width: 52px;
    min-width: 52px;
    padding: 12px 6px;
    overflow: visible;
    z-index: 1000;
  }.sidebar.collapsed .sidebar-nav {
    overflow: visible;
  }/* ── Collapsed Category List ───────────────────────────────────────── */ .collapsed-categories-list {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding-top: 6px;
    align-items: center;
    width: 100%;
    animation: sidebarContentFade 0.2s cubic-bezier(0.16, 1, 0.3, 1) both;
  }
@keyframes sidebarContentFade {from {
      opacity: 0;
      transform: translateX(-4px);
    }to {
      opacity: 1;
      transform: translateX(0);
    }
}.collapsed-cat-wrapper {
    position: relative;
    width: 100%;
    display: flex;
    justify-content: center;
  }.collapsed-cat-btn {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 38px;
    height: 38px;
    border-radius: 8px;
    border: none;
    background: transparent;
    color: var(--color-text-muted);
    cursor: pointer;
    position: relative;
    transition: all 0.18s ease;
  }.collapsed-cat-btn:hover {
    background: rgba(0, 218, 243, 0.08);
    color: var(--color-text-primary);
  }.collapsed-cat-btn.active {
    background: rgba(0, 218, 243, 0.12);
    color: var(--color-accent);
  }/* Left vertical blue pill indicator for active group */ .collapsed-cat-btn.active::before {
    content: '';
    position: absolute;
    left: -6px;
    top: 50%;
    transform: translateY(-50%);
    width: 3.5px;
    height: 20px;
    border-radius: 0 4px 4px 0;
    background: var(--color-accent);
    box-shadow: 0 0 8px var(--color-accent);
  }.collapsed-cat-icon {
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--color-text-muted);
    transition: color 0.15s ease, transform 0.15s ease;
    pointer-events: none;
  }.collapsed-cat-btn:hover .collapsed-cat-icon, .collapsed-cat-icon.active {
    color: var(--color-accent);
    transform: scale(1.05);
  }/* ── Nested Flyout Menu Panel ─────────────────────────────────────── */ .flyout-menu-panel {
    position: absolute;
    left: calc(100% + 10px);
    top: -4px;
    z-index: 99999;
    min-width: 220px;
    background: var(--color-bg-card, #0f172a);
    border: 1px solid var(--color-active-border);
    border-radius: 10px;
    padding: 6px;
    box-shadow: 0 16px 48px rgba(0, 0, 0, 0.6), 0 0 16px var(--color-accent-glow);
    animation: flyout-appear 0.08s ease-out both;
  }/* Invisible hover bridge to prevent mouseleave when moving across the 10px offset gap */ .flyout-menu-panel::before {
    content: '';
    position: absolute;
    left: -16px;
    top: -8px;
    bottom: -8px;
    width: 18px;
    background: transparent;
  }
@keyframes flyout-appear {from { opacity: 0; }to { opacity: 1; }
}.flyout-arrow {
    position: absolute;
    left: -6px;
    top: 14px;
    width: 10px;
    height: 10px;
    background: var(--color-bg-card);
    border-left: 1px solid var(--color-active-border);
    border-bottom: 1px solid var(--color-active-border);
    transform: rotate(45deg);
  }.flyout-header {
    padding: 6px 10px 8px;
    border-bottom: 1px solid rgba(255, 255, 255, 0.07);
    margin-bottom: 4px;
  }.flyout-title {
    font-size: 10px;
    font-weight: 700;
    color: var(--color-text-muted);
    text-transform: uppercase;
    letter-spacing: 0.06em;
    font-family: var(--font-sans);
  }.flyout-items {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }.flyout-item {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 7px 10px;
    border-radius: 6px;
    background: transparent;
    border: none;
    color: var(--color-text-secondary);
    cursor: pointer;
    width: 100%;
    text-align: left;
    transition: all 0.12s ease;
    font-family: var(--font-sans);
  }.flyout-item:hover {
    background: rgba(0, 218, 243, 0.08);
    color: var(--color-text-primary);
  }.flyout-item.active {
    background: rgba(0, 218, 243, 0.14);
    color: var(--color-accent);
    font-weight: 600;
  }.flyout-item-icon {
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--color-text-muted);
    transition: color 0.12s ease;
    flex-shrink: 0;
  }.flyout-item:hover .flyout-item-icon, .flyout-item-icon.active {
    color: var(--color-accent);
  }.flyout-item-text {
    display: flex;
    flex-direction: column;
    gap: 1px;
    overflow: hidden;
  }.flyout-item-label {
    font-size: 12px;
    line-height: 1.2;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }.flyout-item-desc {
    font-size: 10px;
    color: var(--color-text-muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }/* ── Logo ─────────────────────────────────────────────────────────── */ .sidebar-logo {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 6px 12px;
    overflow: hidden;
    white-space: nowrap;
    flex-shrink: 0;
    width: 100%;
    background: transparent;
    border: none;
    cursor: pointer;
    text-align: left;
    outline: none;
    border-radius: 6px;
    transition: background 0.15s ease;
  }.sidebar-logo:hover {
    background: rgba(0, 218, 243, 0.04);
  }.logo-chevron {
    margin-left: auto;
    color: var(--color-text-muted);
    display: flex;
    align-items: center;
    justify-content: center;
    transition: color 0.15s ease, transform 0.2s ease;
  }.sidebar-logo:hover .logo-chevron {
    color: var(--color-accent);
  }.logo-icon {
    width: 34px;
    height: 34px;
    display: grid;
    place-items: center;
    flex-shrink: 0;
    overflow: hidden;
    border-radius: 10px;
    background: linear-gradient(145deg,
      color-mix(in srgb, var(--color-accent) 78%, #ffffff),
      var(--color-accent) 55%,
      color-mix(in srgb, var(--color-accent) 82%, #000000));
    box-shadow:
      0 4px 12px -4px color-mix(in srgb, var(--color-accent) 55%, transparent),
      inset 0 1px 0 rgba(255, 255, 255, 0.35),
      inset 0 -1px 1px rgba(0, 0, 0, 0.18);
    transition: transform 0.18s ease, box-shadow 0.18s ease;
  }.sidebar-logo:hover .logo-icon {
    transform: translateY(-1px);
    box-shadow:
      0 8px 18px -5px color-mix(in srgb, var(--color-accent) 60%, transparent),
      inset 0 1px 0 rgba(255, 255, 255, 0.4),
      inset 0 -1px 1px rgba(0, 0, 0, 0.18);
  }.logo-img {
    height: 29px;
    width: auto;
    max-width: 30px;
    object-fit: contain;
    filter: drop-shadow(0 1px 1.5px rgba(6, 20, 25, 0.35));
    pointer-events: none;
  }.logo-text {
    display: flex;
    flex-direction: column;
    overflow: hidden;
    animation: sidebarContentFade 0.2s cubic-bezier(0.16, 1, 0.3, 1) both;
  }.logo-chevron {
    animation: sidebarContentFade 0.2s cubic-bezier(0.16, 1, 0.3, 1) both;
  }.logo-title {
    font-size: 13px;
    font-weight: 700;
    color: var(--color-text-primary);
    letter-spacing: -0.01em;
    line-height: 1.2;
  }.logo-version {
    align-self: flex-start;
    margin-top: 3px;
    padding: 1.5px 6px;
    border-radius: 999px;
    background: var(--color-accent-muted);
    color: var(--color-text-accent);
    font-family: var(--font-mono);
    font-size: 9.5px;
    font-weight: 600;
    letter-spacing: 0.05em;
    line-height: 1.35;
    transition: background 0.15s ease, color 0.15s ease;
  }.sidebar-logo:hover .logo-version {
    background: color-mix(in srgb, var(--color-accent) 16%, transparent);
  }.sidebar-divider {
    height: 1px;
    background: linear-gradient(90deg,
      transparent,
      color-mix(in srgb, var(--color-text-primary) 14%, transparent) 18%,
      color-mix(in srgb, var(--color-text-primary) 14%, transparent) 82%,
      transparent);
    margin: 0 2px 8px;
    flex-shrink: 0;
  }/* ── Search ───────────────────────────────────────────────────────── */ .sidebar-search {
    margin: 4px 6px 12px;
    position: relative;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 10px;
    flex-shrink: 0;
    background: var(--color-bg-raised, var(--color-bg-input));
    border-radius: 6px;
    border: 1px solid var(--color-border);
    transition: all 0.18s cubic-bezier(0.4, 0, 0.2, 1);
    animation: sidebarContentFade 0.2s cubic-bezier(0.16, 1, 0.3, 1) both;
  }.sidebar-search:hover {
    border-color: var(--color-border-hover);
  }.sidebar-search:focus-within {
    background: var(--color-bg-card);
    border-color: var(--color-accent);
    box-shadow: 0 0 0 2px var(--color-accent-muted);
  }.sidebar-search input, .sidebar-search input:focus, .sidebar-search input:hover {
    width: 100%;
    background: transparent !important;
    border: none !important;
    box-shadow: none !important;
    backdrop-filter: none !important;
    -webkit-backdrop-filter: none !important;
    padding: 8px 0 !important;
    color: var(--color-text-primary);
    font-size: 12px;
    font-weight: 500;
    outline: none !important;
  }.sidebar-search input::placeholder {
    color: var(--color-text-muted);
    font-weight: 400;
  }.sidebar-search :global(.search-icon) {
    color: var(--color-text-muted);
    flex-shrink: 0;
  }/* Light Mode Sidebar Search Overrides */ :global(html.light-mode) .sidebar-search {
    background: #F1F5F9 !important;
    border: 1px solid #E2E8F0 !important;
    border-radius: 8px !important;
  }:global(html.light-mode) .sidebar-search:hover {
    border-color: #CBD5E1 !important;
    background: #E2E8F0 !important;
  }:global(html.light-mode) .sidebar-search:focus-within {
    background: #FFFFFF !important;
    border-color: #2563EB !important;
    box-shadow: none !important;
  }:global(html.light-mode) .sidebar-search input {
    background: transparent !important;
    border: none !important;
    color: #0F172A !important;
  }:global(html.light-mode) .sidebar-search input::placeholder {
    color: #64748B !important;
  }:global(html.light-mode) .sidebar-search :global(.search-icon) {
    color: #64748B !important;
  }/* ── Grouped nav ──────────────────────────────────────────────────── */ .sidebar-nav {
    display: flex;
    flex-direction: column;
    gap: 1px;
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    overflow-x: hidden;
  }.group-label-btn {
    display: flex;
    align-items: center;
    justify-content: space-between;
    width: 100%;
    padding: 12px 8px 5px;
    background: transparent;
    border: none;
    cursor: pointer;
    text-align: left;
    color: var(--color-text-muted);
    transition: all 0.15s ease;
    flex-shrink: 0;
  }.group-label-btn.active-group {
    color: var(--color-text-primary);
  }.group-label-btn.active-group .group-label {
    font-weight: 800;
    color: var(--color-text-primary);
    text-shadow: 0 0 12px rgba(212, 228, 250, 0.15);
  }.group-label-btn.active-group .group-chevron {
    color: var(--color-accent) !important;
    opacity: 0.95 !important;
  }.group-label-btn:hover {
    color: var(--color-text-secondary);
  }.group-label {
    /* label-caps typography */
    font-size: 10px;
    font-weight: 700;
    letter-spacing: 0.07em;
    text-transform: uppercase;
    white-space: nowrap;
    overflow: hidden;
    flex-shrink: 0;
    font-family: var(--font-sans);
  }.group-chevron {
    display: flex;
    align-items: center;
    justify-content: center;
    transition: transform 0.2s cubic-bezier(0.4, 0, 0.2, 1);
    color: var(--color-text-muted);
    opacity: 0.6;
  }.group-label-btn:hover .group-chevron {
    opacity: 1;
  }.group-chevron.expanded {
    transform: rotate(180deg);
  }.group-items-wrapper {
    display: grid;
    grid-template-rows: 1fr;
    transition: grid-template-rows 0.2s cubic-bezier(0.25, 1, 0.5, 1);
  }.group-items-wrapper.collapsed-anim {
    grid-template-rows: 0fr;
  }.group-items {
    display: flex;
    flex-direction: column;
    gap: 1px;
    overflow: hidden;
    flex-shrink: 0;
  }.group-sep {
    height: 6px;
  }/* ── Nav item ─────────────────────────────────────────────────────── */ .nav-item {
    display: flex;
    align-items: center;
    gap: 9px;
    padding: 7px 8px 7px 18px; /* Slightly indented for layout hierarchy */
    border-radius: 6px;
    border: none;
    background: transparent;
    color: var(--color-text-muted);
    cursor: pointer;
    font-size: 12.5px;
    font-weight: 500;
    font-family: var(--font-sans);
    white-space: nowrap;
    overflow: hidden;
    transition: background 0.15s ease, color 0.15s ease, padding 0.2s ease;
    text-align: left;
    position: relative;
    min-height: 34px;
    width: 100%;
  }.nav-badge {
    margin-left: auto;
    font-size: 10px;
    font-weight: 700;
    padding: 1px 7px;
    border-radius: 999px;
    background: #0284C7;
    color: #FFFFFF !important;
    line-height: 1.3;
    letter-spacing: 0.02em;
    flex-shrink: 0;
    box-shadow: 0 1px 3px rgba(0, 0, 0, 0.25);
  }:global(html.light-mode) .nav-badge {
    background: #2563EB;
    color: #FFFFFF !important;
    box-shadow: 0 1px 3px rgba(37, 99, 235, 0.35);
  }.sidebar.collapsed .nav-item {
    padding: 7px 8px 7px 11px; /* Centered padding for collapsed view */
  }/* Left pill indicator for active state */ .nav-item::before {
    content: '';
    position: absolute;
    left: 0;
    top: 50%;
    transform: translateY(-50%) scaleY(0);
    width: 3px;
    height: 60%;
    border-radius: 0 9999px 9999px 0;
    background: var(--color-accent);
    box-shadow: 0 0 6px var(--color-accent-glow);
    transition: transform 0.2s cubic-bezier(0.16, 1, 0.3, 1),
                opacity 0.2s ease;
    opacity: 0;
  }.nav-item:hover {
    background: rgba(0, 218, 243, 0.06);
    color: var(--color-text-secondary);
  }/* Keyboard focus — shown after Tab from search input */ .nav-item:focus-visible {
    outline: none;
    background: rgba(0, 218, 243, 0.1);
    color: var(--color-accent);
    box-shadow: inset 0 0 0 1.5px rgba(0, 218, 243, 0.45);
  }.nav-item:focus-visible .nav-icon {
    color: var(--color-accent);
  }.nav-item.active {
    background: var(--color-active-bg);
    color: var(--color-accent-soft);
  }.nav-item.active::before {
    transform: translateY(-50%) scaleY(1);
    opacity: 1;
  }.nav-icon {
    width: 16px;
    height: 16px;
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
    color: var(--color-text-muted);
    transition: color 0.15s ease;
  }.nav-icon.active {
    color: var(--color-accent);
  }.nav-label {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
  }/* ── Bottom Settings Profile & Gear (Always Anchored at Bottom) ───── */ .sidebar-settings-anchor {
    position: relative;
    width: 100%;
    margin-top: auto;
    padding: 8px;
    border-top: 1px solid var(--color-sidebar-border);
    background: var(--color-sidebar-bg);
    flex-shrink: 0;
    display: flex;
    justify-content: center;
  }.profile-settings-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    width: 100%;
    padding: 7px 10px;
    border-radius: 10px;
    background: var(--color-bg-card, rgba(255, 255, 255, 0.03));
    border: 1px solid var(--color-border-subtle, rgba(255, 255, 255, 0.06));
    cursor: pointer;
    transition: all 0.18s cubic-bezier(0.16, 1, 0.3, 1);
  }.profile-settings-row:hover {
    background: var(--color-bg-hover);
    border-color: var(--color-border);
    box-shadow: 0 4px 12px rgba(0, 0, 0, 0.1);
  }.profile-info {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
    flex: 1;
  }.avatar-circle {
    position: relative;
    width: 30px;
    height: 30px;
    border-radius: 50%;
    background: linear-gradient(135deg, var(--color-accent) 0%, #2563EB 100%);
    color: #FFFFFF;
    font-size: 13px;
    font-weight: 700;
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
    box-shadow: 0 2px 8px rgba(37, 99, 235, 0.3);
  }.status-dot {
    position: absolute;
    bottom: -1px;
    right: -1px;
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: #10B981;
    border: 2px solid var(--color-sidebar-bg, #0F172A);
  }.profile-text {
    display: flex;
    flex-direction: column;
    gap: 1px;
    min-width: 0;
    flex: 1;
  }.profile-name {
    font-size: 12px;
    font-weight: 600;
    color: var(--color-text-primary);
    line-height: 1.2;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    text-transform: capitalize;
  }.profile-role {
    font-size: 10px;
    font-weight: 500;
    color: var(--color-text-muted);
    line-height: 1.2;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }.gear-btn {
    width: 28px;
    height: 28px;
    border-radius: 6px;
    display: flex;
    align-items: center;
    justify-content: center;
    background: transparent;
    border: none;
    color: var(--color-text-muted);
    cursor: pointer;
    transition: all 0.2s cubic-bezier(0.4, 0, 0.2, 1);
    flex-shrink: 0;
  }.profile-settings-row:hover .gear-btn, .gear-btn:hover {
    color: var(--color-accent);
    background: rgba(0, 218, 243, 0.1);
    transform: rotate(45deg);
  }.collapsed-settings-anchor-btn {
    width: 36px;
    height: 36px;
    border-radius: 8px;
    display: flex;
    align-items: center;
    justify-content: center;
    background: transparent;
    border: none;
    color: var(--color-text-secondary);
    cursor: pointer;
    transition: all 0.15s ease;
  }.collapsed-settings-anchor-btn:hover {
    background: var(--color-bg-hover);
    color: var(--color-accent);
  }/* Light Mode Profile Settings Card Overrides */ :global(html.light-mode) .profile-settings-row {
    background: #F8FAFC !important;
    border: 1px solid #E2E8F0 !important;
  }:global(html.light-mode) .profile-settings-row:hover {
    background: #F1F5F9 !important;
    border-color: #CBD5E1 !important;
  }:global(html.light-mode) .status-dot {
    border-color: #FFFFFF !important;
  }</style>
