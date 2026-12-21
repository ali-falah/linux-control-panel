<script lang="ts">
  import { Key, ShieldCheck, Lock, CheckCircle2, Plus, Trash2, Copy, RefreshCw, ShieldAlert, Info, MoreVertical, Unlock } from '@lucide/svelte';
  import SearchBar from '../../components/ui/SearchBar.svelte';
  import EmptyState from '../../components/ui/EmptyState.svelte';
  import Button from '../../components/ui/Button.svelte';
  import Badge from '../../components/ui/Badge.svelte';

  let { askRemoveAuthorizedKey, authSearch = $bindable(), authorizedKeys, authorizedMenuItems, copyText, evaluatingSshd, filteredAuthorizedKeys, loadSshdHardening, openMenu, showAuthModal = $bindable(), sshdStatus, sshdTone }: any = $props();
</script>

      <div class="panel-toolbar">
        <SearchBar bind:value={authSearch} placeholder="Search comment, key type, or restrictions…" count={filteredAuthorizedKeys.length} total={authorizedKeys.length} />
      </div>

      {#if filteredAuthorizedKeys.length === 0}
        <div class="vault-empty-card">
          <EmptyState
            icon={ShieldCheck}
            title={authSearch ? 'No keys match' : 'No authorized keys'}
            description={authSearch ? 'Try another comment or key type.' : 'Add public keys here to allow inbound SSH logins with cryptographic authentication.'}
            actionLabel={authSearch ? '' : 'Add Authorized Key'}
            actionIcon={Plus}
            onAction={() => (showAuthModal = true)}
          />
        </div>
      {:else}
        <div class="vault-grid">
          {#each filteredAuthorizedKeys as key (key.line_number)}
            <article
              class="vault-card"
              oncontextmenu={(event) => {
                event.preventDefault();
                openMenu(event, key.comment || key.key_type, `Line ${key.line_number}`, authorizedMenuItems(key));
              }}
            >
              <div class="vault-card-head">
                <div class="vault-icon"><ShieldCheck size={15} /></div>
                <div class="vault-title">
                  <h3>{key.comment || 'No comment'}</h3>
                  <span class="mono truncate" title={key.key_data}>{key.key_data.slice(0, 32)}…</span>
                </div>
                <Badge variant="info">{key.key_type}</Badge>
                <button
                  class="icon-btn"
                  aria-label="Authorized key actions"
                  title="Actions"
                  onclick={(event) => {
                    event.stopPropagation();
                    openMenu(event.currentTarget as HTMLElement, key.comment || key.key_type, `Line ${key.line_number}`, authorizedMenuItems(key));
                  }}
                >
                  <MoreVertical size={14} />
                </button>
              </div>
              <div class="vault-meta">
                <div class="meta-row">
                  <span class="meta-label">Access</span>
                  <span class="meta-value">
                    {#if key.options}
                      <Badge variant="warning">{key.options}</Badge>
                    {:else}
                      Full shell access
                    {/if}
                  </span>
                </div>
                <div class="meta-row">
                  <span class="meta-label">Line</span>
                  <span class="meta-value mono">#{key.line_number}</span>
                </div>
              </div>
              <div class="vault-card-footer">
                <span class="status-chip success"><CheckCircle2 size={12} /> Authorized</span>
                <div class="card-actions">
                  <Button variant="ghost" size="sm" onclick={() => copyText(key.raw, 'Authorized key')}>
                    <Copy size={12} /> Copy
                  </Button>
                  <Button variant="danger" size="sm" onclick={() => askRemoveAuthorizedKey(key)}>
                    <Trash2 size={12} /> Revoke
                  </Button>
                </div>
              </div>
            </article>
          {/each}
        </div>
      {/if}

      <section class="vault-card sshd-card">
        <div class="vault-card-head">
          <div class="vault-icon"><Lock size={15} /></div>
          <div class="vault-title">
            <h3>SSH daemon posture</h3>
            <span>
              {sshdStatus?.source === 'daemon'
                ? 'Effective live configuration (sshd -T)'
                : sshdStatus?.source === 'config'
                  ? 'Parsed from /etc/ssh/sshd_config'
                  : 'Not evaluated yet'}
            </span>
          </div>
          <Button variant="outline" size="sm" onclick={() => loadSshdHardening(true)} disabled={evaluatingSshd}>
            <RefreshCw size={12} class={evaluatingSshd ? 'animate-spin-slow' : ''} />
            {sshdStatus?.source === 'daemon' ? 'Refresh' : 'Authorize & evaluate'}
          </Button>
        </div>

        {#if sshdStatus && !sshdStatus.is_evaluated}
          <div class="vault-callout warning">
            <ShieldAlert size={16} />
            <div>
              <strong>Administrator authorization required</strong>
              <p>
                {sshdStatus.error || 'The active sshd configuration could not be read. Authorize once to run sshd -T and read the effective settings.'}
              </p>
            </div>
            <Button variant="primary" size="sm" onclick={() => loadSshdHardening(true)} disabled={evaluatingSshd}>
              <Unlock size={13} /> Authorize
            </Button>
          </div>
        {:else if sshdStatus}
          {#if sshdStatus.source === 'config'}
            <div class="vault-callout info">
              <Info size={15} />
              <span>These values were parsed from the main file and included fragments. Authorize for the authoritative <code>sshd -T</code> view.</span>
            </div>
          {/if}
          <div class="sshd-grid">
            <div class="sshd-item">
              <div class="sshd-item-top">
                <span class="sshd-label">PermitRootLogin</span>
                <Badge variant={sshdTone(sshdStatus.permit_root_login, ['no', 'prohibit-password', 'without-password', 'forced-commands-only'])}>{sshdStatus.permit_root_login}</Badge>
              </div>
              <span class="sshd-desc">
                {sshdStatus.permit_root_login === 'no'
                  ? 'Direct root remote access is disabled.'
                  : ['prohibit-password', 'without-password'].includes(sshdStatus.permit_root_login)
                    ? 'Root may log in with keys only.'
                    : sshdStatus.permit_root_login === 'forced-commands-only'
                      ? 'Root may run forced commands with keys only.'
                      : 'Root password logins may be accepted.'}
              </span>
            </div>
            <div class="sshd-item">
              <div class="sshd-item-top">
                <span class="sshd-label">PasswordAuthentication</span>
                <Badge variant={sshdTone(sshdStatus.password_authentication, ['no'])}>{sshdStatus.password_authentication}</Badge>
              </div>
              <span class="sshd-desc">
                {sshdStatus.password_authentication === 'no' ? 'Key-only authentication is enforced.' : 'Interactive password login is enabled.'}
              </span>
            </div>
            <div class="sshd-item">
              <div class="sshd-item-top">
                <span class="sshd-label">PubkeyAuthentication</span>
                <Badge variant={sshdTone(sshdStatus.pubkey_authentication, ['yes'])}>{sshdStatus.pubkey_authentication}</Badge>
              </div>
              <span class="sshd-desc">
                {sshdStatus.pubkey_authentication === 'yes' ? 'Cryptographic key login is active.' : 'Public-key authentication is disabled.'}
              </span>
            </div>
            <div class="sshd-item">
              <div class="sshd-item-top">
                <span class="sshd-label">X11Forwarding</span>
                <Badge variant={sshdTone(sshdStatus.x11_forwarding, ['no'])}>{sshdStatus.x11_forwarding}</Badge>
              </div>
              <span class="sshd-desc">
                {sshdStatus.x11_forwarding === 'no' ? 'X11 tunneling is disabled.' : 'GUI tunneling over SSH is allowed.'}
              </span>
            </div>
            <div class="sshd-item">
              <div class="sshd-item-top">
                <span class="sshd-label">SSH Port</span>
                <Badge variant="muted">{sshdStatus.port}</Badge>
              </div>
              <span class="sshd-desc">
                {sshdStatus.port === '22' ? 'Standard listening port (22/TCP).' : 'Custom listening port.'}
              </span>
            </div>
          </div>
        {/if}
      </section>

<style>
.card-actions { display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap; }
.panel-toolbar { display: flex;
    align-items: center;
    gap: 12px;
    flex-wrap: wrap; }
.panel-toolbar :global(.search-bar), .panel-toolbar :global(.search-container) { flex: 1 1 280px;
    max-width: 520px; }
.vault-grid { display: grid;
    grid-template-columns: repeat(auto-fit, minmax(340px, 1fr));
    gap: 10px; }
.vault-card, .vault-empty-card { background: var(--color-bg-card);
    border: 1px solid var(--color-border);
    border-radius: 12px;
    box-sizing: border-box; }
.vault-card { padding: 14px 16px; display: flex; flex-direction: column; gap: 10px; }
.vault-empty-card { padding: 30px 16px; }
.vault-card:hover { border-color: color-mix(in srgb, var(--color-accent) 45%, var(--color-border)); }
.vault-card-head { display: flex; align-items: flex-start; gap: 10px; min-width: 0; }
.vault-icon { width: 30px; height: 30px; flex-shrink: 0;
    display: flex; align-items: center; justify-content: center;
    border-radius: 8px;
    background: color-mix(in srgb, var(--color-accent) 12%, transparent);
    color: var(--color-accent); }
.vault-title { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; }
.vault-title h3 { margin: 0; font-size: 13px; font-weight: 650; color: var(--color-text-primary); display: flex; align-items: center; gap: 6px; }
.vault-title span { font-size: 11px; color: var(--color-text-muted); }
.vault-meta { display: flex; flex-direction: column; gap: 5px; }
.meta-row { display: flex; align-items: center; gap: 8px; min-width: 0; font-size: 11.5px; }
.meta-label { width: 74px; flex-shrink: 0; color: var(--color-text-muted); font-size: 10.5px; text-transform: uppercase; letter-spacing: 0.03em; }
.meta-value { min-width: 0; color: var(--color-text-secondary); }
.truncate { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.vault-card-footer { display: flex; align-items: center; justify-content: space-between; gap: 8px; flex-wrap: wrap;
    padding-top: 8px; border-top: 1px solid color-mix(in srgb, var(--color-border) 70%, transparent); }
.icon-btn { border: 0; background: transparent; color: var(--color-text-muted); cursor: pointer;
    display: inline-flex; align-items: center; justify-content: center; padding: 3px; border-radius: 5px; }
.icon-btn:hover { color: var(--color-text-primary); background: var(--color-bg-hover); }
.status-chip { display: inline-flex; align-items: center; gap: 5px;
    padding: 3px 8px; border-radius: 6px; font-size: 10.5px; font-weight: 600; }
.status-chip.success { background: color-mix(in srgb, var(--color-success) 13%, transparent); color: var(--color-success); }
.vault-callout { display: flex; align-items: flex-start; gap: 10px;
    padding: 11px 13px; border-radius: 9px; font-size: 12px;
    border: 1px solid var(--color-border); background: var(--color-bg-surface);
    color: var(--color-text-secondary); }
.vault-callout > div { flex: 1; }
.vault-callout strong { display: block; color: var(--color-text-primary); font-size: 12.5px; margin-bottom: 2px; }
.vault-callout p { margin: 0; line-height: 1.45; }
.vault-callout.warning { border-color: color-mix(in srgb, var(--color-warning) 32%, transparent); background: color-mix(in srgb, var(--color-warning) 8%, transparent); }
.vault-callout.info { border-color: color-mix(in srgb, var(--color-info) 28%, transparent); background: color-mix(in srgb, var(--color-info) 7%, transparent); }
.sshd-card { gap: 0; }
.sshd-card > .vault-card-head { padding-bottom: 10px; }
.sshd-grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(190px, 1fr)); gap: 8px; }
.sshd-item { border: 1px solid var(--color-border); border-radius: 9px; padding: 10px 12px;
    display: flex; flex-direction: column; gap: 6px; background: var(--color-bg-surface); }
.sshd-item-top { display: flex; align-items: center; justify-content: space-between; gap: 6px; flex-wrap: wrap; }
.sshd-item-top :global(.badge) { max-width: 100%; overflow: hidden; text-overflow: ellipsis; }
.sshd-label { overflow-wrap: anywhere; }
.sshd-label { font-size: 12px; font-weight: 600; color: var(--color-text-primary); }
.sshd-desc { font-size: 10.5px; line-height: 1.4; color: var(--color-text-muted); }
.mono { font-family: var(--font-mono); }
.success { color: var(--color-success); }
@media (max-width: 720px) {
.vault-grid { grid-template-columns: 1fr; }
}
</style>
