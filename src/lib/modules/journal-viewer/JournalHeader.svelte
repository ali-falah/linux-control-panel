<script lang="ts">
  import { RefreshCw, Download, ChevronDown, Eraser } from '@lucide/svelte';
  import PageHeader from '../../components/PageHeader.svelte';
  import TabGroup from '../../components/ui/TabGroup.svelte';
  import Button from '../../components/ui/Button.svelte';
  import ContextMenu, { type ContextMenuItem } from '../../components/ui/ContextMenu.svelte';

  interface HeaderTab {
    id: string;
    label: string;
    count?: number;
  }

  let {
    activeTab = $bindable('journal'),
    tabs,
    loading,
    onTabChange,
    onRefresh,
    onClear,
    exportMenuItems,
  }: {
    activeTab?: string;
    tabs: HeaderTab[];
    loading: boolean;
    onTabChange: (tabId: string) => void;
    onRefresh: () => void;
    onClear: () => void;
    exportMenuItems: ContextMenuItem[];
  } = $props();

  let showExportMenu = $state(false);
  let exportTriggerRef = $state<HTMLButtonElement | null>(null);
  let exportMenuPos = $state({ x: 0, y: 0 });

  function toggleExportMenu() {
    if (exportTriggerRef) {
      const rect = exportTriggerRef.getBoundingClientRect();
      exportMenuPos = { x: rect.left, y: rect.bottom + 6 };
    }
    showExportMenu = !showExportMenu;
  }
</script>

<PageHeader
  title="Journal Logs"
  subtitle="Live systemd journal, authentication, audit, and runtime-threat events"
 
>
  <TabGroup tabs={tabs} bind:activeTab onchange={onTabChange} size="sm" class="header-tabs" />
  <button
    class="header-refresh-btn"
    onclick={onRefresh}
    disabled={loading}
    title="Refresh the active tab"
    aria-label="Refresh the active tab"
  >
    <RefreshCw size={13} class={loading ? 'animate-spin-slow' : ''} />
  </button>

  <div class="export-dropdown-container">
    <button
      type="button"
      class="export-action-btn"
      bind:this={exportTriggerRef}
      onclick={toggleExportMenu}
      title="Export logs (Text, JSON, with option to open folder)"
      aria-label="Export logs"
      aria-haspopup="menu"
      aria-expanded={showExportMenu}
    >
      <Download size={13} />
      <ChevronDown size={11} style="opacity:0.7; margin-left:1px;" />
    </button>

    <ContextMenu
      bind:isOpen={showExportMenu}
      x={exportMenuPos.x}
      y={exportMenuPos.y}
      title="Export"
      minWidth="230px"
      items={exportMenuItems}
    />
  </div>

  <Button
    variant="ghost"
    size="sm"
    onclick={onClear}
    title="Clear loaded results"
    aria-label="Clear loaded log entries"
  >
    <Eraser size={14} />
  </Button>
</PageHeader>

<style>
  /* Export Dropdown Menu */
  .export-dropdown-container {
    position: relative;
    display: inline-flex;
  }
</style>
