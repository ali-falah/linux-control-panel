<script lang="ts">
  import Table from '../../components/ui/Table.svelte';
  import KebabMenu from '../../components/KebabMenu.svelte';
  import { tableFeatures } from '../../actions/tableFeatures';
  import { uiStore } from '../../stores/ui.svelte.ts';
  import { bootEnableState } from '../../utils/serviceUnits';
  import { ariaSort, sortIndicator } from './tableSort';
  import type { ServiceAction, ServiceUnit } from './types';
  import {
    Clock, FileText, GitFork, Lock, Play, RefreshCw, RotateCcw, Settings, ShieldAlert,
    ShieldBan, ShieldCheck, Square, Unlock,
  } from '@lucide/svelte';

  let {
    units,
    selectedUnit,
    highlightedUnit,
    actionInProgress,
    sortKey,
    sortAsc,
    onsort,
    onunitcontextmenu,
    onaction,
    onopenlogs,
    onopendependencies,
    onopeneditor,
  }: {
    units: ServiceUnit[];
    selectedUnit: ServiceUnit | null;
    highlightedUnit: string | null;
    actionInProgress: string | null;
    sortKey: 'name' | 'state' | 'file';
    sortAsc: boolean;
    onsort: (key: 'name' | 'state' | 'file') => void;
    onunitcontextmenu: (e: MouseEvent, unit: ServiceUnit) => void;
    onaction: (unit: ServiceUnit, action: ServiceAction) => void;
    onopenlogs: (unit: ServiceUnit) => void;
    onopendependencies: (unit: ServiceUnit) => void;
    onopeneditor: (unit: ServiceUnit) => void;
  } = $props();

  function activeStateBadge(state: string): string {
    switch (state) {
      case 'active': return 'badge-success';
      case 'failed': return 'badge-error';
      case 'activating': case 'deactivating': return 'badge-warning';
      default: return 'badge-muted';
    }
  }
</script>

<Table tableAction={tableFeatures} actionParams={{ sortable: false }}>
  <thead>
    <tr>
      <th aria-sort={ariaSort('name', sortKey, sortAsc)}>
        <button type="button" class="th-sort-btn" onclick={() => onsort('name')}>
          Service {sortIndicator('name', sortKey, sortAsc)}
        </button>
      </th>
      <th aria-sort={ariaSort('state', sortKey, sortAsc)}>
        <button type="button" class="th-sort-btn" onclick={() => onsort('state')}>
          State {sortIndicator('state', sortKey, sortAsc)}
        </button>
      </th>
      <th aria-sort={ariaSort('file', sortKey, sortAsc)}>
        <button type="button" class="th-sort-btn" onclick={() => onsort('file')}>
          Unit File {sortIndicator('file', sortKey, sortAsc)}
        </button>
      </th>
      <th>Actions</th>
    </tr>
  </thead>
  <tbody>
    {#each units as unit (unit.name)}
      <tr class:selected-unit={highlightedUnit === unit.name || selectedUnit?.name === unit.name} oncontextmenu={(e) => onunitcontextmenu(e, unit)}>
        <td style="min-width:240px">
          <div style="display:flex; align-items:center; gap:6px;">
            <span style="font-weight:600;color:var(--color-text-primary);font-family:var(--font-mono);font-size:12px">{unit.name}</span>
            {#if unit.is_protected}
              {#if unit.protection_level === 'critical'}
                <span class="protection-badge critical" title={unit.protection_reason || 'Critical operating system core component. Destructive actions are strictly locked.'}>
                  <ShieldAlert size={10} /> Core
                </span>
              {:else}
                <span class="protection-badge essential" title={unit.protection_reason || 'Essential infrastructure service. Guarded against masking or disabling.'}>
                  <ShieldCheck size={10} /> Protected
                </span>
              {/if}
            {/if}
          </div>
          {#if unit.description}
            <div style="font-size:11px;color:var(--color-text-muted);white-space:nowrap;overflow:hidden;text-overflow:ellipsis;max-width:240px">{unit.description}</div>
          {/if}
        </td>
        <td>
          <span class="badge {activeStateBadge(unit.active_state)}">{unit.active_state}</span>
          <div style="font-size:10px;color:var(--color-text-muted);margin-top:2px">{unit.sub_state}</div>
        </td>
        <td>
          {#if unit.unit_file_state}
            <span class="badge {(unit.unit_file_state === 'enabled' || unit.unit_file_state === 'enabled-runtime') ? 'badge-success' : (unit.unit_file_state === 'masked' || unit.unit_file_state === 'masked-runtime') ? 'badge-error' : 'badge-muted'}">
              {unit.unit_file_state}
            </span>
          {:else}
            <span class="badge badge-muted">—</span>
          {/if}
        </td>
        <td style="width: 140px;">
          <div style="display:flex;gap:8px; align-items:center">
            {#if actionInProgress?.startsWith(`${unit.name}-`)}
              <button class="action-btn" disabled title="Processing action…">
                <RefreshCw size={13} class="animate-spin-slow" style="color:var(--color-accent)" />
              </button>
            {:else if unit.active_state !== 'active'}
              <button class="action-btn action-start" onclick={() => onaction(unit, 'start')} title="Start" disabled={!!actionInProgress}><Play size={14}/></button>
            {:else}
              <button
                class="action-btn action-stop"
                onclick={() => onaction(unit, 'stop')}
                title={unit.protection_level === 'critical' ? 'Cannot stop critical system unit' : 'Stop'}
                disabled={unit.protection_level === 'critical' || !!actionInProgress}
                style={unit.protection_level === 'critical' ? 'opacity: 0.4; cursor: not-allowed;' : ''}
              >
                <Square size={14}/>
              </button>
              <button class="action-btn action-restart" onclick={() => onaction(unit, 'restart')} title="Restart" disabled={!!actionInProgress}><RotateCcw size={14}/></button>
            {/if}
            <KebabMenu align="right">
              <button role="menuitem" class="menu-item text-info" onclick={() => onopenlogs(unit)}>
                <FileText size={14} /> View Inline Logs
              </button>
              <button role="menuitem" class="menu-item text-info" onclick={() => uiStore.jumpToJournalService(unit.name)}>
                <FileText size={14} /> Open in Journal Logs ↗
              </button>
              <button role="menuitem" class="menu-item text-accent" onclick={() => onopendependencies(unit)}>
                <GitFork size={14} /> Inspect Dependencies
              </button>
              <button role="menuitem" class="menu-item text-warning" onclick={() => onopeneditor(unit)}>
                <Settings size={14} /> Edit Unit Override
              </button>
              <div style="height:1px; background:color-mix(in srgb, var(--color-text-muted) 35%, transparent); margin:4px 0;"></div>
              {#if bootEnableState(unit.unit_file_state) === 'unavailable'}
                <button
                  role="menuitem"
                  class="menu-item"
                  disabled
                  title="This unit cannot be enabled at boot (masked, static, generated, or indirect)"
                >
                  <ShieldBan size={14} /> {(unit.unit_file_state === 'masked' || unit.unit_file_state === 'masked-runtime') ? 'Unmask First to Enable at Boot' : 'Boot Autostart Unavailable'}
                </button>
              {:else if bootEnableState(unit.unit_file_state) === 'enabled-runtime'}
                <button
                  role="menuitem"
                  class="menu-item"
                  disabled
                  title="This unit is enabled for the current boot only; it will not start automatically after a reboot"
                >
                  <Clock size={14} /> Enabled for This Boot Only
                </button>
              {:else if bootEnableState(unit.unit_file_state) === 'enabled'}
                <button
                  role="menuitem"
                  class="menu-item text-warning"
                  onclick={() => onaction(unit, 'disable')}
                  disabled={unit.is_protected || !!actionInProgress}
                  title={unit.is_protected ? 'Protected system service cannot be disabled' : ''}
                >
                  <ShieldBan size={14} /> {unit.is_protected ? 'Disable at Boot (locked)' : 'Disable at Boot'}
                </button>
              {:else}
                <button
                  role="menuitem"
                  class="menu-item text-success"
                  onclick={() => onaction(unit, 'enable')}
                  disabled={!!actionInProgress}
                >
                  <ShieldCheck size={14} /> Enable at Boot
                </button>
              {/if}
              {#if unit.unit_file_state === 'masked' || unit.unit_file_state === 'masked-runtime'}
                <button
                  role="menuitem"
                  class="menu-item text-success"
                  onclick={() => onaction(unit, 'unmask')}
                  disabled={!!actionInProgress}
                >
                  <Unlock size={14} /> Unmask Service
                </button>
              {:else}
                <button
                  role="menuitem"
                  class="menu-item danger"
                  onclick={() => onaction(unit, 'mask')}
                  disabled={unit.is_protected || !!actionInProgress}
                  title={unit.is_protected ? 'Protected system service cannot be masked' : ''}
                >
                  <Lock size={14} /> {unit.is_protected ? 'Mask Service (locked)' : 'Mask Service Unit'}
                </button>
              {/if}
            </KebabMenu>
          </div>
        </td>
      </tr>
    {/each}
  </tbody>
</Table>

<style>
  .action-btn.action-start:hover:not(:disabled) {
    background: var(--color-success-muted);
    color: var(--color-success);
  }
  .action-btn.action-stop:hover:not(:disabled) {
    background: var(--color-error-muted);
    color: var(--color-error);
  }
  .action-btn.action-restart:hover:not(:disabled) {
    background: var(--color-warning-muted);
    color: var(--color-warning);
  }
  .selected-unit {
    background: var(--color-active-bg) !important;
  }
  .protection-badge {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    padding: 1px 5px;
    border-radius: 4px;
    font-size: 9.5px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    flex-shrink: 0;
  }
  .protection-badge.critical {
    background: rgba(239, 68, 68, 0.14);
    color: #f87171;
    border: 1px solid rgba(239, 68, 68, 0.3);
  }
  .protection-badge.essential {
    background: rgba(0, 218, 243, 0.12);
    color: var(--color-accent);
    border: 1px solid rgba(0, 218, 243, 0.3);
  }
</style>
