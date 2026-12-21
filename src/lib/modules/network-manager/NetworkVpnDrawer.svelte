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

  let { handleCreateVpn, pickVpnFile, showVpnDrawer = $bindable(), vpnForm, vpnFormValid }: any = $props();
</script>

<SideDrawer bind:isOpen={showVpnDrawer} title="Create VPN Profile" width="520px">
    <div class="vpn-drawer-form">
      <div class="form-group">
        <label for="vpn-name">Profile Name <span class="req">*</span></label>
        <input id="vpn-name" type="text" class="form-input" bind:value={vpnForm.name} placeholder="e.g. Work VPN" />
      </div>
      
      <div class="form-group">
        <label for="vpn-type-select">VPN Protocol</label>
        <Select id="vpn-type-select" bind:value={vpnForm.type}>
          <option value="openvpn">OpenVPN</option>
          <option value="wireguard">WireGuard</option>
        </Select>
      </div>
      
      <div class="form-group">
        <label for="vpn-gateway">
          {vpnForm.type === 'openvpn' ? 'Gateway Address' : 'Peer Endpoint (e.g. 198.51.100.1:51820)'} <span class="req">*</span>
        </label>
        <input id="vpn-gateway" type="text" class="form-input" bind:value={vpnForm.gateway} placeholder={vpnForm.type === 'openvpn' ? 'vpn.example.com' : '198.51.100.1:51820'} />
      </div>
      
      {#if vpnForm.type === 'wireguard'}
        <div class="form-group">
          <label for="vpn-peer-key">Peer Public Key <span class="req">*</span></label>
          <input
            id="vpn-peer-key"
            type="text"
            class="form-input mono-field"
            bind:value={vpnForm.peerPublicKey}
            placeholder="yjhphUwefv4p4ey2z6mMWnqsJBYo3oV0aivdUSi8Nq0="
            spellcheck="false"
            autocomplete="off"
          />
          <span class="form-hint">
            The server's public key (<code>wg show</code> on the server), as a 44-character base64 key.
            Without it the tunnel cannot authenticate and will never connect.
          </span>
        </div>
        <div class="form-group">
          <label for="vpn-address">Interface Address <span class="req">*</span></label>
          <input
            id="vpn-address"
            type="text"
            class="form-input mono-field"
            bind:value={vpnForm.address}
            placeholder="10.8.0.2/32"
            spellcheck="false"
            autocomplete="off"
          />
          <span class="form-hint">
            The address assigned to this client inside the tunnel, from your server's
            <code>AllowedIPs</code>/peer configuration.
          </span>
        </div>
      {:else}
        <div class="form-group">
          <label for="vpn-username">Username (Optional)</label>
          <input id="vpn-username" type="text" class="form-input" bind:value={vpnForm.username} placeholder="vpnuser" />
        </div>
        <div class="form-group">
          <label for="vpn-password">Password (Optional)</label>
          <input id="vpn-password" type="password" class="form-input" bind:value={vpnForm.password} placeholder="••••••••" />
        </div>

        <div class="form-group">
          <span class="form-label">Certificates (Optional)</span>
          <span class="form-hint">
            Importing a <code>.ovpn</code> file fills these in automatically. For a manual profile they are
            required for the tunnel to authenticate.
          </span>
          <div class="cert-row">
            <input class="form-input mono-field" value={vpnForm.caCert} placeholder="CA certificate" readonly />
            <Button variant="outline" size="sm" onclick={() => pickVpnFile('caCert')} title="Choose CA certificate">
              <FileUp size={13} />
            </Button>
          </div>
          <div class="cert-row">
            <input class="form-input mono-field" value={vpnForm.clientCert} placeholder="Client certificate" readonly />
            <Button variant="outline" size="sm" onclick={() => pickVpnFile('clientCert')} title="Choose client certificate">
              <FileUp size={13} />
            </Button>
          </div>
          <div class="cert-row">
            <input class="form-input mono-field" value={vpnForm.clientKey} placeholder="Client key" readonly />
            <Button variant="outline" size="sm" onclick={() => pickVpnFile('clientKey')} title="Choose client key">
              <FileUp size={13} />
            </Button>
          </div>
        </div>
      {/if}
      
      <div class="drawer-footer-row">
        <Button variant="outline" onclick={() => showVpnDrawer = false}>Cancel</Button>
        <Button variant="primary" onclick={handleCreateVpn} disabled={!vpnFormValid}>Create Profile</Button>
      </div>
    </div>
  </SideDrawer>

<style>

.vpn-drawer-form {
    display: flex;
    flex-direction: column;
    gap: 16px;
    padding: 4px 0;
  }
.req {
    color: var(--color-error);
    font-weight: 700;
  }
.mono-field {
    font-family: var(--font-mono);
    font-size: 12px;
  }
.form-hint {
    font-size: 11px;
    color: var(--color-text-muted);
    line-height: 1.5;
  }
.form-hint code {
    font-family: var(--font-mono);
    font-size: 10.5px;
    padding: 1px 4px;
    border-radius: 4px;
    background: var(--color-bg-raised);
  }
.cert-row {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 6px;
  }
.cert-row .form-input {
    flex: 1;
    min-width: 0;
  }
.drawer-footer-row {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 4px;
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
</style>
