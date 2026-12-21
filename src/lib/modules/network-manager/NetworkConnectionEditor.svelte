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

  let { activateConnection, applyDnsPreset, bridgePort = $bindable(), closeEditor, deleteConnection, disconnectConnection, dnsValidation, editConnectionData, editingWasActive, fixGateway, gatewayValidation, handleMaskDropdownChange, hasBlockingErrors, interfaces, ipv4Validation, ipv6DnsValidation, ipv6Validation, isLoopbackInterface, isSaving, saveConnection, selectedConnectionUuid, wifiPassword = $bindable() }: any = $props();
</script>

    <!-- ══════════════════════════════════════════════════════════════════════════
         CONNECTION EDITOR & SUBNET CALCULATOR VIEW
         ══════════════════════════════════════════════════════════════════════════ -->
    <div class="editor-header-bar">
      <Button variant="outline" class="btn-sm" onclick={closeEditor}>
        <ArrowLeft size={14} /> Back to Connections
      </Button>
      
      <div class="editor-actions">
        {#if selectedConnectionUuid !== ''}
          {#if editingWasActive}
            <Button variant="outline" class="btn-sm btn-warn-outline" onclick={() => disconnectConnection(selectedConnectionUuid!)}>
              <Activity size={13} /> Deactivate
            </Button>
          {:else}
            <Button variant="outline" class="btn-sm" onclick={() => activateConnection(selectedConnectionUuid!)}>
              <Play size={13} /> Activate
            </Button>
          {/if}
          <Button variant="outline" class="btn-sm btn-danger-outline" onclick={() => deleteConnection(selectedConnectionUuid!, editConnectionData?.['connection.id'])}>
            <Trash2 size={13} /> Delete Profile
          </Button>
        {/if}
        <Button 
          variant="primary" 
          class="btn-sm" 
          disabled={isSaving || hasBlockingErrors} 
          onclick={saveConnection}
          title={hasBlockingErrors ? 'Resolve validation errors to save' : 'Save connection settings'}
        >
          {#if isSaving}
            <RefreshCw size={13} class="animate-spin-slow" /> Saving...
          {:else}
            <Save size={13} /> Save Settings
          {/if}
        </Button>
      </div>
    </div>
    
    <div class="module-content-scroll editor-scroll-body">
      <!-- ── Live Blocking Errors Alert Banner ── -->
      {#if hasBlockingErrors}
        <div class="net-alert-box net-alert-error">
          <div class="net-alert-header">
            <AlertCircle size={18} class="text-danger flex-shrink-0" />
            <strong>Configuration Errors Detected (Please fix before saving):</strong>
          </div>
          <ul class="net-error-list">
            {#each ipv4Validation.errors as err}
              <li><strong>IPv4 Error:</strong> {err}</li>
            {/each}
            {#each gatewayValidation.errors as err}
              <li><strong>Gateway Error:</strong> {err}</li>
            {/each}
            {#each dnsValidation.errors as err}
              <li><strong>DNS Error:</strong> {err}</li>
            {/each}
            {#each ipv6Validation.errors as err}
              <li><strong>IPv6 Error:</strong> {err}</li>
            {/each}
            {#each ipv6DnsValidation.errors as err}
              <li><strong>IPv6 DNS Error:</strong> {err}</li>
            {/each}
          </ul>
        </div>
      {/if}

      <div class="card editor-main-card">
        <div class="card-title-row">
          <div class="card-title-group">
            <Network size={18} class="text-accent" />
            <h3>
              {selectedConnectionUuid === '' ? 'Add New Network Connection' : 'Edit Connection: ' + (editConnectionData['connection.id'] || 'Profile')}
            </h3>
          </div>
          <span class="badge {editConnectionData['ipv4.method'] === 'manual' ? 'badge-warning' : 'badge-success'}">
            IPv4: {editConnectionData['ipv4.method'] === 'manual' ? 'Static IP' : editConnectionData['ipv4.method'] === 'auto' ? 'DHCP' : editConnectionData['ipv4.method']}
          </span>
        </div>

        <div class="connection-options-row">
          <div class="connection-toggle-label">
            <span>Connect automatically</span>
            <span class="field-hint">Bring this profile up when its device is available.</span>
          </div>
          <Toggle
            checked={editConnectionData['connection.autoconnect'] !== 'no'}
            onToggle={(checked) => (editConnectionData['connection.autoconnect'] = checked ? 'yes' : 'no')}
            title="Connect automatically"
          />
        </div>

        <div class="form-grid-2">
          <div class="form-group">
            <label for="conn-id">Connection Profile Name</label>
            <input id="conn-id" type="text" class="form-input" bind:value={editConnectionData['connection.id']} placeholder="e.g. eth0-static" />
          </div>
          <div class="form-group">
            <span class="form-label">Connection Type</span>
            {#if selectedConnectionUuid === ''}
              <Select id="conn-type" bind:value={editConnectionData['connection.type']}>
                <option value="802-3-ethernet">Ethernet (Wired LAN)</option>
                <option value="802-11-wireless">Wi-Fi (Wireless)</option>
                <option value="bridge">Network Bridge</option>
              </Select>
              <span class="field-hint">
                VPN profiles are created in the VPN tab.
              </span>
            {:else}
              <span id="conn-type" class="static-value">
                {editConnectionData['connection.type'] === '802-11-wireless'
                  ? 'Wi-Fi (Wireless)'
                  : editConnectionData['connection.type'] === 'wireguard'
                    ? 'WireGuard Tunnel'
                    : editConnectionData['connection.type'] === 'bridge'
                      ? 'Network Bridge'
                      : 'Ethernet (Wired LAN)'}
              </span>
            {/if}
          </div>
        </div>

        {#if selectedConnectionUuid === '' && editConnectionData['connection.type'] === '802-11-wireless'}
          <div class="type-specific-grid">
            <Input
              label="Wi-Fi SSID"
              bind:value={editConnectionData['802-11-wireless.ssid']}
              placeholder="Home network"
            />
            <div class="form-group">
              <span class="form-label">Security</span>
              <Select
                bind:value={editConnectionData['802-11-wireless-security.key-mgmt']}
              >
                <option value="wpa-psk">WPA/WPA2 Personal (PSK)</option>
                <option value="none">Open network</option>
              </Select>
            </div>
            {#if editConnectionData['802-11-wireless-security.key-mgmt'] === 'wpa-psk'}
              <Input
                label="Wi-Fi Password"
                type="password"
                bind:value={wifiPassword}
                placeholder="8–63 characters"
              />
            {/if}
          </div>
        {/if}

        {#if selectedConnectionUuid === '' && editConnectionData['connection.type'] === 'bridge'}
          <div class="type-specific-grid">
            <Input
              label="Bridge Interface Name"
              bind:value={editConnectionData['connection.interface-name']}
              placeholder="br0"
            />
            <div class="form-group">
              <span class="form-label">Port Interface</span>
              <Select bind:value={bridgePort}>
                <option value="">Choose an interface…</option>
                {#each interfaces as iface (iface.ifindex)}
                  {#if !isLoopbackInterface(iface.ifname) && iface.ifname !== editConnectionData['connection.interface-name']}
                    <option value={iface.ifname}>{iface.ifname} — {iface.link_type}</option>
                  {/if}
                {/each}
              </Select>
              <span class="field-hint">
                The bridge gets the IP configuration; the port becomes its slave.
              </span>
            </div>
          </div>
        {/if}
        
        <div class="network-columns-layout">
          <!-- ══ LEFT COLUMN: IPv4 & SUBNET CALCULATOR ════════════════════════ -->
          <div class="net-column">
            <div class="section-title">
              <span class="section-tag">IPv4</span>
              <h4>IPv4 Addressing &amp; Subnetting</h4>
            </div>
            
            <div class="form-group">
              <label for="ipv4-method">Configuration Method</label>
              <Select id="ipv4-method" bind:value={editConnectionData['ipv4.method']}>
                <option value="auto">Automatic (DHCP) — Recommended for Home/Office</option>
                <option value="manual">Manual (Static IP &amp; Subnet Mask)</option>
                <option value="link-local">Link-Local Only (169.254.x.x)</option>
                <option value="disabled">Disabled</option>
              </Select>
            </div>
            
            {#if editConnectionData['ipv4.method'] === 'manual'}
              <!-- ── IP Address & CIDR Prefix Input ── -->
              <div class="form-group">
                <div class="label-with-badge">
                  <label for="ipv4-addr">Host IP Address &amp; CIDR Prefix</label>
                  {#if ipv4Validation.isValid}
                    <span class="status-chip chip-success"><Check size={11} /> {ipv4Validation.scope}</span>
                  {:else if ipv4Validation.raw}
                    <span class="status-chip chip-error"><AlertTriangle size={11} /> Invalid IP / Subnet</span>
                  {/if}
                </div>
                
                <div class="input-with-select">
                  <input 
                    id="ipv4-addr" 
                    type="text" 
                    class="form-input font-mono {ipv4Validation.errors.length > 0 ? 'input-error' : ipv4Validation.isValid ? 'input-valid' : ''}" 
                    bind:value={editConnectionData['ipv4.addresses']} 
                    placeholder="e.g. 192.168.1.10/24" 
                  />
                  
                  <select 
                    class="cidr-quick-select" 
                    value={ipv4Validation.cidr} 
                    onchange={(e) => handleMaskDropdownChange(parseInt(e.currentTarget.value, 10))}
                    title="Quick Subnet Mask Preset"
                  >
                    {#each COMMON_SUBNET_MASKS as sm}
                      <option value={sm.cidr}>{sm.label}</option>
                    {/each}
                  </select>
                </div>

                <!-- Instant Subnet Error Feedback -->
                {#if ipv4Validation.errors.length > 0}
                  <div class="field-error-box">
                    <AlertCircle size={13} class="flex-shrink-0" />
                    <span>{ipv4Validation.errors[0]}</span>
                  </div>
                {:else if ipv4Validation.warnings.length > 0}
                  <div class="field-warn-box">
                    <AlertTriangle size={13} class="flex-shrink-0" />
                    <span>{ipv4Validation.warnings[0]}</span>
                  </div>
                {:else}
                  <span class="field-hint">Format: <code>IP/CIDR</code> (e.g. <code>192.168.1.50/24</code> = Netmask <code>255.255.255.0</code>).</span>
                {/if}
              </div>

              <!-- ── Gateway Input with Subnet Cross-Check ── -->
              <div class="form-group">
                <div class="label-with-badge">
                  <label for="ipv4-gw">Default Gateway (Router IP)</label>
                  {#if editConnectionData['ipv4.gateway']}
                    {#if gatewayValidation.isValid && gatewayValidation.inSameSubnet}
                      <span class="status-chip chip-success"><Check size={11} /> In Subnet</span>
                    {:else}
                      <span class="status-chip chip-error"><XCircle size={11} /> Subnet Mismatch</span>
                    {/if}
                  {/if}
                </div>

                <input 
                  id="ipv4-gw" 
                  type="text" 
                  class="form-input font-mono {gatewayValidation.errors.length > 0 ? 'input-error' : (gatewayValidation.isValid && editConnectionData['ipv4.gateway']) ? 'input-valid' : ''}" 
                  bind:value={editConnectionData['ipv4.gateway']} 
                  placeholder="e.g. 192.168.1.1" 
                />

                <!-- Instant Gateway Subnet Error Feedback -->
                {#if gatewayValidation.errors.length > 0}
                  <div class="field-error-box gateway-error-box">
                    <div class="err-text">
                      <AlertCircle size={13} class="flex-shrink-0" />
                      <span>{gatewayValidation.errors[0]}</span>
                    </div>
                    {#if gatewayValidation.suggestedGateway && ipv4Validation.isValid}
                      <button type="button" class="btn-fix-gateway" onclick={() => fixGateway(gatewayValidation.suggestedGateway)}>
                        <Sparkles size={11} /> Auto-Fix: Set to {gatewayValidation.suggestedGateway}
                      </button>
                    {/if}
                  </div>
                {:else}
                  <span class="field-hint">Must belong to the same subnet (<code>{ipv4Validation.networkIp || '192.168.1.0'}/{ipv4Validation.cidr || 24}</code>).</span>
                {/if}
              </div>

              <!-- ── Live Subnet Inspector & Diagnostics Widget ── -->
              {#if ipv4Validation.isValid}
                <div class="subnet-inspector-card">
                  <div class="inspector-header">
                    <Sliders size={14} class="text-accent" />
                    <strong>Subnet Inspection &amp; Routing Table</strong>
                    <span class="inspector-badge">{ipv4Validation.scope}</span>
                  </div>

                  <div class="inspector-grid">
                    <div class="inspector-stat">
                      <span class="stat-label">Network ID</span>
                      <span class="stat-val font-mono">{ipv4Validation.networkIp}/{ipv4Validation.cidr}</span>
                    </div>
                    <div class="inspector-stat">
                      <span class="stat-label">Subnet Mask</span>
                      <span class="stat-val font-mono">{ipv4Validation.maskStr}</span>
                    </div>
                    <div class="inspector-stat">
                      <span class="stat-label">Usable Host Range</span>
                      <span class="stat-val font-mono text-accent">{ipv4Validation.firstUsableIp} – {ipv4Validation.lastUsableIp}</span>
                    </div>
                    <div class="inspector-stat">
                      <span class="stat-label">Usable Capacity</span>
                      <span class="stat-val">{ipv4Validation.usableHosts.toLocaleString()} Hosts</span>
                    </div>
                    <div class="inspector-stat">
                      <span class="stat-label">Broadcast Address</span>
                      <span class="stat-val font-mono">{ipv4Validation.broadcastIp}</span>
                    </div>
                    <div class="inspector-stat">
                      <span class="stat-label">Wildcard Mask</span>
                      <span class="stat-val font-mono">{ipv4Validation.wildcardStr}</span>
                    </div>
                  </div>
                </div>
              {/if}
            {/if}
            
            <!-- ── DNS Servers with 1-Click Presets ── -->
            {#if editConnectionData['ipv4.method'] !== 'disabled'}
              <div class="form-group">
                <div class="label-with-badge">
                  <label for="ipv4-dns">DNS Nameservers (Comma-Separated)</label>
                  {#if dnsValidation.errors.length > 0}
                    <span class="status-chip chip-error"><AlertTriangle size={11} /> Invalid DNS IP</span>
                  {/if}
                </div>

                <input 
                  id="ipv4-dns" 
                  type="text" 
                  class="form-input font-mono {dnsValidation.errors.length > 0 ? 'input-error' : ''}" 
                  bind:value={editConnectionData['ipv4.dns']} 
                  placeholder="e.g. 1.1.1.1, 1.0.0.1" 
                />

                {#if dnsValidation.errors.length > 0}
                  <div class="field-error-box">
                    <AlertCircle size={13} class="flex-shrink-0" />
                    <span>{dnsValidation.errors[0]}</span>
                  </div>
                {/if}

                <!-- Quick 1-Click DNS Presets -->
                <div class="dns-presets-row">
                  <span class="dns-preset-title">Fast Presets:</span>
                  {#each POPULAR_DNS_PRESETS as preset}
                    <button 
                      type="button" 
                      class="dns-preset-btn" 
                      onclick={() => applyDnsPreset(preset)}
                      title="{preset.name} ({preset.primary}, {preset.secondary}) — {preset.tag}"
                    >
                      <Zap size={11} /> {preset.name}
                    </button>
                  {/each}
                </div>
              </div>
            {/if}
          </div>
          
          <!-- ══ RIGHT COLUMN: IPv6 CONFIGURATION ══════════════════════════════ -->
          <div class="net-column">
            <div class="section-title">
              <span class="section-tag section-tag-purple">IPv6</span>
              <h4>IPv6 Next-Gen Configuration</h4>
            </div>
            
            <div class="form-group">
              <label for="ipv6-method">Configuration Method</label>
              <Select id="ipv6-method" bind:value={editConnectionData['ipv6.method']}>
                <option value="auto">Automatic (SLAAC / Router Advertisement)</option>
                <option value="dhcp">DHCPv6 Only</option>
                <option value="manual">Manual (Static IPv6 Address)</option>
                <option value="link-local">Link-Local Only (fe80::/64)</option>
                <option value="ignore">Disabled / Ignore</option>
              </Select>
            </div>

            {#if editConnectionData['ipv6.method'] === 'manual'}
              <div class="form-group">
                <label for="ipv6-addr">IPv6 Address &amp; Prefix Length</label>
                <input 
                  id="ipv6-addr" 
                  type="text" 
                  class="form-input font-mono {ipv6Validation.errors.length > 0 ? 'input-error' : ''}" 
                  bind:value={editConnectionData['ipv6.addresses']} 
                  placeholder="e.g. 2001:db8:1::10/64" 
                />
                {#if ipv6Validation.errors.length > 0}
                  <div class="field-error-box">
                    <AlertCircle size={13} class="flex-shrink-0" />
                    <span>{ipv6Validation.errors[0]}</span>
                  </div>
                {:else}
                  <span class="field-hint">Standard global unicast prefix is typically <code>/64</code>.</span>
                {/if}
              </div>

              <div class="form-group">
                <label for="ipv6-gw">IPv6 Gateway</label>
                <input 
                  id="ipv6-gw" 
                  type="text" 
                  class="form-input font-mono" 
                  bind:value={editConnectionData['ipv6.gateway']} 
                  placeholder="e.g. 2001:db8:1::1 or fe80::1" 
                />
              </div>

              <div class="form-group">
                <label for="ipv6-dns">IPv6 DNS Servers</label>
                <input
                  id="ipv6-dns"
                  type="text"
                  class="form-input font-mono {ipv6DnsValidation.errors.length > 0 ? 'input-error' : ''}"
                  bind:value={editConnectionData['ipv6.dns']}
                  placeholder="e.g. 2606:4700:4700::1111, 2001:4860:4860::8888"
                />
                {#if ipv6DnsValidation.errors.length > 0}
                  <div class="field-error-box">
                    <AlertCircle size={13} class="flex-shrink-0" />
                    <span>{ipv6DnsValidation.errors[0]}</span>
                  </div>
                {/if}
              </div>
            {/if}

            <div class="info-guide-box">
              <Info size={16} class="text-accent flex-shrink-0" />
              <div class="info-guide-text">
                <strong>Networking Tip:</strong>
                <span>NetworkManager dynamically generates on-link routing rules. For static IP setups, ensure your host IP address and gateway share the exact same network prefix mask.</span>
              </div>
            </div>
          </div>
        </div>
      </div>
    </div>

<style>

.editor-header-bar {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 16px;
    flex-shrink: 0;
  }
.editor-actions {
    display: flex;
    gap: 8px;
  }
.editor-scroll-body {
    display: flex;
    flex-direction: column;
    gap: 16px;
    padding-bottom: 32px;
  }
.editor-main-card {
    display: flex;
    flex-direction: column;
    gap: 20px;
    background: var(--color-bg-card);
    border: 1px solid var(--color-border);
    border-radius: 12px;
    padding: 20px;
  }
:global(html.light-mode) .editor-main-card {
    background: #FFFFFF;
    border-color: #E2E8F0;
    box-shadow: 0 1px 3px rgba(0, 0, 0, 0.05);
  }
.card-title-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    border-bottom: 1px solid var(--color-border);
    padding-bottom: 12px;
  }
:global(html.light-mode) .card-title-row {
    border-bottom-color: #E2E8F0;
  }
.card-title-group {
    display: flex;
    align-items: center;
    gap: 8px;
  }
.card-title-group h3 {
    margin: 0;
    font-size: 16px;
    font-weight: 700;
    color: var(--color-text-primary);
  }
.connection-options-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    padding: 10px 12px;
    border: 1px solid var(--color-border);
    border-radius: 8px;
    background: var(--color-bg-surface);
  }
.connection-toggle-label {
    display: flex;
    flex-direction: column;
    gap: 2px;
    font-size: 12.5px;
    font-weight: 600;
    color: var(--color-text-primary);
  }
.type-specific-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
    gap: 16px;
    padding: 12px;
    border: 1px solid var(--color-border);
    border-radius: 8px;
    background: var(--color-bg-surface);
  }
.form-grid-2 {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 16px;
  }
.network-columns-layout {
    display: grid;
    grid-template-columns: 1.2fr 0.8fr;
    gap: 24px;
  }
@media (max-width: 1000px) {
.network-columns-layout {
      grid-template-columns: 1fr;
    }
}
.net-column {
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
.section-title {
    display: flex;
    align-items: center;
    gap: 8px;
    padding-bottom: 8px;
    border-bottom: 1px solid var(--color-border);
  }
:global(html.light-mode) .section-title {
    border-bottom-color: #E2E8F0;
  }
.section-title h4 {
    margin: 0;
    font-size: 14px;
    font-weight: 700;
    color: var(--color-text-primary);
  }
.section-tag {
    font-size: 10px;
    font-weight: 800;
    padding: 2px 6px;
    border-radius: 4px;
    background: rgba(0, 218, 243, 0.15);
    color: var(--color-accent);
    letter-spacing: 0.5px;
  }
.section-tag-purple {
    background: rgba(168, 85, 247, 0.15);
    color: #A855F7;
  }
.form-group {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
.form-group label,
  .form-group .form-label {
    font-size: 12px;
    font-weight: 600;
    color: var(--color-text-secondary);
  }
:global(html.light-mode) .form-group label,
  :global(html.light-mode) .form-group .form-label {
    color: #475569;
  }
.static-value {
    display: flex;
    align-items: center;
    min-height: 38px;
    padding: 9px 12px;
    border: 1px solid var(--color-border);
    border-radius: 8px;
    background: var(--color-bg-surface);
    color: var(--color-text-primary);
    font-size: 13px;
  }
.label-with-badge {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }
.form-input {
    background: rgba(0, 0, 0, 0.25);
    border: 1px solid var(--color-border);
    border-radius: 8px;
    padding: 9px 12px;
    font-size: 13px;
    color: var(--color-text-primary);
    transition: all 0.15s ease;
  }
:global(html.light-mode) .form-input {
    background: #F8FAFC;
    border-color: #CBD5E1;
    color: #0F172A;
  }
.form-input:focus {
    outline: none;
    border-color: var(--color-accent);
    box-shadow: 0 0 0 2px rgba(0, 218, 243, 0.2);
  }
.form-input.input-error {
    border-color: var(--color-error) !important;
    background: rgba(239, 68, 68, 0.05) !important;
  }
.form-input.input-valid {
    border-color: var(--color-success) !important;
  }
.input-with-select {
    display: flex;
    gap: 8px;
  }
.input-with-select input {
    flex: 1;
  }
.cidr-quick-select {
    width: 200px;
    background: var(--color-bg-card);
    border: 1px solid var(--color-border);
    border-radius: 8px;
    padding: 8px 10px;
    font-size: 12px;
    color: var(--color-text-primary);
    cursor: pointer;
  }
:global(html.light-mode) .cidr-quick-select {
    background: #F8FAFC;
    border-color: #CBD5E1;
    color: #0F172A;
  }
.field-hint {
    font-size: 11.5px;
    color: var(--color-text-muted);
    line-height: 1.4;
  }
.field-hint code {
    background: rgba(255, 255, 255, 0.08);
    padding: 1px 4px;
    border-radius: 4px;
    font-family: var(--font-mono);
  }
.net-alert-box {
    border-radius: 10px;
    padding: 14px 16px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
.net-alert-error {
    background: rgba(239, 68, 68, 0.1);
    border: 1px solid var(--color-error);
    color: var(--color-error);
  }
.net-alert-header {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 13.5px;
  }
.net-error-list {
    margin: 0;
    padding-left: 24px;
    font-size: 12.5px;
    display: flex;
    flex-direction: column;
    gap: 4px;
    color: var(--color-text-primary);
  }
:global(html.light-mode) .net-error-list {
    color: #991B1B;
  }
.field-error-box {
    display: flex;
    align-items: flex-start;
    gap: 6px;
    background: rgba(239, 68, 68, 0.12);
    border: 1px solid rgba(239, 68, 68, 0.3);
    border-radius: 6px;
    padding: 6px 10px;
    font-size: 11.5px;
    color: var(--color-error);
    margin-top: 2px;
  }
:global(html.light-mode) .field-error-box {
    background: #FEF2F2;
    border-color: #FECACA;
    color: #B91C1C;
  }
.gateway-error-box {
    flex-direction: column;
    gap: 6px;
  }
.gateway-error-box .err-text {
    display: flex;
    align-items: flex-start;
    gap: 6px;
  }
.btn-fix-gateway {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    background: var(--color-accent);
    color: #000000;
    font-weight: 700;
    font-size: 11px;
    padding: 3px 8px;
    border-radius: 4px;
    border: none;
    cursor: pointer;
    margin-top: 2px;
    transition: opacity 0.15s ease;
  }
.btn-fix-gateway:hover {
    opacity: 0.9;
  }
.field-warn-box {
    display: flex;
    align-items: flex-start;
    gap: 6px;
    background: rgba(245, 158, 11, 0.12);
    border: 1px solid rgba(245, 158, 11, 0.3);
    border-radius: 6px;
    padding: 6px 10px;
    font-size: 11.5px;
    color: var(--color-warning);
    margin-top: 2px;
  }
.status-chip {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 11px;
    font-weight: 600;
    padding: 1px 6px;
    border-radius: 4px;
  }
.chip-success {
    background: rgba(16, 185, 129, 0.15);
    color: var(--color-success);
  }
.chip-error {
    background: rgba(239, 68, 68, 0.15);
    color: var(--color-error);
  }
.subnet-inspector-card {
    background: rgba(0, 218, 243, 0.03);
    border: 1px solid rgba(0, 218, 243, 0.2);
    border-radius: 10px;
    padding: 14px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
:global(html.light-mode) .subnet-inspector-card {
    background: #F0F9FF;
    border-color: #BAE6FD;
  }
.inspector-header {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 13px;
    color: var(--color-text-primary);
  }
.inspector-badge {
    margin-left: auto;
    font-size: 10.5px;
    font-weight: 700;
    padding: 2px 8px;
    border-radius: 10px;
    background: rgba(0, 218, 243, 0.15);
    color: var(--color-accent);
  }
.inspector-grid {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 10px;
  }
@media (max-width: 720px) {
.inspector-grid {
      grid-template-columns: 1fr 1fr;
    }
}
.inspector-stat {
    display: flex;
    flex-direction: column;
    gap: 2px;
    background: rgba(0, 0, 0, 0.2);
    padding: 8px 10px;
    border-radius: 6px;
    border: 1px solid var(--color-border);
  }
:global(html.light-mode) .inspector-stat {
    background: #FFFFFF;
    border-color: #E2E8F0;
  }
.stat-label {
    font-size: 10.5px;
    font-weight: 600;
    color: var(--color-text-muted);
    text-transform: uppercase;
    letter-spacing: 0.3px;
  }
.stat-val {
    font-size: 12.5px;
    font-weight: 700;
    color: var(--color-text-primary);
  }
.dns-presets-row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
    margin-top: 4px;
  }
.dns-preset-title {
    font-size: 11px;
    font-weight: 600;
    color: var(--color-text-muted);
  }
.dns-preset-btn {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    background: rgba(255, 255, 255, 0.05);
    border: 1px solid var(--color-border);
    border-radius: 6px;
    padding: 3px 8px;
    font-size: 11px;
    font-weight: 600;
    color: var(--color-text-secondary);
    cursor: pointer;
    transition: all 0.15s ease;
  }
:global(html.light-mode) .dns-preset-btn {
    background: #F1F5F9;
    border-color: #CBD5E1;
    color: #334155;
  }
.dns-preset-btn:hover {
    background: rgba(0, 218, 243, 0.15);
    border-color: var(--color-accent);
    color: var(--color-accent);
  }
.info-guide-box {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    background: rgba(255, 255, 255, 0.03);
    border: 1px solid var(--color-border);
    border-radius: 8px;
    padding: 12px;
    font-size: 12px;
    color: var(--color-text-secondary);
    line-height: 1.4;
  }
:global(html.light-mode) .info-guide-box {
    background: #F8FAFC;
    border-color: #E2E8F0;
    color: #475569;
  }
.info-guide-text {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
.info-guide-text strong {
    color: var(--color-text-primary);
  }
:global(.btn-warn-outline) {
    border-color: var(--color-warning) !important;
    color: var(--color-warning) !important;
  }
:global(.btn-danger-outline) {
    border-color: var(--color-error) !important;
    color: var(--color-error) !important;
  }
.font-mono {
    font-family: var(--font-mono);
  }
.text-accent { color: var(--color-accent); }
</style>
