<script lang="ts">
  import Button from '../components/ui/Button.svelte';
  import Input from '../components/ui/Input.svelte';
  import Badge from '../components/ui/Badge.svelte';
  import PageHeader from '../components/PageHeader.svelte';
  import EmptyState from '../components/ui/EmptyState.svelte';

  import { ShieldAlert, ShieldCheck, Power, RefreshCw, Network, Sparkles, Server, ListFilter } from '@lucide/svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { onMount } from 'svelte';
  import { uiStore } from '../stores/ui.svelte.ts';
  import { statusStore } from '../stores/status.svelte.ts';
  import { aiStore } from '../stores/aiStore.svelte.ts';
  import FirewallContentView from './firewall-manager/FirewallContentView.svelte';

  // ── Types ────────────────────────────────────────────────────────────────────

  interface FirewallState {
    is_running: boolean;
    is_panic: boolean;
    active_zones: string[];
    default_zone: string;
    backend: string;
    zones: string[];
  }

  interface ZoneRules {
    zone: string;
    services: string[];
    ports: string[];
  }

  interface PortListenerInfo {
    port: number;
    proto: string;
    is_listening: boolean;
    process_name: string;
    pid: string;
    address: string;
  }

  type SubTab = 'rules' | 'rich' | 'interfaces';

  // ── State ────────────────────────────────────────────────────────────────────

  let firewallState = $state<FirewallState | null>(null);
  let loading = $state(true);
  let loadError = $state('');

  let activeZone = $state('');
  let rules = $state<ZoneRules | null>(null);
  let loadingRules = $state(false);
  let rulesError = $state('');

  let newPort = $state('');
  let newService = $state('');
  let portCheckResult = $state<PortListenerInfo | null>(null);
  let portCheckError = $state('');
  let checkingPort = $state(false);
  let portDebounceTimer: ReturnType<typeof setTimeout> | null = null;

  let activeSubTab = $state<SubTab>(
    uiStore.targetSubTab && ['rules', 'rich', 'interfaces'].includes(uiStore.targetSubTab)
      ? (uiStore.targetSubTab as SubTab)
      : 'rules'
  );
  if (uiStore.targetSubTab && ['rules', 'rich', 'interfaces'].includes(uiStore.targetSubTab)) {
    uiStore.targetSubTab = null;
  }

  let richRules = $state<string[]>([]);
  let zoneInterfaces = $state<string[]>([]);
  let allInterfaces = $state<string[]>([]);
  let loadingRich = $state(false);
  let loadingInterfaces = $state(false);
  let richError = $state('');
  let interfacesError = $state('');
  let richSearch = $state('');
  let interfaceToBind = $state('');

  let ruleBuilder = $state({
    family: 'ipv4',
    source: '',
    dest: '',
    elemType: 'service',
    elemVal: '',
    action: 'accept'
  });

  let aiPromptInput = $state('');
  let showAiPromptBox = $state(false);

  // ── Derived ──────────────────────────────────────────────────────────────────

  let isUfw = $derived(firewallState?.backend === 'ufw');
  let supportsRich = $derived(!isUfw && !!firewallState?.is_running);
  let supportsInterfaces = $derived(!isUfw && !!firewallState?.is_running);
  let zones = $derived(
    firewallState
      ? ((firewallState.zones?.length ?? 0) > 0 ? firewallState.zones : firewallState.active_zones)
      : []
  );
  let activeZoneSet = $derived(new Set(firewallState?.active_zones ?? []));
  let activeZoneIsDefault = $derived(activeZone !== '' && activeZone === firewallState?.default_zone);
  let availableInterfaces = $derived(
    allInterfaces.filter((iface) => !zoneInterfaces.includes(iface))
  );
  let filteredRichRules = $derived.by(() => {
    const query = richSearch.trim().toLowerCase();
    return query
      ? richRules.filter((rule) => rule.toLowerCase().includes(query))
      : richRules;
  });
  let richPreview = $derived.by(() =>
    ruleBuilder.elemVal.trim() ? composeRichRule() : ''
  );
  let subTabs = $derived([
    { id: 'rules', label: 'Basic Rules', icon: ShieldCheck, count: (rules?.services.length ?? 0) + (rules?.ports.length ?? 0) },
    ...(supportsRich ? [{ id: 'rich', label: 'Rich Rules', icon: ListFilter, count: richRules.length }] : []),
    ...(supportsInterfaces ? [{ id: 'interfaces', label: 'Interfaces', icon: Network, count: zoneInterfaces.length }] : [])
  ]);

  // ── SSH lockout guard plumbing ───────────────────────────────────────────────
  // Kept byte-for-byte compatible with the helper's fail-closed semantics.

  function portNumber(value: string): number | null {
    return /^\d+$/.test(value) ? Number(value) : null;
  }

  function portStringCovers22(port: string): boolean {
    const parts = port.split('/')[0].split('-');
    if (parts.length > 2) return true;
    const start = portNumber(parts[0]);
    const end = portNumber(parts[parts.length - 1]);
    if (start === null || end === null || start > 65535 || end > 65535) return true;
    return start <= 22 && 22 <= end;
  }

  function ruleRemovalCutsSsh(type: 'port' | 'service', val: string): boolean {
    return (type === 'service' && val === 'ssh') || (type === 'port' && portStringCovers22(val));
  }

  function richRuleBlocksSsh(): boolean {
    return (
      (ruleBuilder.action === 'drop' || ruleBuilder.action === 'reject') &&
      ((ruleBuilder.elemType === 'service' && ruleBuilder.elemVal.trim() === 'ssh') ||
        (ruleBuilder.elemType === 'port' && portStringCovers22(ruleBuilder.elemVal.trim())))
    );
  }

  function handleSshConfirmation(error: unknown, context: string, retry: () => Promise<void>) {
    const message = String(error);
    if (message.startsWith('CONFIRMATION_REQUIRED:')) {
      uiStore.confirm('SSH Session At Risk', message, retry, true);
    } else {
      uiStore.addToast(`${context}: ${message}`, 'error');
    }
  }

  function composeRichRule(): string {
    let rule = `rule family="${ruleBuilder.family}"`;
    if (ruleBuilder.source.trim()) {
      rule += ` source address="${ruleBuilder.source.trim()}"`;
    }
    if (ruleBuilder.dest.trim()) {
      rule += ` destination address="${ruleBuilder.dest.trim()}"`;
    }
    if (ruleBuilder.elemType === 'service') {
      rule += ` service name="${ruleBuilder.elemVal.trim()}"`;
    } else if (ruleBuilder.elemType === 'port') {
      let val = ruleBuilder.elemVal.trim();
      if (/^\d+$/.test(val)) val += '/tcp';
      const parts = val.split('/');
      rule += parts.length === 2
        ? ` port port="${parts[0]}" protocol="${parts[1]}"`
        : ` port port="${val}" protocol="tcp"`;
    } else {
      rule += ` protocol value="${ruleBuilder.elemVal.trim()}"`;
    }
    rule += ` ${ruleBuilder.action}`;
    return rule;
  }

  // ── Loading ──────────────────────────────────────────────────────────────────

  onMount(() => {
    loadState();
    return () => {
      if (portDebounceTimer) clearTimeout(portDebounceTimer);
    };
  });

  async function loadState() {
    loading = true;
    loadError = '';
    rulesError = '';
    richError = '';
    interfacesError = '';
    statusStore.setBusy('Loading firewall state…');
    try {
      const state = await invoke<FirewallState>('get_firewall_state');
      firewallState = state;
      if (!state.is_running) {
        rules = null;
        richRules = [];
        zoneInterfaces = [];
        allInterfaces = [];
        activeZone = state.default_zone || '';
        return;
      }

      const knownZones = (state.zones?.length ?? 0) > 0 ? state.zones : state.active_zones;
      const preferred =
        (activeZone && knownZones.includes(activeZone) ? activeZone : '') ||
        (state.default_zone && knownZones.includes(state.default_zone) ? state.default_zone : '') ||
        state.active_zones[0] ||
        knownZones[0] ||
        '';

      activeZone = preferred;
      if (state.backend === 'ufw' && activeSubTab !== 'rules') activeSubTab = 'rules';
      if (preferred) {
        await loadRules(preferred);
      } else {
        rules = { zone: '', services: [], ports: [] };
        richRules = [];
        zoneInterfaces = [];
        allInterfaces = [];
      }
      statusStore.setLastCommand('firewall-cmd --state', 0, true);
    } catch (e) {
      loadError = String(e);
      firewallState = null;
      statusStore.setLastCommand('firewall-cmd', 1, false);
    } finally {
      loading = false;
      statusStore.clearBusy();
    }
  }

  async function loadRules(zone: string) {
    if (!zone) return;
    loadingRules = true;
    rulesError = '';
    try {
      rules = await invoke<ZoneRules>('get_zone_rules', { zone });
      statusStore.setLastCommand(`firewall-cmd --zone=${zone} --list-all`, 0, true);
      if (firewallState?.backend !== 'ufw') {
        await Promise.allSettled([loadRichRules(zone), loadInterfaces(zone)]);
      }
    } catch (e) {
      rulesError = String(e);
      statusStore.setLastCommand(`firewall-cmd --zone=${zone} --list-all`, 1, false);
    } finally {
      loadingRules = false;
    }
  }

  async function loadRichRules(zone: string) {
    if (!zone || isUfw) return;
    loadingRich = true;
    richError = '';
    try {
      richRules = await invoke<string[]>('firewall_get_rich_rules', { zone });
    } catch (e) {
      richError = String(e);
    } finally {
      loadingRich = false;
    }
  }

  async function loadInterfaces(zone: string) {
    if (!zone || isUfw) return;
    loadingInterfaces = true;
    interfacesError = '';
    try {
      zoneInterfaces = await invoke<string[]>('firewall_get_zone_interfaces', { zone });
      allInterfaces = await invoke<string[]>('firewall_get_all_interfaces');
      if (interfaceToBind && zoneInterfaces.includes(interfaceToBind)) {
        interfaceToBind = '';
      }
    } catch (e) {
      interfacesError = String(e);
    } finally {
      loadingInterfaces = false;
    }
  }

  function selectZone(zone: string) {
    if (zone === activeZone) return;
    activeZone = zone;
    if (firewallState?.backend === 'ufw' && activeSubTab !== 'rules') activeSubTab = 'rules';
    portCheckResult = null;
    portCheckError = '';
    loadRules(zone);
  }

  // ── Port listener checker ────────────────────────────────────────────────────

  function handlePortInput(value: string) {
    newPort = value;
    if (portDebounceTimer) clearTimeout(portDebounceTimer);
    const cleaned = value.trim();
    portCheckError = '';
    if (!cleaned) {
      portCheckResult = null;
      return;
    }
    const parts = cleaned.split('/');
    const portNum = parseInt(parts[0], 10);
    const proto = parts.length > 1 ? parts[1] : 'tcp';
    if (Number.isNaN(portNum) || portNum <= 0 || portNum > 65535) {
      portCheckResult = null;
      return;
    }
    portDebounceTimer = setTimeout(async () => {
      checkingPort = true;
      try {
        portCheckResult = await invoke<PortListenerInfo>('firewall_check_port_listener', { port: portNum, proto });
      } catch (e) {
        portCheckResult = null;
        portCheckError = String(e);
      } finally {
        checkingPort = false;
      }
    }, 220);
  }

  function listenerScope(address: string): string {
    if (!address) return '';
    if (address.startsWith('0.0.0.0:') || address.startsWith('[::]:') || address.startsWith('*:')) {
      return 'All interfaces';
    }
    if (address.startsWith('127.') || address.startsWith('[::1]')) return 'Loopback only';
    return 'Specific address';
  }

  // ── Basic rules ──────────────────────────────────────────────────────────────

  async function addRule(type: 'port' | 'service') {
    let val = type === 'port' ? newPort.trim() : newService.trim().toLowerCase();
    if (!val) return;
    if (type === 'port' && /^\d+$/.test(val)) val += '/tcp';

    const helperZone = firewallState?.backend === 'ufw' ? '' : activeZone;
    statusStore.setBusy(`Adding ${type} ${val}…`);
    try {
      await invoke('modify_firewall_rule', { zone: helperZone, ruleType: type, value: val, add: true });
      statusStore.setLastCommand(`${isUfw ? 'ufw' : 'firewall-cmd --zone=' + activeZone} --add-${type}=${val}`, 0, true);
      uiStore.addToast(`Added ${type} ${val}.`, 'success');
      if (type === 'port') {
        newPort = '';
        portCheckResult = null;
        portCheckError = '';
      } else {
        newService = '';
      }
      await loadRules(activeZone);
    } catch (e) {
      statusStore.setLastCommand(`${isUfw ? 'ufw' : 'firewall-cmd --zone=' + activeZone} --add-${type}=${val}`, 1, false);
      uiStore.handleError(e, `Failed to add ${type}`);
    } finally {
      statusStore.clearBusy();
    }
  }

  function confirmRemoveRule(type: 'port' | 'service', val: string) {
    const viewZone = activeZone;
    const helperZone = firewallState?.backend === 'ufw' ? '' : viewZone;
    const message = ruleRemovalCutsSsh(type, val)
      ? `WARNING: ${val} is what your active SSH session is connected through. Removing it can cut off your session and permanently lock you out of the firewall.`
      : `Remove ${type} ${val} from ${isUfw ? 'UFW' : `zone ${viewZone}`}? This closes the corresponding inbound access.`;
    uiStore.confirm(
      `Remove ${type === 'port' ? 'Port' : 'Service'}`,
      message,
      () => doRemoveRule(viewZone, helperZone, type, val),
      true
    );
  }

  async function doRemoveRule(viewZone: string, helperZone: string, type: 'port' | 'service', val: string, confirmed = false) {
    statusStore.setBusy(`Removing ${type} ${val}…`);
    const label = isUfw ? 'ufw' : `firewall-cmd --zone=${viewZone}`;
    try {
      await invoke('modify_firewall_rule', { zone: helperZone, ruleType: type, value: val, add: false, confirmed });
      statusStore.setLastCommand(`${label} --remove-${type}=${val}`, 0, true);
      uiStore.addToast(`Removed ${type} ${val}.`, 'success');
      await loadRules(viewZone);
    } catch (e) {
      statusStore.setLastCommand(`${label} --remove-${type}=${val}`, 1, false);
      handleSshConfirmation(e, `Failed to remove ${type} ${val}`, () =>
        doRemoveRule(viewZone, helperZone, type, val, true)
      );
    } finally {
      statusStore.clearBusy();
    }
  }

  // ── Rich rules ───────────────────────────────────────────────────────────────

  async function addRichRule() {
    if (!ruleBuilder.elemVal.trim()) {
      uiStore.addToast('A service, port, or protocol value is required.', 'warning');
      return;
    }
    const zone = activeZone;
    const rule = composeRichRule();

    const submit = async (confirmed: boolean) => {
      statusStore.setBusy('Adding rich rule…');
      try {
        await invoke('firewall_modify_rich_rule', { zone, rule, add: true, confirmed });
        uiStore.addToast('Rich rule added.', 'success');
        ruleBuilder.elemVal = '';
        ruleBuilder.source = '';
        ruleBuilder.dest = '';
        await loadRichRules(zone);
      } catch (e) {
        handleSshConfirmation(e, 'Failed to add rich rule', () => submit(true));
      } finally {
        statusStore.clearBusy();
      }
    };

    if (richRuleBlocksSsh()) {
      uiStore.confirm(
        'SSH Rule May Cut Your Connection',
        `This ${ruleBuilder.action} rule targets SSH and can interrupt your active SSH session, possibly locking you out of the firewall.`,
        () => submit(true),
        true
      );
    } else {
      await submit(false);
    }
  }

  function askRemoveRichRule(rule: string) {
    uiStore.confirm(
      'Remove rich rule',
      `Remove this rich rule from zone ${activeZone}? Traffic it currently matches will be evaluated by the remaining rules.`,
      () => doRemoveRichRule(rule),
      false
    );
  }

  async function doRemoveRichRule(rule: string) {
    statusStore.setBusy('Removing rich rule…');
    try {
      await invoke('firewall_modify_rich_rule', { zone: activeZone, rule, add: false, confirmed: false });
      uiStore.addToast('Rich rule removed.', 'success');
      await loadRichRules(activeZone);
    } catch (e) {
      uiStore.addToast(`Failed to remove rich rule: ${e}`, 'error');
    } finally {
      statusStore.clearBusy();
    }
  }

  // ── Interface bindings ───────────────────────────────────────────────────────

  async function bindInterface(zone: string, iface: string, confirmed = false) {
    if (!zone || !iface) return;
    statusStore.setBusy(`Binding ${iface} to ${zone}…`);
    try {
      await invoke('firewall_change_interface_zone', { zone, interface: iface, confirmed });
      uiStore.addToast(`Interface ${iface} bound to ${zone}.`, 'success');
      interfaceToBind = '';
      await loadInterfaces(activeZone);
      await loadState();
    } catch (e) {
      handleSshConfirmation(e, `Failed to bind interface ${iface}`, () =>
        bindInterface(zone, iface, true)
      );
    } finally {
      statusStore.clearBusy();
    }
  }

  function bindSelectedInterface() {
    if (interfaceToBind) bindInterface(activeZone, interfaceToBind);
  }

  function moveInterfaceToDefault(iface: string) {
    const defaultZone = firewallState?.default_zone;
    if (!defaultZone || defaultZone === activeZone) return;
    uiStore.confirm(
      'Move interface to default zone',
      `Move ${iface} from ${activeZone} to the default zone ${defaultZone}? The interface may lose rules currently applied by ${activeZone}.`,
      () => bindInterface(defaultZone, iface),
      false
    );
  }

  // ── Panic mode ───────────────────────────────────────────────────────────────

  function confirmTogglePanic() {
    const enable = !firewallState?.is_panic;
    if (!enable) {
      doTogglePanic(false, false);
      return;
    }
    uiStore.confirm(
      'Enable Panic Mode',
      'WARNING: Enabling Panic Mode immediately drops all incoming and outgoing network traffic. If you are connected over SSH, the connection and any other remote administration will be cut.',
      () => doTogglePanic(enable, true),
      true
    );
  }

  async function doTogglePanic(enable: boolean, confirmed = false) {
    statusStore.setBusy(`${enable ? 'Enabling' : 'Disabling'} panic mode…`);
    try {
      await invoke('toggle_panic_mode', { enable, confirmed });
      statusStore.setLastCommand(`firewall-cmd --panic-${enable ? 'on' : 'off'}`, 0, true);
      uiStore.addToast(`Panic mode ${enable ? 'enabled' : 'disabled'}.`, 'success');
      await loadState();
    } catch (e) {
      statusStore.setLastCommand(`firewall-cmd --panic-${enable ? 'on' : 'off'}`, 1, false);
      handleSshConfirmation(e, 'Failed to toggle panic mode', () => doTogglePanic(enable, true));
    } finally {
      statusStore.clearBusy();
    }
  }

  // ── AI rule generator ────────────────────────────────────────────────────────

  function triggerAiRuleGen() {
    if (!aiPromptInput.trim()) return;
    aiStore.generateFirewallRule(aiPromptInput);
    showAiPromptBox = false;
    aiPromptInput = '';
  }

  async function copyToClipboard(value: string, label: string) {
    try {
      await navigator.clipboard.writeText(value);
      uiStore.addToast(`${label} copied.`, 'success');
    } catch {
      uiStore.addToast('Clipboard access was denied.', 'error');
    }
  }
</script>

<div class="module-page firewall-page">
  <PageHeader title="Firewall Manager" subtitle="Manage zones, services, ports, and interface bindings">
    {#if firewallState}
      <Badge variant={isUfw ? 'warning' : 'info'}>{isUfw ? 'UFW' : 'firewalld'}</Badge>
      {#if firewallState.is_panic}
        <Badge variant="error">Panic mode active</Badge>
      {:else if firewallState.is_running}
        <Badge variant="success">Active</Badge>
      {:else}
        <Badge variant="muted">Stopped</Badge>
      {/if}
    {/if}
    {#if uiStore.advancedFeatures && aiStore.enabled}
      <Button variant="outline" size="sm" onclick={() => (showAiPromptBox = !showAiPromptBox)} title="Generate a firewalld rule with AI">
        <Sparkles size={14} color="var(--color-accent)" /> AI rule
      </Button>
    {/if}
    <button class="header-refresh-btn" onclick={loadState} disabled={loading} title="Reload firewall state">
      <RefreshCw size={13} class={loading ? 'animate-spin-slow' : ''} /> Reload
    </button>
    {#if firewallState?.is_running && !isUfw}
      <Button
        size="sm"
        variant={firewallState.is_panic ? 'primary' : 'danger'}
        onclick={confirmTogglePanic}
      >
        <Power size={14} /> {firewallState.is_panic ? 'Disable panic' : 'Panic mode'}
      </Button>
    {/if}
  </PageHeader>

  {#if uiStore.advancedFeatures && showAiPromptBox}
    <section class="fw-card ai-card">
      <div class="ai-head">
        <div>
          <h3><Sparkles size={15} /> AI firewall rule generator</h3>
          <p>Describe the rule; the AI assistant will build a firewalld rich rule for review.</p>
        </div>
        <Button variant="ghost" size="sm" onclick={() => (showAiPromptBox = false)}>Cancel</Button>
      </div>
      <div class="add-row">
        <Input
          bind:value={aiPromptInput}
          placeholder="e.g. Allow 192.168.1.50 to reach port 8080 only"
          aria-label="Describe the firewall rule"
          onkeydown={(event) => event.key === 'Enter' && triggerAiRuleGen()}
        />
        <Button variant="primary" size="sm" onclick={triggerAiRuleGen} disabled={!aiPromptInput.trim()}>
          Generate
        </Button>
      </div>
    </section>
  {/if}

  {#if loading && !firewallState}
    <div class="fw-card fw-loading">
      <RefreshCw size={22} class="animate-spin-slow" />
      <span>Loading firewall state…</span>
    </div>
  {:else if loadError}
    <EmptyState
      icon={ShieldAlert}
      title="Firewall data unavailable"
      description={loadError}
      actionLabel="Retry"
      actionIcon={RefreshCw}
      onAction={loadState}
    />
  {:else if firewallState && !firewallState.is_running}
    <EmptyState
      icon={ShieldAlert}
      title={isUfw ? 'UFW is not active' : 'Firewall is not running'}
      description={isUfw
        ? 'UFW is installed but inactive. Enable it from a terminal with "sudo ufw enable", then reload this page.'
        : 'firewalld is installed but not running. Start it from the Service Manager, then reload this page.'}
      actionLabel={isUfw ? undefined : 'Open Service Manager'}
      actionIcon={isUfw ? undefined : Server}
      onAction={isUfw ? undefined : () => uiStore.navigateTo('service-manager')}
    />
  {:else if firewallState}
<FirewallContentView
bind:activeSubTab
{activeZone}
{activeZoneIsDefault}
{activeZoneSet}
{addRichRule}
{addRule}
{askRemoveRichRule}
{availableInterfaces}
{bindSelectedInterface}
{checkingPort}
{confirmRemoveRule}
{confirmTogglePanic}
{copyToClipboard}
{filteredRichRules}
{firewallState}
{handlePortInput}
bind:interfaceToBind
{interfacesError}
{isUfw}
{listenerScope}
{loadRules}
{loading}
{loadingInterfaces}
{loadingRich}
{loadingRules}
{moveInterfaceToDefault}
bind:newPort
bind:newService
{portCheckError}
{portCheckResult}
{richError}
{richPreview}
{richRules}
bind:richSearch
{ruleBuilder}
{rules}
{rulesError}
{selectZone}
{subTabs}
{supportsInterfaces}
{supportsRich}
{zoneInterfaces}
{zones}
/>
  {/if}
</div>

<style>
.firewall-page { display: flex; flex-direction: column; gap: var(--page-content-gap); padding: 24px; min-height: 100%; box-sizing: border-box; }
.header-refresh-btn { display: inline-flex; align-items: center; gap: 6px;
    padding: 6px 10px; border-radius: 7px;
    border: 1px solid var(--color-border); background: var(--color-bg-card);
    color: var(--color-text-secondary); font-size: 12px; cursor: pointer; }
.header-refresh-btn:hover:not(:disabled) { color: var(--color-text-primary); border-color: var(--color-accent); }
.header-refresh-btn:disabled { opacity: .55; cursor: default; }
.fw-card { background: var(--color-bg-card);
    border: 1px solid var(--color-border);
    border-radius: 12px;
    padding: 14px 16px;
    box-sizing: border-box;
    display: flex; flex-direction: column; gap: 10px;
    min-width: 0; }
.fw-loading { flex-direction: row; align-items: center; justify-content: center;
    gap: 10px; padding: 34px; color: var(--color-text-muted); }
.add-row { display: flex; align-items: center; gap: 8px; }
.add-row > :global(.input-wrap), .add-row > :global(div) { flex: 1; min-width: 0; }
.add-row :global(input) { width: 100%; }
.add-row :global(input.input) { height: 36px; padding: 0 10px; font-size: 12.5px; }
.add-row :global(.btn) { height: 36px !important;
    min-height: 36px !important;
    max-height: 36px !important;
    border-radius: 7px !important; }
.ai-card { gap: 10px; }
.ai-head { display: flex; align-items: flex-start; justify-content: space-between; gap: 10px; }
.ai-head h3 { display: flex; align-items: center; gap: 6px; margin: 0; font-size: 13px; color: var(--color-text-primary); }
.ai-head p { margin: 2px 0 0; font-size: 10.5px; color: var(--color-text-muted); }
@media (max-width: 620px) {
  .firewall-page { padding: 16px; }
  .add-row { flex-direction: column; align-items: stretch; }
}
</style>
