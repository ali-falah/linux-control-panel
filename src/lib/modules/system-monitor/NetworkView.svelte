<script lang="ts">
  import { Skull, TerminalSquare, Wifi } from '@lucide/svelte';
  import KebabMenu from '../../components/KebabMenu.svelte';
  import Badge from '../../components/ui/Badge.svelte';
  import Button from '../../components/ui/Button.svelte';
  import Card from '../../components/ui/Card.svelte';
  import FilterChips, { type FilterOption } from '../../components/ui/FilterChips.svelte';
  import Table from '../../components/ui/Table.svelte';
  import { tableFeatures } from '../../actions/tableFeatures';
  import { formatMonitorSpeed } from '../../utils/monitorFormat';
  import { PROCESS_PERMISSION_HINT } from './constants';
  import type {
    ActiveConnectionInfo,
    ConnectionFilter,
    ConnectionSortKey,
    NetworkInterfaceInfo,
    NetworkSpeed,
    NetworkTrafficInfo,
  } from './types';

  let {
    networkError,
    shownInterfaces,
    networkInterfaces,
    networkSpeeds,
    filteredConnections,
    connFilter = $bindable('all'),
    connFilterOptions,
    connSearch = $bindable(''),
    connSortKey,
    connSortAsc,
    onretry,
    onsort,
    onopenconnection,
    oncontextmenu,
    canSignalPid,
    onkillprocess,
  }: {
    networkError: string | null;
    shownInterfaces: NetworkTrafficInfo[];
    networkInterfaces: NetworkInterfaceInfo[];
    networkSpeeds: Record<string, NetworkSpeed>;
    filteredConnections: ActiveConnectionInfo[];
    connFilter?: ConnectionFilter;
    connFilterOptions: FilterOption<ConnectionFilter>[];
    connSearch?: string;
    connSortKey: ConnectionSortKey | null;
    connSortAsc: boolean;
    onretry: () => void;
    onsort: (key: ConnectionSortKey) => void;
    onopenconnection: (conn: ActiveConnectionInfo) => void;
    oncontextmenu: (e: MouseEvent, conn: ActiveConnectionInfo) => void;
    canSignalPid: (pid?: number | null) => boolean;
    onkillprocess: (pid: number, name: string) => void;
  } = $props();

  function connectionStateVariant(state: string): 'success' | 'warning' | 'info' | 'muted' {
    const value = (state || '').toUpperCase();
    if (value.includes('LISTEN')) return 'warning';
    if (value.includes('ESTAB')) return 'success';
    if (value.includes('CLOSE') || value.includes('TIME') || value.includes('FIN')) return 'muted';
    return 'info';
  }

  function interfaceMeta(name: string) {
    return networkInterfaces.find((iface) => iface.name === name);
  }

  function formatEndpoint(host?: string | null, port?: number | null) {
    if (!host) return '—';
    const formatted = host.includes(':') && !host.startsWith('[') ? `[${host}]` : host;
    return port != null ? `${formatted}:${port}` : formatted;
  }
</script>

{#if networkError}
  <div class="monitor-load-error" style="flex:0 0 auto;" role="alert">
    <span>Showing the last connections. Refresh failed: {networkError}</span>
    <Button variant="outline" size="sm" onclick={onretry}>Retry</Button>
  </div>
{/if}
<div class="network-grid">
  <!-- Network & Connections -->
  <Card title="Network & Connections" icon={Wifi} class="monitor-panel" style="display: flex; flex-direction: column; height: 100%; min-height: 0;">
    {#snippet headerActions()}
      <div class="iface-strip">
        {#each shownInterfaces as iface}
          {@const meta = interfaceMeta(iface.interface)}
          <span
            class="iface-chip"
            title={`${iface.interface}${meta?.ip4 ? ` · ${meta.ip4}` : meta?.ip6 ? ` · ${meta.ip6}` : ''}`}
          >
            <span class="iface-dot"></span>
            <span class="iface-name">{iface.interface}</span>
            {#if meta?.ip4 || meta?.ip6}
              <span class="iface-ip">{meta.ip4 || meta.ip6}</span>
            {/if}
            <span class="iface-rates">
              <span title="Download">↓ {formatMonitorSpeed(networkSpeeds[iface.interface]?.rxSpeed || 0)}</span>
              <span title="Upload">↑ {formatMonitorSpeed(networkSpeeds[iface.interface]?.txSpeed || 0)}</span>
            </span>
          </span>
        {/each}
        {#if shownInterfaces.length === 0}
          <span class="iface-empty">No active interfaces</span>
        {/if}
      </div>
    {/snippet}
    <div style="display:flex; flex-direction:column; flex:1; min-height:0; gap:8px;">
      <div class="network-toolbar">
        <h4 style="margin: 0; font-size: 12px; color: var(--color-text-secondary); font-weight: 600; white-space: nowrap; flex-shrink: 0;">
          Connections
        </h4>

        <div class="conn-search">
          <input
            type="text"
            placeholder="Search IP, port, PID, process…"
            aria-label="Search connections by IP, port, PID, or process"
            bind:value={connSearch}
          />
        </div>

        <FilterChips
          options={connFilterOptions}
          bind:value={connFilter}
          label="Filter connections"
          style="flex-shrink:0;"
        />
        <span class="network-count">
          {filteredConnections.length} shown
        </span>
      </div>

      <div style="flex: 1; min-height: 0; display: flex; flex-direction: column; overflow: hidden; border: 1px solid var(--color-border); border-radius: 8px;">
        <Table
          tableAction={tableFeatures}
          actionParams={{ sortable: false }}
          class="active-conn-table"
          style="flex: 1; min-height: 0; overflow-y: auto;"
        >
          <thead>
            <tr>
              <th class="sortable-th" onclick={() => onsort('protocol')}>
                <div class="th-content">Proto <span class="th-sort-icon">{connSortKey === 'protocol' ? (connSortAsc ? '↑' : '↓') : '↕'}</span></div>
              </th>
              <th class="sortable-th" onclick={() => onsort('local')}>
                <div class="th-content">Local <span class="th-sort-icon">{connSortKey === 'local' ? (connSortAsc ? '↑' : '↓') : '↕'}</span></div>
              </th>
              <th class="sortable-th" onclick={() => onsort('remote')}>
                <div class="th-content">Remote <span class="th-sort-icon">{connSortKey === 'remote' ? (connSortAsc ? '↑' : '↓') : '↕'}</span></div>
              </th>
              <th class="sortable-th" onclick={() => onsort('state')}>
                <div class="th-content">State <span class="th-sort-icon">{connSortKey === 'state' ? (connSortAsc ? '↑' : '↓') : '↕'}</span></div>
              </th>
              <th class="sortable-th" onclick={() => onsort('pid')}>
                <div class="th-content">PID <span class="th-sort-icon">{connSortKey === 'pid' ? (connSortAsc ? '↑' : '↓') : '↕'}</span></div>
              </th>
              <th class="sortable-th" onclick={() => onsort('process')}>
                <div class="th-content">Process <span class="th-sort-icon">{connSortKey === 'process' ? (connSortAsc ? '↑' : '↓') : '↕'}</span></div>
              </th>
              <th class="col-actions" aria-label="Actions"></th>
            </tr>
          </thead>
          <tbody>
            {#each filteredConnections as conn (conn.protocol + conn.local_address + conn.remote_address + (conn.pid ?? ''))}
              {@const isListen = conn.state && conn.state.toLowerCase().includes('listen')}
              <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
              <tr
                tabindex="0"
                style="border-bottom:1px solid var(--color-border-subtle); cursor: pointer; background: {isListen ? 'rgba(245, 158, 11, 0.04)' : 'transparent'};"
                onclick={() => onopenconnection(conn)}
                oncontextmenu={(e) => oncontextmenu(e, conn)}
                onkeydown={(event) => {
                  if (event.key === 'Enter' || event.key === ' ') {
                    event.preventDefault();
                    onopenconnection(conn);
                  }
                }}
              >
                <td style="padding:6px; color:var(--color-text-primary); font-family:var(--font-mono); font-size:11px;">{conn.protocol}</td>
                <td style="padding:6px; color:var(--color-text-primary); word-break:break-all; font-family:var(--font-mono); font-size:11px;" title={conn.local_address}>
                  {formatEndpoint(conn.local_host, conn.local_port)}
                </td>
                <td style="padding:6px; color:var(--color-text-primary); word-break:break-all; font-family:var(--font-mono); font-size:11px;" title={conn.remote_address}>
                  {formatEndpoint(conn.remote_host, conn.remote_port)}
                </td>
                <td style="padding:6px;">
                  <Badge variant={connectionStateVariant(conn.state)}>{conn.state}</Badge>
                </td>
                <td style="padding:6px; color:var(--color-text-muted); font-family:var(--font-mono); font-size:11px;">{conn.pid || '-'}</td>
                <td style="padding:6px; color:var(--color-text-secondary); font-size:11px;">
                  {#if conn.process_name && conn.process_name !== 'N/A'}
                    {conn.process_name}
                  {:else}
                    <span style="color:var(--color-text-muted);" title="The socket owner is only visible with administrator access">—</span>
                  {/if}
                </td>
                <td style="padding:6px; text-align:right;" onclick={(e) => e.stopPropagation()}>
                  <KebabMenu align="right">
                    <button
                      class="menu-item"
                      onclick={() => onopenconnection(conn)}
                    >
                      <TerminalSquare size={14} style="color: var(--color-info);" />
                      Show Details
                    </button>
                    {#if conn.pid}
                      <button
                        class="menu-item danger"
                        disabled={!canSignalPid(conn.pid)}
                        title={canSignalPid(conn.pid)
                          ? 'Terminate the owning process'
                          : PROCESS_PERMISSION_HINT}
                        onclick={() => onkillprocess(conn.pid!, conn.process_name)}
                      >
                        <Skull size={14} style="color: var(--color-error);" />
                        Kill Process
                      </button>
                    {/if}
                  </KebabMenu>
                </td>
              </tr>
            {/each}
            {#if filteredConnections.length === 0}
              <tr>
                <td colspan="7" style="padding:16px; text-align:center; color:var(--color-text-muted); font-size:12px;">
                  No connections match the selected filter.
                </td>
              </tr>
            {/if}
          </tbody>
        </Table>
      </div>
    </div>
  </Card>
</div>

<style>
  .sortable-th {
    cursor: pointer;
    user-select: none;
    transition: background 0.15s ease, color 0.15s ease;
  }
  .sortable-th:hover {
    color: var(--color-accent) !important;
  }
  :global(html.light-mode) .sortable-th:hover {
    color: #2563EB !important;
  }
  .th-content {
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }
  .th-sort-icon {
    font-size: 11px;
    opacity: 0.6;
    color: var(--color-accent);
  }
  :global(html.light-mode) .th-sort-icon {
    color: #2563EB;
  }
  /* Interface speeds sit in the card header as compact chips. */
  .iface-strip {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 6px;
    flex-wrap: wrap;
    min-width: 0;
  }
  .iface-chip {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 26px;
    padding: 0 8px;
    background: var(--color-bg-input);
    border: 1px solid var(--color-border);
    border-radius: 6px;
    font-family: var(--font-mono);
    font-size: 10px;
    color: var(--color-text-secondary);
    white-space: nowrap;
    max-width: 100%;
  }
  .iface-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--color-success);
    flex-shrink: 0;
  }
  .iface-name {
    font-weight: 600;
    font-size: 11px;
    color: var(--color-text-primary);
  }
  .iface-ip {
    color: var(--color-text-muted);
    font-size: 9.5px;
  }
  .iface-rates {
    display: flex;
    align-items: center;
    gap: 6px;
    color: var(--color-accent);
    font-size: 9.5px;
  }
  .iface-rates span {
    white-space: nowrap;
  }
  .iface-empty {
    font-size: 11px;
    color: var(--color-text-muted);
    font-style: italic;
  }
  .network-toolbar {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
    row-gap: 6px;
    flex-shrink: 0;
  }
  .conn-search {
    flex: 1 1 220px;
    min-width: 160px;
    max-width: 340px;
  }
  .conn-search input {
    width: 100%;
    background: var(--color-bg-surface);
    border: 1px solid var(--color-border);
    padding: 5px 10px;
    border-radius: 6px;
    font-size: 11px;
    color: var(--color-text-primary);
    outline: none;
    transition: border-color 0.2s;
  }
  .conn-search input:focus {
    border-color: var(--color-accent);
  }
  .network-count {
    margin-left: auto;
    font-family: var(--font-mono);
    font-size: 11px;
    color: var(--color-text-muted);
    white-space: nowrap;
    flex-shrink: 0;
  }
  .network-grid {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .network-grid :global(.monitor-panel) {
    flex: 1;
    min-height: 0;
  }
  :global(.active-conn-table table thead th) {
    position: sticky;
    top: 0;
    z-index: 10;
    background: var(--color-bg-card);
  }
  /* Leave the floating density pills room over the empty Actions header. */
  :global(.active-conn-table th:last-child),
  :global(.active-conn-table td:last-child) {
    width: 84px;
  }
</style>
