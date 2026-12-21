<script lang="ts">
  import { onMount } from 'svelte';
  import { 
    Activity, Globe, RefreshCw, Server, Hash, Network, Plus, ArrowLeft, Save, Trash2,
    Play, Square, FileUp, ShieldCheck, ShieldAlert, Key, Link, AlertTriangle, CheckCircle2,
    XCircle, Info, Sliders, Zap, Check, Copy, Sparkles, Cpu, Laptop, Radio, ExternalLink,
    AlertCircle, CornerDownRight, CheckCheck, HelpCircle, MoreHorizontal, Power, Pencil, Search
  } from '@lucide/svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { open } from '@tauri-apps/plugin-dialog';
  import { statusStore } from '../../stores/status.svelte.ts';
  import { uiStore } from '../../stores/ui.svelte.ts';
  import PageHeader from '../../components/PageHeader.svelte';
  import SideDrawer from '../../components/SideDrawer.svelte';
  import Button from '../../components/ui/Button.svelte';
  import Select from '../../components/ui/Select.svelte';
  import Input from '../../components/ui/Input.svelte';
  import Badge from '../../components/ui/Badge.svelte';
  import EmptyState from '../../components/ui/EmptyState.svelte';
  import SearchBar from '../../components/ui/SearchBar.svelte';
  import Toggle from '../../components/ui/Toggle.svelte';
  import FilterChips from '../../components/ui/FilterChips.svelte';
  import ContextMenu, { type ContextMenuItem } from '../../components/ui/ContextMenu.svelte';
  import { 
    validateIpv4WithCidr, 
    validateGateway, 
    validateDnsServers,
    validateIpv6DnsServers,
    validateIpv6Address,
    COMMON_SUBNET_MASKS, 
    POPULAR_DNS_PRESETS,
    cidrToSubnetMask,
    subnetMaskToCidr,
    type Ipv4ValidationResult,
    type GatewayValidationResult,
    type DnsValidationResult,
    type Ipv6ValidationResult
  } from '../../utils/networkCalc';

  let { activeTab = $bindable(), connectVpn, connectionFilter = $bindable(), connectionStatusFilter = $bindable(), connectionStatusOptions, connections, copyText, deleteConnection, disconnectVpn, dnsInfo, editConnection, filteredConnections, filteredInterfaces, filteredVpnProfiles, importVpnFile, interfaceFilter = $bindable(), interfaces, isLoopbackConnection, isLoopbackInterface, loadData, loadError, loading, loadingVpn, openConnectionMenu, openInterfaceMenu, setInterfaceState, showVpnDrawer = $bindable(), vpnBusyUuid, vpnFilter = $bindable(), vpnProfiles, vpnProtocolLabel }: any = $props();
</script>

    <!-- ══════════════════════════════════════════════════════════════════════════
         MAIN NAVIGATION TABS
         ══════════════════════════════════════════════════════════════════════════ -->
    <div class="controls-row">
      <div class="tab-bar">
        <button class="tab-btn { activeTab === 'interfaces' ? 'active' : '' }" onclick={() => activeTab = 'interfaces'}>
          <Activity size={14} style="margin-right:6px" /> Physical Adapters
        </button>
        <button class="tab-btn { activeTab === 'connections' ? 'active' : '' }" onclick={() => activeTab = 'connections'}>
          <Network size={14} style="margin-right:6px" /> Connections ({connections.length})
        </button>
        <button class="tab-btn { activeTab === 'vpn' ? 'active' : '' }" onclick={() => activeTab = 'vpn'}>
          <Key size={14} style="margin-right:6px" /> VPN Profiles ({vpnProfiles.length})
        </button>
        <button class="tab-btn { activeTab === 'dns' ? 'active' : '' }" onclick={() => activeTab = 'dns'}>
          <Globe size={14} style="margin-right:6px" /> Global DNS
        </button>
      </div>

      <div class="tab-actions">
        <button class="header-refresh-btn" onclick={loadData} disabled={loading}>
          <RefreshCw size={13} class={loading ? 'animate-spin-slow' : ''} /> Refresh
        </button>
        {#if activeTab === 'connections'}
          <Button variant="primary" class="btn-sm" onclick={() => editConnection('')}>
            <Plus size={13}/> Add Connection
          </Button>
        {:else if activeTab === 'vpn'}
          <Button variant="outline" class="btn-sm" onclick={importVpnFile}>
            <FileUp size={13} style="margin-right:4px;" /> Import Profile
          </Button>
          <Button variant="primary" class="btn-sm" onclick={() => showVpnDrawer = true}>
            <Plus size={13} style="margin-right:4px;" /> Create VPN
          </Button>
        {/if}
      </div>
    </div>

    <div class="module-content-scroll" style="display:flex; flex-direction:column; gap:24px;">
      {#if loading}
        <div class="network-loading" style="display:flex;align-items:center;justify-content:center;padding:40px;color:var(--color-text-muted);gap:10px;">
          <RefreshCw size={24} class="animate-spin-slow" />
          <span>Loading network information…</span>
        </div>
      {:else if loadError}
        <EmptyState
          icon={AlertCircle}
          title="Network information unavailable"
          description={loadError}
          actionLabel="Try again"
          onAction={loadData}
        />
      {:else if activeTab === 'interfaces'}
        <div class="sub-toolbar">
          <div class="sub-toolbar-left">
            <SearchBar
              bind:value={interfaceFilter}
              placeholder="Search interfaces, MAC, IP, type…"
              count={interfaceFilter ? filteredInterfaces.length : undefined}
              style="width: 300px; max-width: 100%;"
            />
          </div>
          <span class="toolbar-count">
            {filteredInterfaces.length === interfaces.length
              ? `${interfaces.length} interface${interfaces.length === 1 ? '' : 's'}`
              : `${filteredInterfaces.length} of ${interfaces.length}`}
          </span>
        </div>

        {#if filteredInterfaces.length === 0}
          <EmptyState
            icon={Network}
            title={interfaces.length === 0 ? 'No network interfaces' : 'No matching interfaces'}
            description={interfaces.length === 0 ? 'No network interfaces were reported by ip.' : 'Try a different search term.'}
            actionLabel={interfaces.length === 0 ? 'Refresh' : 'Clear search'}
            onAction={() => (interfaces.length === 0 ? loadData() : (interfaceFilter = ''))}
          />
        {:else}
          <div class="interface-grid">
            {#each filteredInterfaces as iface (iface.ifindex)}
              {@const loopback = isLoopbackInterface(iface.ifname)}
              <div
                class="card interface-card"
                role="group"
                aria-label="Interface {iface.ifname}"
                oncontextmenu={(e) => openInterfaceMenu(e, iface)}
              >
                <div class="card-head">
                  <div class="card-head-left">
                    <span class="card-icon"><Hash size={15} /></span>
                    <span class="card-title">{iface.ifname}</span>
                    {#if loopback}<Badge variant="info">loopback</Badge>{/if}
                  </div>
                  <div class="card-head-right">
                    <span class="badge {iface.operstate === 'UP' ? 'badge-success' : (iface.operstate === 'UNKNOWN' ? 'badge-warning' : 'badge-muted')}">
                      {iface.operstate}
                    </span>
                    <button
                      type="button"
                      class="row-menu-btn"
                      onclick={(e) => { e.stopPropagation(); openInterfaceMenu(e, iface); }}
                      title="Interface actions"
                      aria-label="Interface actions for {iface.ifname}"
                    >
                      <MoreHorizontal size={15} />
                    </button>
                  </div>
                </div>

                <div class="card-kv-list">
                  <div class="card-kv">
                    <span>MAC address</span>
                    <span class="mono-value">{iface.address === '00:00:00:00:00:00' ? 'N/A' : iface.address}</span>
                  </div>
                  <div class="card-kv">
                    <span>MTU</span>
                    <span class="mono-value">{iface.mtu}</span>
                  </div>
                  <div class="card-kv">
                    <span>Type</span>
                    <span class="mono-value">{iface.link_type}</span>
                  </div>
                </div>

                {#if iface.addr_info && iface.addr_info.length > 0}
                  <div class="card-address-list">
                    {#each iface.addr_info as addr}
                      <div class="address-row">
                        <span class="addr-family">{addr.family}</span>
                        <span class="addr-value">{addr.local}/{addr.prefixlen}</span>
                      </div>
                    {/each}
                  </div>
                {:else}
                  <div class="card-empty-note">No IP addresses assigned</div>
                {/if}

                <div class="card-actions-row">
                  <Button
                    variant="outline"
                    size="sm"
                    disabled={loopback}
                    onclick={() => setInterfaceState(iface.ifname, iface.operstate !== 'UP')}
                    title={loopback ? 'Loopback is protected' : 'Change interface state'}
                  >
                    <Power size={12} />
                    {iface.operstate === 'UP' ? 'Disable' : 'Enable'}
                  </Button>
                </div>
              </div>
            {/each}
          </div>
        {/if}
      {:else if activeTab === 'connections'}
        <div class="sub-toolbar">
          <div class="sub-toolbar-left">
            <SearchBar
              bind:value={connectionFilter}
              placeholder="Search profiles, UUID, type, device…"
              count={connectionFilter || connectionStatusFilter !== 'all' ? filteredConnections.length : undefined}
              style="width: 300px; max-width: 100%;"
            />
            <FilterChips
              options={connectionStatusOptions}
              bind:value={connectionStatusFilter}
              label="Filter connections by state"
            />
          </div>
          <span class="toolbar-count">
            {filteredConnections.length === connections.length
              ? `${connections.length} profile${connections.length === 1 ? '' : 's'}`
              : `${filteredConnections.length} of ${connections.length}`}
          </span>
        </div>

        {#if connections.length === 0}
          <EmptyState
            icon={Network}
            title="No connection profiles"
            description="Create a wired connection profile to configure addressing manually."
            actionLabel="Add connection"
            onAction={() => editConnection('')}
          />
        {:else if filteredConnections.length === 0}
          <EmptyState
            icon={Search}
            title="No matching profiles"
            description="No connection profiles match the current search and state filter."
            actionLabel="Clear filters"
            onAction={() => { connectionFilter = ''; connectionStatusFilter = 'all'; }}
          />
        {:else}
          <div class="connection-grid">
            {#each filteredConnections as conn (conn.uuid)}
              {@const loopback = isLoopbackConnection(conn)}
              <div
                class="card connection-card"
                tabindex="0"
                role="button"
                onclick={() => editConnection(conn.uuid)}
                onkeydown={(e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); editConnection(conn.uuid); } }}
                oncontextmenu={(e) => openConnectionMenu(e, conn)}
              >
                <div class="card-head">
                  <div class="card-head-left">
                    <span class="card-icon"><Network size={15} /></span>
                    <span class="card-title">{conn.name}</span>
                    {#if loopback}<Badge variant="info">loopback</Badge>{/if}
                  </div>
                  <div class="card-head-right">
                    <span class="badge {conn.state === 'activated' ? 'badge-success' : 'badge-muted'}">{conn.state || 'inactive'}</span>
                    <button
                      type="button"
                      class="row-menu-btn"
                      onclick={(e) => { e.stopPropagation(); openConnectionMenu(e, conn); }}
                      title="Connection actions"
                      aria-label="Connection actions for {conn.name}"
                    >
                      <MoreHorizontal size={15} />
                    </button>
                  </div>
                </div>
                <div class="connection-meta-row">
                  <span>Type <strong>{conn.type}</strong></span>
                  <span>Device <code>{conn.device || 'N/A'}</code></span>
                </div>
                <div class="card-actions-row">
                  <span class="card-open-hint">Configure IP &amp; subnet <CornerDownRight size={12} /></span>
                </div>
              </div>
            {/each}
          </div>
        {/if}
      {:else if activeTab === 'vpn'}
        <div class="vpn-layout">
          <!-- Header band: context + count + filter -->
          <div class="vpn-header-band">
            <span class="vpn-header-chip"><Key size={14} /></span>
            <span class="vpn-header-title">VPN Profiles</span>
            <Badge variant="muted">
              {filteredVpnProfiles.length}
              {filteredVpnProfiles.length === 1 ? 'profile' : 'profiles'}
            </Badge>
            <div class="vpn-header-actions">
              <SearchBar
                bind:value={vpnFilter}
                placeholder="Filter profiles…"
                style="width: 220px"
              />
            </div>
          </div>

          {#if loadingVpn}
            <div class="vpn-loading">
              <RefreshCw size={22} class="animate-spin-slow" />
              <span>Loading VPN profiles…</span>
            </div>
          {:else if vpnProfiles.length === 0}
            <div class="vpn-empty">
              <EmptyState
                icon={Key}
                title="No VPN Profiles"
                description="Import an OpenVPN (.ovpn) or WireGuard (.conf) file, or create a profile manually."
                actionLabel="Create VPN"
                actionIcon={Plus}
                onAction={() => (showVpnDrawer = true)}
              />
            </div>
          {:else if filteredVpnProfiles.length === 0}
            <div class="vpn-empty">
              <EmptyState
                icon={Info}
                title="No profiles match your filter"
                description={`Nothing matched "${vpnFilter}". Try a different term.`}
                actionLabel="Clear filter"
                onAction={() => (vpnFilter = '')}
              />
            </div>
          {:else}
            <div class="vpn-grid">
              {#each filteredVpnProfiles as vpn (vpn.uuid)}
                <div class="vpn-card" class:is-active={vpn.active}>
                  <div class="vpn-card-top">
                    <div class="vpn-card-id">
                      <span class="vpn-card-icon">
                        {#if vpn.vpn_type === 'wireguard'}<ShieldCheck size={14} />{:else}<Key size={14} />{/if}
                      </span>
                      <div class="vpn-card-name-wrap">
                        <span class="vpn-card-name" title={vpn.name}>{vpn.name}</span>
                        <span class="vpn-card-proto">{vpnProtocolLabel(vpn)}</span>
                      </div>
                    </div>
                    <Badge variant={vpn.active ? 'success' : 'muted'}>
                      {vpn.active ? 'connected' : 'inactive'}
                    </Badge>
                  </div>

                  <div class="vpn-card-meta">
                    {#if vpn.active && vpn.device}
                      <span class="vpn-meta-item">
                        <Laptop size={11} /> <code>{vpn.device}</code>
                      </span>
                    {:else}
                      <span class="vpn-meta-item vpn-meta-dim">
                        <Link size={11} /> Not connected
                      </span>
                    {/if}
                  </div>

                  <div class="vpn-card-actions">
                    <Button
                      variant="ghost"
                      size="sm"
                      onclick={() => deleteConnection(vpn.uuid, vpn.name)}
                      title="Delete profile"
                      aria-label="Delete {vpn.name}"
                    >
                      <Trash2 size={13} />
                    </Button>
                    {#if vpn.active}
                      <Button
                        variant="outline"
                        size="sm"
                        disabled={vpnBusyUuid === vpn.uuid}
                        onclick={() => disconnectVpn(vpn.uuid)}
                      >
                        {#if vpnBusyUuid === vpn.uuid}
                          <RefreshCw size={12} class="animate-spin-slow" /> Disconnecting
                        {:else}
                          <Square size={12} /> Disconnect
                        {/if}
                      </Button>
                    {:else}
                      <Button
                        variant="primary"
                        size="sm"
                        disabled={vpnBusyUuid === vpn.uuid}
                        onclick={() => connectVpn(vpn.uuid)}
                      >
                        {#if vpnBusyUuid === vpn.uuid}
                          <RefreshCw size={12} class="animate-spin-slow" /> Connecting
                        {:else}
                          <Play size={12} /> Connect
                        {/if}
                      </Button>
                    {/if}
                  </div>
                </div>
              {/each}
            </div>
          {/if}
        </div>
      {:else if activeTab === 'dns'}
        <div class="card" style="display:flex; flex-direction:column; height: 100%;">
          <div class="dns-card-head">
            <div>
              <h3 style="margin:0; color:var(--color-text-primary); display:flex; align-items:center; gap:8px;">
                <Server size={18} style="color:var(--color-info)" /> System DNS Configuration
              </h3>
              <p style="font-size:13px; color:var(--color-text-secondary); margin:6px 0 0;">
                Current DNS resolution settings from systemd-resolved or /etc/resolv.conf.
              </p>
            </div>
            <div class="card-actions-row" style="margin:0;">
              <Button variant="ghost" size="sm" onclick={() => copyText(dnsInfo, 'DNS configuration copied')}>
                <Copy size={13} /> Copy
              </Button>
              <Button variant="outline" size="sm" onclick={loadData}>
                <RefreshCw size={13} /> Refresh
              </Button>
            </div>
          </div>
          <div style="background:rgba(0,0,0,0.2); border:1px solid var(--color-border); border-radius:8px; padding:12px; overflow:auto; flex:1;">
            <pre style="margin:0; font-family:var(--font-mono); font-size:12px; color:var(--color-text-primary); white-space:pre-wrap;">{dnsInfo}</pre>
          </div>
        </div>
      {/if}
    </div>

<style>

.vpn-layout {
    display: flex;
    flex-direction: column;
    gap: 14px;
    flex: 1;
    min-height: 0;
    overflow: auto;
  }
.vpn-header-band {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 12px 16px;
    background: var(--color-bg-raised);
    border: 1px solid var(--color-border);
    border-radius: 12px;
    flex-shrink: 0;
  }
.vpn-header-chip {
    display: grid;
    place-items: center;
    width: 26px;
    height: 26px;
    border-radius: 7px;
    background: var(--color-module-icon-bg);
    border: 1px solid var(--color-module-icon-border);
    color: var(--color-accent);
    flex-shrink: 0;
  }
.vpn-header-title {
    font-size: 13px;
    font-weight: 700;
    color: var(--color-text-primary);
    white-space: nowrap;
  }
.vpn-header-actions {
    margin-left: auto;
    display: flex;
    align-items: center;
    gap: 10px;
  }
.vpn-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(320px, 1fr));
    gap: 14px;
  }
.vpn-card {
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 14px 16px;
    background: var(--color-bg-card);
    border: 1px solid var(--color-border);
    border-radius: 12px;
    transition: border-color 0.15s ease;
  }
.vpn-card:hover {
    border-color: var(--color-border-hover);
  }
.vpn-card.is-active {
    border-color: var(--color-accent-glow);
    box-shadow: inset 3px 0 0 var(--color-accent);
  }
.vpn-card-top {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 10px;
  }
.vpn-card-id {
    display: flex;
    align-items: center;
    gap: 9px;
    min-width: 0;
  }
.vpn-card-icon {
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border-radius: 7px;
    background: var(--color-bg-raised);
    color: var(--color-text-muted);
    flex-shrink: 0;
  }
.vpn-card.is-active .vpn-card-icon {
    background: var(--color-accent-muted);
    border: 1px solid var(--color-accent-glow);
    color: var(--color-accent);
  }
.vpn-card-name-wrap {
    display: flex;
    flex-direction: column;
    gap: 1px;
    min-width: 0;
  }
.vpn-card-name {
    font-size: 13.5px;
    font-weight: 700;
    color: var(--color-text-primary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
.vpn-card-proto {
    font-size: 10.5px;
    font-weight: 600;
    letter-spacing: 0.05em;
    text-transform: uppercase;
    color: var(--color-text-muted);
  }
.vpn-card-meta {
    display: flex;
    align-items: center;
    gap: 12px;
    font-size: 11.5px;
    color: var(--color-text-secondary);
  }
.vpn-meta-item {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    min-width: 0;
  }
.vpn-meta-item code {
    font-family: var(--font-mono);
    font-size: 11px;
  }
.vpn-meta-dim {
    color: var(--color-text-muted);
  }
.vpn-card-actions {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 8px;
    border-top: 1px solid var(--color-border-subtle);
    padding-top: 10px;
  }
.vpn-empty {
    padding: 20px;
  }
.vpn-loading {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 10px;
    padding: 60px 24px;
    color: var(--color-text-muted);
    font-size: 13px;
    background: var(--color-bg-card);
    border: 1px solid var(--color-border);
    border-radius: 12px;
  }
.dns-card-head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 14px;
    margin-bottom: 16px;
  }
.sub-toolbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    flex-wrap: wrap;
    flex-shrink: 0;
  }
.sub-toolbar-left {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
    min-width: 0;
  }
.toolbar-count {
    font-size: 11.5px;
    color: var(--color-text-muted);
    white-space: nowrap;
  }
.network-loading {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 10px;
    padding: 40px;
    border: 1px solid var(--color-border);
    border-radius: 12px;
    background: var(--color-bg-card);
    color: var(--color-text-muted);
    font-size: 13px;
  }
.interface-grid,
  .connection-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(300px, 1fr));
    gap: 16px;
  }
.interface-card {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
.card-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    border-bottom: 1px solid var(--color-border);
    padding-bottom: 9px;
  }
.card-head-left,
  .card-head-right {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }
.card-icon {
    display: grid;
    place-items: center;
    width: 27px;
    height: 27px;
    border-radius: 7px;
    background: var(--color-accent-muted);
    border: 1px solid var(--color-border);
    color: var(--color-accent);
    flex-shrink: 0;
  }
.card-title {
    font-size: 15px;
    font-weight: 600;
    color: var(--color-text-primary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
.card-kv-list {
    display: flex;
    flex-direction: column;
    gap: 5px;
    font-size: 12.5px;
    color: var(--color-text-secondary);
  }
.card-kv {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 12px;
  }
.mono-value {
    font-family: var(--font-mono);
    font-size: 11.5px;
    color: var(--color-text-primary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
.card-address-list {
    display: flex;
    flex-direction: column;
    gap: 4px;
    border-top: 1px dashed var(--color-border);
    padding-top: 8px;
  }
.address-row {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 12px;
  }
.addr-family {
    font-size: 10px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: var(--color-text-muted);
  }
.addr-value {
    font-family: var(--font-mono);
    font-size: 11.5px;
    color: var(--color-text-primary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
.card-empty-note {
    border-top: 1px dashed var(--color-border);
    padding-top: 8px;
    text-align: center;
    font-size: 11.5px;
    font-style: italic;
    color: var(--color-text-muted);
  }
.card-actions-row {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 8px;
    margin-top: auto;
    padding-top: 4px;
  }
.connection-meta-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    flex-wrap: wrap;
    font-size: 12px;
    color: var(--color-text-secondary);
  }
.connection-meta-row code {
    font-family: var(--font-mono);
    font-size: 11px;
  }
.card-open-hint {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 11.5px;
    font-weight: 600;
    color: var(--color-accent);
  }
.row-menu-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 26px;
    height: 26px;
    border: none;
    border-radius: 6px;
    background: transparent;
    color: var(--color-text-muted);
    cursor: pointer;
    flex-shrink: 0;
  }
.row-menu-btn:hover {
    background: var(--color-bg-hover);
    color: var(--color-text-primary);
  }
.row-menu-btn:focus-visible {
    outline: 2px solid var(--color-accent);
    outline-offset: 1px;
  }
.connection-card {
    cursor: pointer;
    transition: all 0.18s ease;
    border: 1px solid var(--color-border);
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
.connection-card:hover {
    border-color: var(--color-accent);
    transform: translateY(-2px);
    box-shadow: 0 4px 12px rgba(0, 0, 0, 0.1);
  }
</style>
