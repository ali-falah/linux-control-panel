<script lang="ts">
  import { ShieldAlert } from '@lucide/svelte';
  import Button from '../../components/ui/Button.svelte';
  import GuideBanner from '../../components/ui/GuideBanner.svelte';
  import type { JournalTab } from './types';

  let {
    activeTab,
    journalError,
    authError,
    auditError,
    setupError,
    threatsError,
    auditdStatus,
    installingAuditd,
    onRetryJournal,
    onRetryAuth,
    onRetryAudit,
    onSetupAuditd,
    onRetryThreats,
  }: {
    activeTab: JournalTab;
    journalError: string;
    authError: string;
    auditError: string;
    setupError: string;
    threatsError: string;
    auditdStatus: { installed: boolean; running: boolean; rules_configured: boolean } | null;
    installingAuditd: boolean;
    onRetryJournal: () => void;
    onRetryAuth: () => void;
    onRetryAudit: () => void;
    onSetupAuditd: () => void;
    onRetryThreats: () => void;
  } = $props();
</script>

<!-- Banners sit outside the table card: a bordered alert inside a
     bordered card reads as a card inside a card. -->
{#if activeTab === 'journal' && journalError}
  <div class="journal-alert" role="alert">
    <ShieldAlert size={18} color="var(--color-error)" style="flex-shrink:0;" />
    <div class="journal-alert-text">
      <div class="journal-alert-title">Unable to read the journal</div>
      <div>{journalError}</div>
    </div>
    <Button variant="outline" size="sm" onclick={onRetryJournal}>Retry</Button>
  </div>
{:else if activeTab === 'auth' && authError}
  <div class="journal-alert" role="alert">
    <ShieldAlert size={18} color="var(--color-error)" style="flex-shrink:0;" />
    <div class="journal-alert-text">
      <div class="journal-alert-title">Unable to load authentication logs</div>
      <div>{authError}</div>
    </div>
    <Button variant="outline" size="sm" onclick={onRetryAuth}>Retry</Button>
  </div>
{:else if activeTab === 'audit' && auditError}
  <div class="journal-alert" role="alert">
    <ShieldAlert size={18} color="var(--color-error)" style="flex-shrink:0;" />
    <div class="journal-alert-text">
      <div class="journal-alert-title">Unable to load audit logs</div>
      <div>{auditError}</div>
    </div>
    <Button variant="outline" size="sm" onclick={onRetryAudit}>Retry</Button>
  </div>
{:else if activeTab === 'audit' && setupError}
  <div class="journal-alert" role="alert">
    <ShieldAlert size={18} color="var(--color-error)" style="flex-shrink:0;" />
    <div class="journal-alert-text">
      <div class="journal-alert-title">Setup Failed</div>
      <div style="font-size: 11px; color: var(--color-text-secondary); margin-top: 2px; font-family: var(--font-mono);">{setupError}</div>
    </div>
  </div>
{:else if activeTab === 'audit' && auditdStatus && (!auditdStatus.installed || !auditdStatus.running || !auditdStatus.rules_configured)}
  <GuideBanner
    variant="warning"
    icon={ShieldAlert}
    title="Audit Daemon Rules Unconfigured"
    description={!auditdStatus.installed
      ? 'auditd package is not installed on this system.'
      : !auditdStatus.running
        ? 'auditd service is installed but not currently active.'
        : 'Control panel rule definitions are missing from /etc/audit/rules.d/'}
    actionLabel={installingAuditd ? 'Configuring...' : 'Configure Auditd Rules'}
    onAction={onSetupAuditd}
  />
{:else if activeTab === 'threats' && threatsError}
  <div class="journal-alert" role="alert">
    <ShieldAlert size={18} color="var(--color-error)" style="flex-shrink:0;" />
    <div class="journal-alert-text">
      <div class="journal-alert-title">Unable to run threat correlation</div>
      <div>{threatsError}</div>
    </div>
    <Button variant="outline" size="sm" onclick={onRetryThreats}>Retry</Button>
  </div>
{/if}

<style>
  .journal-alert {
    display: flex;
    align-items: flex-start;
    gap: 12px;
    padding: 12px 16px;
    border: 1px solid var(--color-error);
    border-radius: 8px;
    background: var(--color-error-muted, rgba(239, 68, 68, 0.08));
  }
  .journal-alert-text {
    flex: 1;
    min-width: 0;
    font-size: 11.5px;
    color: var(--color-text-secondary);
    overflow-wrap: anywhere;
  }
  .journal-alert-title {
    font-weight: 700;
    font-size: 12.5px;
    color: var(--color-error);
    margin-bottom: 2px;
  }
</style>
