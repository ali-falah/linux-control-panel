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
  import { statusStore } from '../stores/status.svelte.ts';
  import { uiStore } from '../stores/ui.svelte.ts';
  import PageHeader from '../components/PageHeader.svelte';
  import SideDrawer from '../components/SideDrawer.svelte';
  import Button from '../components/ui/Button.svelte';
  import Select from '../components/ui/Select.svelte';
  import Input from '../components/ui/Input.svelte';
  import Badge from '../components/ui/Badge.svelte';
  import EmptyState from '../components/ui/EmptyState.svelte';
  import SearchBar from '../components/ui/SearchBar.svelte';
  import Toggle from '../components/ui/Toggle.svelte';
  import FilterChips from '../components/ui/FilterChips.svelte';
  import ContextMenu, { type ContextMenuItem } from '../components/ui/ContextMenu.svelte';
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
  } from '../utils/networkCalc';
  import NetworkConnectionEditor from './network-manager/NetworkConnectionEditor.svelte';
  import NetworkTabsView from './network-manager/NetworkTabsView.svelte';
  import NetworkVpnDrawer from './network-manager/NetworkVpnDrawer.svelte';

  // ─── State ───────────────────────────────────────────────────────────────────

  let interfaces = $state<any[]>([]);
  let dnsInfo = $state<string>('');
  let connections = $state<any[]>([]);
  let vpnProfiles = $state<any[]>([]);
  
  let loading = $state(true);
  let loadError = $state('');
  let loadingVpn = $state(false);
  let connectionFilter = $state('');
  let connectionStatusFilter = $state<'all' | 'active' | 'inactive'>('all');
  let interfaceFilter = $state('');
  let connectionBusyUuid = $state<string | null>(null);
  let activeTab = $state<'interfaces' | 'dns' | 'connections' | 'vpn'>(
    uiStore.targetSubTab && ['interfaces', 'dns', 'connections', 'vpn'].includes(uiStore.targetSubTab)
      ? (uiStore.targetSubTab as any)
      : 'interfaces'
  );
  if (uiStore.targetSubTab && ['interfaces', 'dns', 'connections', 'vpn'].includes(uiStore.targetSubTab)) {
    uiStore.targetSubTab = null;
  }
  
  let selectedConnectionUuid = $state<string | null>(null);
  let editConnectionData = $state<any>(null);
  let editorOriginalSnapshot = $state('');
  let editingWasActive = $state(false);
  let wifiPassword = $state('');
  let bridgePort = $state('');
  let isSaving = $state(false);

  let connectionMenu = $state<{ open: boolean; x: number; y: number; conn: any | null }>({
    open: false, x: 0, y: 0, conn: null,
  });
  let interfaceMenu = $state<{ open: boolean; x: number; y: number; iface: any | null }>({
    open: false, x: 0, y: 0, iface: null,
  });

  // Manual VPN form
  let showVpnDrawer = $state(false);
  let vpnForm = $state({
    name: 'My VPN Connection',
    type: 'openvpn', // 'openvpn' or 'wireguard'
    gateway: '',
    username: '',
    password: '',
    peerPublicKey: '',
    address: '',
    caCert: '',
    clientCert: '',
    clientKey: ''
  });
  let vpnFilter = $state('');
  /** uuid of the profile currently connecting/disconnecting (disables its buttons) */
  let vpnBusyUuid = $state<string | null>(null);

  // Never keep a VPN password in state after its drawer closes (Cancel, X,
  // Escape or a successful create).
  $effect(() => {
    if (!showVpnDrawer) {
      vpnForm.password = '';
    }
  });

  const filteredVpnProfiles = $derived.by(() => {
    const q = vpnFilter.trim().toLowerCase();
    if (!q) return vpnProfiles;
    return vpnProfiles.filter(
      (v: any) =>
        (v.name || '').toLowerCase().includes(q) ||
        (v.vpn_type || '').toLowerCase().includes(q) ||
        (v.device || '').toLowerCase().includes(q)
    );
  });

  let filteredConnections = $derived.by(() => {
    const q = connectionFilter.trim().toLowerCase();
    return connections.filter((conn) => {
      const active = conn.state === 'activated';
      if (connectionStatusFilter === 'active' && !active) return false;
      if (connectionStatusFilter === 'inactive' && active) return false;
      if (!q) return true;
      return [conn.name, conn.type, conn.device, conn.uuid, conn.state]
        .filter(Boolean)
        .join(' ')
        .toLowerCase()
        .includes(q);
    });
  });

  let connectionStatusOptions = $derived([
    { id: 'all', label: 'All', count: connections.length },
    { id: 'active', label: 'Active', count: connections.filter((conn) => conn.state === 'activated').length },
    { id: 'inactive', label: 'Inactive', count: connections.filter((conn) => conn.state !== 'activated').length },
  ]);

  let filteredInterfaces = $derived.by(() => {
    const q = interfaceFilter.trim().toLowerCase();
    if (!q) return interfaces;
    return interfaces.filter((iface) => {
      const addresses = (iface.addr_info ?? [])
        .map((addr: any) => addr.local || '')
        .join(' ');
      return [iface.ifname, iface.address, iface.link_type, iface.operstate, addresses]
        .filter(Boolean)
        .join(' ')
        .toLowerCase()
        .includes(q);
    });
  });

  let editorDirty = $derived(
    selectedConnectionUuid !== null &&
      !!editConnectionData &&
      editorOriginalSnapshot !== '' &&
      (JSON.stringify(editConnectionData) !== editorOriginalSnapshot ||
        wifiPassword.length > 0 ||
        bridgePort.length > 0)
  );

  let connectionMenuItems = $derived.by<ContextMenuItem[]>(() => {
    const conn = connectionMenu.conn;
    if (!conn) return [];
    const active = conn.state === 'activated';
    return [
      { label: 'Edit IP settings', icon: Pencil, action: () => editConnection(conn.uuid) },
      {
        label: active ? 'Deactivate connection' : 'Activate connection',
        icon: Power,
        color: active ? 'var(--color-warning)' : 'var(--color-success)',
        disabled: connectionBusyUuid === conn.uuid,
        action: () => (active ? disconnectConnection(conn.uuid) : activateConnection(conn.uuid)),
      },
      { label: '', divider: true },
      { label: 'Copy connection name', icon: Copy, action: () => copyText(conn.name, 'Connection name copied') },
      { label: 'Copy UUID', icon: Copy, action: () => copyText(conn.uuid, 'Connection UUID copied') },
      { label: '', divider: true },
      {
        label: 'Delete profile',
        icon: Trash2,
        danger: true,
        disabled: isLoopbackConnection(conn),
        action: () => deleteConnection(conn.uuid, conn.name),
      },
    ];
  });

  let interfaceMenuItems = $derived.by<ContextMenuItem[]>(() => {
    const iface = interfaceMenu.iface;
    if (!iface) return [];
    const isLoopback = isLoopbackInterface(iface.ifname);
    const addresses = (iface.addr_info ?? []).map((addr: any) => `${addr.local}/${addr.prefixlen}`);
    const activeConnection = connections.find(
      (conn) => conn.device === iface.ifname && conn.state === 'activated'
    );
    return [
      ...(activeConnection
        ? [
            {
              label: 'Edit active connection',
              icon: Pencil,
              action: () => {
                activeTab = 'connections';
                editConnection(activeConnection.uuid);
              },
            },
          ]
        : []),
      {
        label: iface.operstate === 'UP' ? 'Disable interface' : 'Enable interface',
        icon: Power,
        color: iface.operstate === 'UP' ? 'var(--color-warning)' : 'var(--color-success)',
        disabled: isLoopback,
        action: () => setInterfaceState(iface.ifname, iface.operstate !== 'UP'),
      },
      { label: '', divider: true },
      { label: 'Copy interface name', icon: Copy, action: () => copyText(iface.ifname, 'Interface name copied') },
      ...(iface.address && iface.address !== '00:00:00:00:00:00'
        ? [{ label: 'Copy MAC address', icon: Copy, action: () => copyText(iface.address, 'MAC address copied') }]
        : []),
      ...(addresses.length > 0
        ? [{ label: 'Copy IP addresses', icon: Copy, action: () => copyText(addresses.join(', '), 'IP addresses copied') }]
        : []),
    ];
  });

  function vpnProtocolLabel(vpn: any) {
    return vpn.vpn_type === 'wireguard' ? 'WireGuard' : 'OpenVPN';
  }

  /** WireGuard needs the server's public key; OpenVPN needs a name and gateway. */
  const vpnFormValid = $derived.by(() => {
    if (!vpnForm.name.trim()) return false;
    if (!vpnForm.gateway.trim()) return false;
    if (vpnForm.type === 'wireguard') {
      return (
        vpnForm.peerPublicKey.trim().length === 44 &&
        /^[A-Za-z0-9+/]{43}=$/.test(vpnForm.peerPublicKey.trim()) &&
        vpnForm.address.trim().length > 0
      );
    }
    return true;
  });

  async function pickVpnFile(field: 'caCert' | 'clientCert' | 'clientKey') {
    try {
      const selected = await open({
        multiple: false,
        directory: false,
        filters: [{ name: 'Certificates and keys', extensions: ['crt', 'pem', 'key', 'ca', 'cert'] }]
      });
      if (selected && typeof selected === 'string') {
        vpnForm[field] = selected;
      }
    } catch (e) {
      uiStore.addToast(`Failed to open file dialog: ${e}`, 'error');
    }
  }
  
  // ─── Real-Time Network & Subnet Calculations (Svelte 5 Reactive Runes) ───────

  function splitAddressParts(raw: string): string[] {
    return raw.split(/[,\s]+/).map((part) => part.trim()).filter(Boolean);
  }

  let ipv4Validation = $derived.by<Ipv4ValidationResult>(() => {
    if (!editConnectionData || editConnectionData['ipv4.method'] !== 'manual') {
      return {
        raw: '', ip: '', cidr: 24, maskStr: '255.255.255.0', wildcardStr: '0.0.0.255',
        networkIp: '', broadcastIp: '', firstUsableIp: '', lastUsableIp: '',
        totalHosts: 0, usableHosts: 0, scope: '', isNetworkAddress: false,
        isBroadcastAddress: false, isLoopback: false, isLinkLocal: false, isMulticast: false,
        isValid: true, errors: [], warnings: []
      };
    }
    const raw = editConnectionData['ipv4.addresses'] || '';
    const parts = splitAddressParts(raw);
    if (parts.length === 0) return validateIpv4WithCidr(raw);
    // The calculator describes the first address; every address is validated.
    const first = validateIpv4WithCidr(parts[0]);
    const extraErrors = parts.slice(1).flatMap((part) => validateIpv4WithCidr(part).errors);
    return {
      ...first,
      raw,
      errors: [...first.errors, ...extraErrors],
      isValid: first.isValid && extraErrors.length === 0
    };
  });

  let gatewayValidation = $derived.by<GatewayValidationResult>(() => {
    if (!editConnectionData || editConnectionData['ipv4.method'] !== 'manual') {
      return {
        raw: '', ip: '', isValid: true, inSameSubnet: true, isConflictWithHost: false,
        isNetworkOrBroadcast: false, suggestedGateway: '', errors: [], warnings: []
      };
    }
    return validateGateway(editConnectionData['ipv4.gateway'] || '', ipv4Validation);
  });

  let dnsValidation = $derived.by<DnsValidationResult>(() => {
    if (!editConnectionData || editConnectionData['ipv4.method'] === 'disabled') {
      return { raw: '', servers: [], isValid: true, errors: [] };
    }
    return validateDnsServers(editConnectionData['ipv4.dns'] || '');
  });

  let ipv6Validation = $derived.by<Ipv6ValidationResult>(() => {
    if (!editConnectionData || editConnectionData['ipv6.method'] !== 'manual') {
      return { raw: '', ip: '', prefix: 64, gateway: '', isValid: true, errors: [] };
    }
    const raw = editConnectionData['ipv6.addresses'] || '';
    const parts = splitAddressParts(raw);
    if (parts.length === 0) {
      return validateIpv6Address(raw, editConnectionData['ipv6.gateway'] || '');
    }
    const first = validateIpv6Address(parts[0], editConnectionData['ipv6.gateway'] || '');
    const extraErrors = parts
      .slice(1)
      .flatMap((part) => validateIpv6Address(part).errors);
    return {
      ...first,
      raw,
      errors: [...first.errors, ...extraErrors],
      isValid: first.isValid && extraErrors.length === 0
    };
  });

  let ipv6DnsValidation = $derived.by(() => {
    if (!editConnectionData || editConnectionData['ipv6.method'] !== 'manual') {
      return { raw: '', servers: [], isValid: true, errors: [] as string[] };
    }
    return validateIpv6DnsServers(editConnectionData['ipv6.dns'] || '');
  });

  let hasBlockingErrors = $derived.by<boolean>(() => {
    if (!editConnectionData) return false;
    if (editConnectionData['ipv4.method'] === 'manual') {
      if (!ipv4Validation.isValid || !gatewayValidation.isValid || !dnsValidation.isValid) {
        return true;
      }
    }
    if (editConnectionData['ipv6.method'] === 'manual') {
      if (!ipv6Validation.isValid || !ipv6DnsValidation.isValid) return true;
    }
    return false;
  });

  // ─── Subnet & IP Convenience Actions ─────────────────────────────────────────

  function handleMaskDropdownChange(newCidr: number) {
    if (!editConnectionData) return;
    const currentAddr = (editConnectionData['ipv4.addresses'] || '').trim();
    if (!currentAddr) {
      editConnectionData['ipv4.addresses'] = `192.168.1.10/${newCidr}`;
      return;
    }
    const ipPart = currentAddr.split('/')[0].trim();
    editConnectionData['ipv4.addresses'] = `${ipPart || '192.168.1.10'}/${newCidr}`;
  }

  function applyDnsPreset(preset: { primary: string; secondary: string; name: string }) {
    if (!editConnectionData) return;
    editConnectionData['ipv4.dns'] = `${preset.primary}, ${preset.secondary}`;
    uiStore.addToast(`Applied ${preset.name} DNS servers (${preset.primary}, ${preset.secondary})`, 'success');
  }

  function fixGateway(suggested: string) {
    if (!editConnectionData || !suggested) return;
    editConnectionData['ipv4.gateway'] = suggested;
    uiStore.addToast(`Gateway updated to ${suggested}`, 'info');
  }

  // ─── Data Fetching ───────────────────────────────────────────────────────────

  /**
   * nmcli's terse output escapes the ':' separator and '\' inside field values.
   * Splitting on a raw ':' truncates a profile named "Corp: US-East" and shifts
   * every following column, which makes the profile look like a different type
   * and can drop it from the list entirely.
   */
  function splitNmcliFields(line: string): string[] {
    const fields: string[] = [];
    let current = '';
    let escaped = false;

    for (const ch of line) {
      if (escaped) {
        current += ch;
        escaped = false;
      } else if (ch === '\\') {
        escaped = true;
      } else if (ch === ':') {
        fields.push(current);
        current = '';
      } else {
        current += ch;
      }
    }
    fields.push(current);
    return fields;
  }

  function unescapeNmcli(value: string): string {
    let result = '';
    let escaped = false;
    for (const ch of value) {
      if (escaped) {
        result += ch;
        escaped = false;
      } else if (ch === '\\') {
        escaped = true;
      } else {
        result += ch;
      }
    }
    if (escaped) result += '\\';
    return result;
  }

  /** Split one terse `key:value` line at the first unescaped colon. */
  function splitNmcliKeyValue(line: string): [string, string] | null {
    let escaped = false;
    for (let index = 0; index < line.length; index += 1) {
      const ch = line[index];
      if (escaped) {
        escaped = false;
      } else if (ch === '\\') {
        escaped = true;
      } else if (ch === ':') {
        return [line.slice(0, index), unescapeNmcli(line.slice(index + 1))];
      }
    }
    return null;
  }

  function isLoopbackInterface(name: string | undefined | null): boolean {
    const value = (name || '').trim().toLowerCase();
    return value === 'lo' || value.startsWith('loopback');
  }

  function isLoopbackConnection(conn: any): boolean {
    return isLoopbackInterface(conn?.name) || isLoopbackInterface(conn?.device);
  }

  async function copyText(text: string, label: string) {
    try {
      await navigator.clipboard.writeText(text);
      uiStore.addToast(label, 'info');
    } catch (e) {
      uiStore.addToast(`Could not copy: ${e}`, 'error');
    }
  }

  function menuPoint(e: MouseEvent): { x: number; y: number } {
    const fromKeyboard = e.type === 'click' && e.clientX === 0 && e.clientY === 0;
    const rect = fromKeyboard
      ? (e.currentTarget as HTMLElement | null)?.getBoundingClientRect()
      : null;
    return rect ? { x: rect.left, y: rect.bottom + 4 } : { x: e.clientX, y: e.clientY };
  }

  function openConnectionMenu(e: MouseEvent, conn: any) {
    e.preventDefault();
    e.stopPropagation();
    connectionMenu = { ...menuPoint(e), open: true, conn };
  }

  function openInterfaceMenu(e: MouseEvent, iface: any) {
    e.preventDefault();
    e.stopPropagation();
    interfaceMenu = { ...menuPoint(e), open: true, iface };
  }

  async function loadVpnProfiles() {
    loadingVpn = true;
    try {
      vpnProfiles = await invoke<any[]>('network_get_vpn_profiles');
    } catch(e) {
      console.error("Failed to load VPN profiles", e);
      uiStore.addToast(`Failed to load VPN profiles: ${e}`, 'error');
    } finally {
      loadingVpn = false;
    }
  }

  async function loadData() {
    loading = true;
    loadError = '';
    selectedConnectionUuid = null;
    editConnectionData = null;
    statusStore.setBusy('Loading network information…');
    try {
      const ifacesRaw: string = await invoke('network_get_interfaces');
      interfaces = JSON.parse(ifacesRaw);
      dnsInfo = await invoke('network_get_dns');
      
      const connsRaw: string = await invoke('network_list_connections');
      connections = connsRaw.split('\n').filter(l => l.trim()).map(line => {
        const parts = splitNmcliFields(line);
        return {
          uuid: parts[0] ?? '',
          name: parts[1] ?? '',
          type: parts[2] ?? '',
          device: parts[3] ?? '',
          state: parts[4] ?? ''
        };
      });

      await loadVpnProfiles();
      statusStore.setLastCommand('nmcli connection show', 0, true);
    } catch (e) {
      console.error(e);
      loadError = String(e);
      statusStore.setLastCommand('nmcli connection show', 1, false);
      uiStore.addToast(`Failed to load network information: ${e}`, 'error');
    } finally {
      loading = false;
      statusStore.clearBusy();
    }
  }

  async function editConnection(uuid: string) {
    if (uuid === '') {
      // New connection profile defaults
      editConnectionData = { 
        'connection.id': 'New Connection',
        'connection.type': '802-3-ethernet',
        'connection.autoconnect': 'yes',
        '802-11-wireless.ssid': '',
        '802-11-wireless-security.key-mgmt': 'wpa-psk',
        'connection.interface-name': 'br0',
        'ipv4.method': 'auto', 
        'ipv6.method': 'auto', 
        'ipv4.addresses': '', 
        'ipv4.gateway': '', 
        'ipv4.dns': '',
        'ipv6.addresses': '',
        'ipv6.gateway': '',
        'ipv6.dns': ''
      };
      editingWasActive = false;
      wifiPassword = '';
      bridgePort = '';
      selectedConnectionUuid = uuid;
      editorOriginalSnapshot = JSON.stringify(editConnectionData);
      return;
    }
    
    statusStore.setBusy('Loading connection properties…');
    try {
      const raw: string = await invoke('network_get_connection', { uuid });
      const parsed: any = {};
      raw.split('\n').forEach(line => {
        const pair = splitNmcliKeyValue(line);
        if (pair) parsed[pair[0]] = pair[1];
      });
      editConnectionData = parsed;
      wifiPassword = '';
      bridgePort = '';
      editingWasActive =
        connections.find((candidate) => candidate.uuid === uuid)?.state === 'activated';
      selectedConnectionUuid = uuid;
      editorOriginalSnapshot = JSON.stringify(editConnectionData);
      statusStore.setLastCommand(`nmcli connection show ${uuid}`, 0, true);
    } catch(e) {
      console.error(e);
      statusStore.setLastCommand(`nmcli connection show ${uuid}`, 1, false);
      uiStore.addToast(`Failed to load the connection: ${e}`, 'error');
    }
    statusStore.clearBusy();
  }

  async function saveConnection() {
    const isNew = selectedConnectionUuid === '';
    const connectionType = editConnectionData?.['connection.type'];
    if (!String(editConnectionData?.['connection.id'] || '').trim()) {
      uiStore.addToast('A connection profile name is required.', 'warning');
      return;
    }
    if (isNew && connectionType === '802-11-wireless') {
      const ssid = String(editConnectionData['802-11-wireless.ssid'] || '').trim();
      if (!ssid || ssid.length > 32) {
        uiStore.addToast('A Wi-Fi SSID of 1–32 characters is required.', 'warning');
        return;
      }
      if (
        editConnectionData['802-11-wireless-security.key-mgmt'] === 'wpa-psk' &&
        (wifiPassword.length < 8 || wifiPassword.length > 63)
      ) {
        uiStore.addToast('A WPA-PSK passphrase must be 8–63 characters.', 'warning');
        return;
      }
    }
    if (isNew && connectionType === 'bridge') {
      const bridgeName = String(editConnectionData['connection.interface-name'] || '').trim();
      if (!/^[A-Za-z0-9][A-Za-z0-9_.:-]{0,14}$/.test(bridgeName)) {
        uiStore.addToast('Enter a valid bridge interface name (max 15 characters).', 'warning');
        return;
      }
      if (!bridgePort || bridgePort === bridgeName || isLoopbackInterface(bridgePort)) {
        uiStore.addToast('Choose a physical interface for the bridge port.', 'warning');
        return;
      }
    }
    if (hasBlockingErrors) {
      const errorList = [
        ...ipv4Validation.errors,
        ...gatewayValidation.errors,
        ...dnsValidation.errors,
        ...ipv6Validation.errors,
        ...ipv6DnsValidation.errors
      ];
      uiStore.addToast(`Cannot save: ${errorList[0] || 'Please resolve network configuration errors.'}`, 'error');
      return;
    }

    isSaving = true;
    statusStore.setBusy('Saving connection settings…');
    
    try {
      const ipv4Manual = editConnectionData['ipv4.method'] === 'manual';
      const ipv6Manual = editConnectionData['ipv6.method'] === 'manual';
      const settings: Record<string, string> = {
        'ipv4.method': editConnectionData['ipv4.method'],
        'ipv4.addresses': ipv4Manual ? (editConnectionData['ipv4.addresses'] || '') : '',
        'ipv4.gateway': ipv4Manual ? (editConnectionData['ipv4.gateway'] || '') : '',
        'ipv4.dns': editConnectionData['ipv4.method'] === 'disabled' ? '' : (editConnectionData['ipv4.dns'] || ''),
        'ipv6.method': editConnectionData['ipv6.method'] || 'auto',
        'ipv6.addresses': ipv6Manual ? (editConnectionData['ipv6.addresses'] || '') : '',
        'ipv6.gateway': ipv6Manual ? (editConnectionData['ipv6.gateway'] || '') : '',
        'ipv6.dns': ipv6Manual ? (editConnectionData['ipv6.dns'] || '') : '',
        'connection.autoconnect': editConnectionData['connection.autoconnect'] === 'no' ? 'no' : 'yes',
      };

      settings['connection.id'] = editConnectionData['connection.id'];
      if (isNew) {
        settings['connection.type'] = connectionType;
        if (connectionType === '802-11-wireless') {
          settings['802-11-wireless.ssid'] = String(
            editConnectionData['802-11-wireless.ssid'] || ''
          ).trim();
          settings['802-11-wireless.mode'] = 'infrastructure';
          const security = editConnectionData['802-11-wireless-security.key-mgmt'] || 'wpa-psk';
          settings['802-11-wireless-security.key-mgmt'] = security;
        }
        if (connectionType === 'bridge') {
          settings['connection.interface-name'] = String(
            editConnectionData['connection.interface-name'] || ''
          ).trim();
        }
      }

      if (isNew && connectionType === 'bridge') {
        // The backend creates the bridge and its port together, and rolls the
        // bridge back if the port profile cannot be added.
        await invoke('network_create_bridge', {
          name: editConnectionData['connection.id'],
          bridgeInterface: String(editConnectionData['connection.interface-name'] || '').trim(),
          portInterface: bridgePort,
          settings,
        });
      } else {
        await invoke('network_save_connection', { uuid: selectedConnectionUuid, settings });

        // The PSK is deliberately not part of `settings`: it is written to the
        // root-only keyfile by the helper over stdin, never through argv.
        if (
          isNew &&
          connectionType === '802-11-wireless' &&
          editConnectionData['802-11-wireless-security.key-mgmt'] === 'wpa-psk' &&
          wifiPassword
        ) {
          try {
            await invoke('network_store_connection_secret', {
              connection: editConnectionData['connection.id'],
              kind: 'wifi-psk',
              secret: wifiPassword,
            });
          } catch (secretError) {
            // The profile itself exists; do not pretend the whole save failed.
            uiStore.addToast(
              `Wi-Fi profile created, but its password could not be stored: ${secretError}`,
              'warning'
            );
          }
        }
      }
      statusStore.setLastCommand(`nmcli connection modify ${selectedConnectionUuid || 'new'}`, 0, true);
      uiStore.addToast('Connection settings saved successfully', 'success');
      
      // Reapply the profile only when it was active before editing; saving an
      // inactive profile must not silently activate it.
      if (selectedConnectionUuid && editingWasActive) {
        await invoke('network_up_connection', { uuid: selectedConnectionUuid }).catch(() => {});
      }
      
      wifiPassword = '';
      bridgePort = '';
      await loadData();
      activeTab = 'connections';
    } catch(e: any) {
      uiStore.addToast(`Error saving connection: ${e}`, 'error');
      statusStore.setLastCommand(`nmcli connection modify`, 1, false);
    } finally {
      isSaving = false;
      statusStore.clearBusy();
    }
  }
  
  function deleteConnection(uuid: string, name?: string) {
    uiStore.confirm(
      'Delete Connection Profile',
      `Are you sure you want to delete${name ? ` "${name}"` : ' this connection profile'}? This cannot be undone.`,
      () => doDeleteConnection(uuid),
      true
    );
  }

  async function doDeleteConnection(uuid: string) {
    statusStore.setBusy('Deleting connection…');
    try {
      await invoke('network_delete_connection', { uuid });
      statusStore.setLastCommand(`nmcli connection delete ${uuid}`, 0, true);
      uiStore.addToast('Connection profile deleted', 'info');
      await loadData();
      selectedConnectionUuid = null;
    } catch(e) {
      uiStore.addToast(`Error deleting connection: ${e}`, 'error');
      statusStore.setLastCommand(`nmcli connection delete ${uuid}`, 1, false);
    }
    statusStore.clearBusy();
  }

  async function activateConnection(uuid: string) {
    connectionBusyUuid = uuid;
    statusStore.setBusy('Activating connection…');
    try {
      await invoke('network_up_connection', { uuid });
      statusStore.setLastCommand(`nmcli connection up ${uuid}`, 0, true);
      uiStore.addToast('Connection activated', 'success');
      await loadData();
    } catch (e) {
      uiStore.addToast(`Could not activate connection: ${e}`, 'error');
      statusStore.setLastCommand(`nmcli connection up ${uuid}`, 1, false);
    } finally {
      connectionBusyUuid = null;
      statusStore.clearBusy();
    }
  }

  async function disconnectConnection(uuid: string) {
    connectionBusyUuid = uuid;
    statusStore.setBusy('Disconnecting…');
    try {
      await invoke('network_down_connection', { uuid });
      statusStore.setLastCommand(`nmcli connection down ${uuid}`, 0, true);
      uiStore.addToast('Connection deactivated', 'info');
      await loadData();
    } catch(e) {
      uiStore.addToast(`Error disconnecting: ${e}`, 'error');
      statusStore.setLastCommand(`nmcli connection down ${uuid}`, 1, false);
    } finally {
      connectionBusyUuid = null;
      statusStore.clearBusy();
    }
  }

  function setInterfaceState(iface: string, up: boolean) {
    if (up) {
      void applyInterfaceState(iface, true);
      return;
    }
    uiStore.confirm(
      'Disable Network Interface',
      `Disable "${iface}"? Any SSH/VNC session and every service using this interface will lose its connection immediately.`,
      () => void applyInterfaceState(iface, false),
      true
    );
  }

  async function applyInterfaceState(iface: string, up: boolean) {
    statusStore.setBusy(up ? 'Enabling interface…' : 'Disabling interface…');
    try {
      await invoke('network_set_interface_state', { iface, up });
      statusStore.setLastCommand(`ip link set ${iface} ${up ? 'up' : 'down'}`, 0, true);
      uiStore.addToast(`Interface ${iface} turned ${up ? 'UP' : 'DOWN'}`, 'success');
      await loadData();
    } catch(e) {
      uiStore.addToast(`Error setting interface state: ${e}`, 'error');
      statusStore.setLastCommand(`ip link set ${iface} ${up ? 'up' : 'down'}`, 1, false);
    }
    statusStore.clearBusy();
  }

  async function importVpnFile() {
    try {
      const selected = await open({
        multiple: false,
        directory: false,
        filters: [
          { name: 'VPN Configuration (*.ovpn, *.conf)', extensions: ['ovpn', 'conf'] }
        ]
      });
      
      if (!selected || typeof selected !== 'string') return;
      
      statusStore.setBusy('Importing VPN profile…');
      const res = await invoke<string>('network_import_vpn_profile', {
        name: '',
        filePath: selected
      });
      
      uiStore.addToast(res, 'success');
      await loadData();
    } catch (e) {
      console.error(e);
      uiStore.addToast(`Import failed: ${e}`, 'error');
    } finally {
      statusStore.clearBusy();
    }
  }

  async function handleCreateVpn() {
    if (!vpnForm.gateway.trim()) {
      uiStore.addToast('Gateway/Endpoint is required', 'warning');
      return;
    }
    if (!vpnFormValid) {
      uiStore.addToast(
        vpnForm.type === 'wireguard'
          ? 'WireGuard profiles need a peer public key'
          : 'Profile name and gateway are required',
        'warning'
      );
      return;
    }
    
    statusStore.setBusy('Creating VPN profile…');
    try {
      const res = await invoke<string>('network_create_vpn_profile', {
        name: vpnForm.name,
        vpnType: vpnForm.type,
        gateway: vpnForm.gateway.trim(),
        username: vpnForm.type === 'openvpn' ? (vpnForm.username || null) : null,
        password: vpnForm.type === 'openvpn' ? (vpnForm.password || null) : null,
        peerPublicKey: vpnForm.type === 'wireguard' ? vpnForm.peerPublicKey.trim() : null,
        address: vpnForm.type === 'wireguard' ? vpnForm.address.trim() : null,
        caCert: vpnForm.type === 'openvpn' ? (vpnForm.caCert || null) : null,
        clientCert: vpnForm.type === 'openvpn' ? (vpnForm.clientCert || null) : null,
        clientKey: vpnForm.type === 'openvpn' ? (vpnForm.clientKey || null) : null
      });
      
      uiStore.addToast(res, 'success');
      showVpnDrawer = false;
      vpnForm.peerPublicKey = '';
      vpnForm.address = '';
      vpnForm.caCert = '';
      vpnForm.clientCert = '';
      vpnForm.clientKey = '';
      await loadData();
    } catch (e) {
      console.error(e);
      uiStore.addToast(`Creation failed: ${e}`, 'error');
    } finally {
      statusStore.clearBusy();
    }
  }

  async function connectVpn(uuid: string) {
    vpnBusyUuid = uuid;
    statusStore.setBusy('Connecting VPN…');
    try {
      await invoke('network_up_connection', { uuid });
      uiStore.addToast('VPN Connected successfully', 'success');
      await loadData();
    } catch(e) {
      uiStore.addToast(`VPN Connection failed: ${e}`, 'error');
    } finally {
      vpnBusyUuid = null;
      statusStore.clearBusy();
    }
  }

  async function disconnectVpn(uuid: string) {
    vpnBusyUuid = uuid;
    statusStore.setBusy('Disconnecting VPN…');
    try {
      await invoke('network_down_connection', { uuid });
      uiStore.addToast('VPN disconnected', 'info');
      await loadData();
    } catch(e) {
      uiStore.addToast(`Error disconnecting VPN: ${e}`, 'error');
    } finally {
      vpnBusyUuid = null;
      statusStore.clearBusy();
    }
  }

  onMount(() => {
    void loadData();
    const unregister = uiStore.registerLeaveGuard(() => editorDirty);
    return unregister;
  });

  function closeEditor() {
    if (!editorDirty) {
      selectedConnectionUuid = null;
      editConnectionData = null;
      return;
    }
    uiStore.confirm(
      'Discard unsaved connection changes?',
      'The settings you changed in this connection have not been saved.',
      () => {
        selectedConnectionUuid = null;
        editConnectionData = null;
      },
      true
    );
  }
</script>

<div class="module-page">
  <PageHeader title="Advanced Network" description="Manage network interfaces, connection profiles, subnets, and routing" />

  {#if selectedConnectionUuid !== null}
<NetworkConnectionEditor
{activateConnection}
{applyDnsPreset}
bind:bridgePort
{closeEditor}
{deleteConnection}
{disconnectConnection}
{dnsValidation}
{editConnectionData}
{editingWasActive}
{fixGateway}
{gatewayValidation}
{handleMaskDropdownChange}
{hasBlockingErrors}
{interfaces}
{ipv4Validation}
{ipv6DnsValidation}
{ipv6Validation}
{isLoopbackInterface}
{isSaving}
{saveConnection}
{selectedConnectionUuid}
bind:wifiPassword
/>
  {:else}
<NetworkTabsView
bind:activeTab
{connectVpn}
bind:connectionFilter
bind:connectionStatusFilter
{connectionStatusOptions}
{connections}
{copyText}
{deleteConnection}
{disconnectVpn}
{dnsInfo}
{editConnection}
{filteredConnections}
{filteredInterfaces}
{filteredVpnProfiles}
{importVpnFile}
bind:interfaceFilter
{interfaces}
{isLoopbackConnection}
{isLoopbackInterface}
{loadData}
{loadError}
{loading}
{loadingVpn}
{openConnectionMenu}
{openInterfaceMenu}
{setInterfaceState}
bind:showVpnDrawer
{vpnBusyUuid}
bind:vpnFilter
{vpnProfiles}
{vpnProtocolLabel}
/>
  {/if}

  <ContextMenu
    bind:isOpen={connectionMenu.open}
    x={connectionMenu.x}
    y={connectionMenu.y}
    icon={Network}
    title={connectionMenu.conn?.name ?? ''}
    subtitle={connectionMenu.conn
      ? `${connectionMenu.conn.type} · ${connectionMenu.conn.device || 'no device'}`
      : ''}
    badge={connectionMenu.conn
      ? {
          text: connectionMenu.conn.state === 'activated' ? 'Active' : 'Inactive',
          variant: connectionMenu.conn.state === 'activated' ? 'success' : 'muted',
        }
      : undefined}
    items={connectionMenuItems}
    minWidth="280px"
  />

  <ContextMenu
    bind:isOpen={interfaceMenu.open}
    x={interfaceMenu.x}
    y={interfaceMenu.y}
    icon={Hash}
    title={interfaceMenu.iface?.ifname ?? ''}
    subtitle={interfaceMenu.iface
      ? `${interfaceMenu.iface.link_type} · ${interfaceMenu.iface.operstate}`
      : ''}
    badge={interfaceMenu.iface
      ? {
          text: interfaceMenu.iface.operstate,
          variant: interfaceMenu.iface.operstate === 'UP' ? 'success' : 'muted',
        }
      : undefined}
    items={interfaceMenuItems}
    minWidth="250px"
  />

  <NetworkVpnDrawer
{handleCreateVpn}
{pickVpnFile}
bind:showVpnDrawer
{vpnForm}
{vpnFormValid}
/>
</div>

<style>

</style>
