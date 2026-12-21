<script lang="ts">
  import { AlertTriangle, Copy, RefreshCw, ShieldAlert, Play, RotateCw, X, Check, Shield, Unlock } from '@lucide/svelte';
  import EmptyState from '../../components/ui/EmptyState.svelte';
  import Button from '../../components/ui/Button.svelte';
  import Badge from '../../components/ui/Badge.svelte';

  let { authorizeFail2ban, copyText, evaluatingFail2ban, fail2banStatus, handleServiceAction, handleUnban, loadFail2banStatus }: any = $props();
</script>

      {#if !fail2banStatus}
        <div class="vault-empty-card">
          <EmptyState icon={ShieldAlert} title="Fail2ban status not loaded" description="Refresh to check whether fail2ban is installed and running." actionLabel="Refresh" actionIcon={RefreshCw} onAction={() => loadFail2banStatus(false)} />
        </div>
      {:else if !fail2banStatus.is_installed}
        <div class="vault-card install-card">
          <div class="vault-icon"><ShieldAlert size={18} /></div>
          <h3>Fail2ban is not installed</h3>
          <p>Fail2ban blocks abusive SSH and web clients after repeated failures. Install it to enable jail monitoring and IP bans here.</p>
          <div class="install-command">
            <code>sudo dnf install -y fail2ban &amp;&amp; sudo systemctl enable --now fail2ban</code>
            <Button variant="outline" size="sm" onclick={() => copyText('sudo dnf install -y fail2ban && sudo systemctl enable --now fail2ban', 'Install command')}>
              <Copy size={12} /> Copy
            </Button>
          </div>
        </div>
      {:else if fail2banStatus.needs_elevation}
        <div class="vault-callout warning">
          <ShieldAlert size={18} />
          <div>
            <strong>Administrator authorization required</strong>
            <p>Fail2ban’s control socket is root-only. Authorize once to read jail status or manage bans; the approval is cached by PolicyKit.</p>
          </div>
          <Button variant="primary" size="sm" onclick={authorizeFail2ban} disabled={evaluatingFail2ban}>
            <Unlock size={13} /> Authorize status
          </Button>
        </div>
      {:else}
        <div class="vault-card status-overview-card">
          <div class="status-overview-left">
            <span class="status-dot {fail2banStatus.is_active ? 'online' : 'offline'}"></span>
            <div>
              <strong>{fail2banStatus.is_active ? 'Fail2ban is active' : 'Fail2ban is inactive'}</strong>
              <span>
                {fail2banStatus.is_active
                  ? `Monitoring ${fail2banStatus.jails.length} jail${fail2banStatus.jails.length === 1 ? '' : 's'} · ${fail2banStatus.total_banned_ips} active ban${fail2banStatus.total_banned_ips === 1 ? '' : 's'}`
                  : 'No jail data is available while the service is stopped.'}
              </span>
            </div>
          </div>
          <div class="card-actions">
            <Button variant="outline" size="sm" onclick={() => loadFail2banStatus(true)} disabled={evaluatingFail2ban}>
              <RefreshCw size={12} class={evaluatingFail2ban ? 'animate-spin-slow' : ''} /> Refresh
            </Button>
            {#if fail2banStatus.is_active}
              <Button variant="outline" size="sm" onclick={() => handleServiceAction('restart')}>
                <RotateCw size={12} /> Restart
              </Button>
            {:else}
              <Button variant="primary" size="sm" onclick={() => handleServiceAction('start')}>
                <Play size={12} /> Start Service
              </Button>
            {/if}
          </div>
        </div>

        {#if fail2banStatus.error}
          <div class="vault-alert" role="alert">
            <AlertTriangle size={15} />
            <span>{fail2banStatus.error}</span>
          </div>
        {/if}

        {#if fail2banStatus.jails.length === 0}
          <div class="vault-empty-card">
            <EmptyState icon={Shield} title="No jails reported" description="Fail2ban is running but did not report any jails. Check /etc/fail2ban/jail.local." />
          </div>
        {:else}
          <div class="jails-grid">
            {#each fail2banStatus.jails as jail (jail.jail_name)}
              <article class="vault-card jail-card">
                <div class="vault-card-head">
                  <div class="vault-icon"><Shield size={15} /></div>
                  <div class="vault-title">
                    <h3>{jail.jail_name}</h3>
                    <span>{jail.currently_banned} currently banned · {jail.total_banned} total</span>
                  </div>
                  <Badge variant={jail.currently_banned > 0 ? 'error' : 'muted'}>{jail.currently_banned} banned</Badge>
                </div>
                {#if jail.banned_ips.length === 0}
                  <p class="jail-empty">No active IP blocks.</p>
                {:else}
                  <div class="ip-pills-wrap">
                    {#each jail.banned_ips as ip (ip)}
                      <span class="banned-ip-pill">
                        <span class="mono">{ip}</span>
                        <button class="copy-mini" onclick={() => copyText(ip, 'IP address')} title="Copy IP" aria-label="Copy IP">
                          <Copy size={10} />
                        </button>
                        <button class="unban-btn" onclick={() => handleUnban(jail.jail_name, ip)} title="Unban {ip}" aria-label="Unban {ip}">
                          <X size={11} />
                        </button>
                      </span>
                    {/each}
                  </div>
                {/if}
              </article>
            {/each}
          </div>
        {/if}
      {/if}

<style>
.card-actions { display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap; }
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
.copy-mini, .unban-btn { border: 0; background: transparent; color: var(--color-text-muted); cursor: pointer;
    display: inline-flex; align-items: center; justify-content: center; padding: 3px; border-radius: 5px; }
.copy-mini:hover, .unban-btn:hover { color: var(--color-text-primary); background: var(--color-bg-hover); }
.unban-btn:hover { color: var(--color-error); }
.vault-alert { display: flex; align-items: center; gap: 8px;
    padding: 9px 12px; border-radius: 8px; font-size: 12px;
    border: 1px solid color-mix(in srgb, var(--color-error) 28%, transparent);
    background: color-mix(in srgb, var(--color-error) 8%, transparent);
    color: var(--color-text-secondary); }
.vault-callout { display: flex; align-items: flex-start; gap: 10px;
    padding: 11px 13px; border-radius: 9px; font-size: 12px;
    border: 1px solid var(--color-border); background: var(--color-bg-surface);
    color: var(--color-text-secondary); }
.vault-callout > div { flex: 1; }
.vault-callout strong { display: block; color: var(--color-text-primary); font-size: 12.5px; margin-bottom: 2px; }
.vault-callout p { margin: 0; line-height: 1.45; }
.vault-callout.warning { border-color: color-mix(in srgb, var(--color-warning) 32%, transparent); background: color-mix(in srgb, var(--color-warning) 8%, transparent); }
.status-overview-card { flex-direction: row; align-items: center; justify-content: space-between; gap: 12px; flex-wrap: wrap; }
.status-overview-left { display: flex; align-items: center; gap: 10px; }
.status-overview-left strong { display: block; font-size: 13px; color: var(--color-text-primary); }
.status-overview-left span:not(.status-dot) { display: block; font-size: 11.5px; color: var(--color-text-muted); margin-top: 1px; }
.status-dot { width: 9px; height: 9px; border-radius: 50%; flex-shrink: 0; }
.status-dot.online { background: var(--color-success); box-shadow: 0 0 8px color-mix(in srgb, var(--color-success) 70%, transparent); }
.status-dot.offline { background: var(--color-error); }
.jails-grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(300px, 1fr)); gap: 10px; }
.jail-card { gap: 8px; }
.jail-empty { margin: 0; font-size: 11.5px; color: var(--color-text-muted); font-style: italic; }
.ip-pills-wrap { display: flex; flex-wrap: wrap; gap: 5px; }
.banned-ip-pill { display: inline-flex; align-items: center; gap: 4px;
    font-size: 10.5px; padding: 2px 6px; border-radius: 5px;
    color: var(--color-error); border: 1px solid color-mix(in srgb, var(--color-error) 28%, transparent);
    background: color-mix(in srgb, var(--color-error) 8%, transparent); }
.install-card { align-items: flex-start; }
.install-card h3 { margin: 0; font-size: 15px; color: var(--color-text-primary); }
.install-card p { margin: 0; font-size: 12px; color: var(--color-text-muted); line-height: 1.5; }
.install-command { display: flex; align-items: center; gap: 8px; flex-wrap: wrap;
    width: 100%; padding: 8px 10px; border-radius: 7px;
    background: var(--color-bg-surface); border: 1px solid var(--color-border); }
.install-command code { flex: 1; font-size: 11px; word-break: break-all; }
.mono { font-family: var(--font-mono); }
@media (max-width: 720px) {
  .jails-grid { grid-template-columns: 1fr; }
}
</style>
