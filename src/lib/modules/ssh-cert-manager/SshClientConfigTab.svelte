<script lang="ts">
  import { CheckCircle2, Plus, Copy, Server, Terminal, MoreVertical, Pencil } from '@lucide/svelte';
  import SearchBar from '../../components/ui/SearchBar.svelte';
  import EmptyState from '../../components/ui/EmptyState.svelte';
  import Button from '../../components/ui/Button.svelte';
  import Badge from '../../components/ui/Badge.svelte';

  let { clientHosts, clientSearch = $bindable(), copyText, filteredClientHosts, hostMenuItems, openAddHost, openEditHost, openMenu, sshHostCommand }: any = $props();
</script>

      <div class="panel-toolbar">
        <SearchBar bind:value={clientSearch} placeholder="Search alias, hostname, user, or bastion…" count={filteredClientHosts.length} total={clientHosts.length} />
      </div>

      {#if filteredClientHosts.length === 0}
        <div class="vault-empty-card">
          <EmptyState
            icon={Server}
            title={clientSearch ? 'No host profiles match' : 'No SSH host profiles'}
            description={clientSearch ? 'Try a different alias or hostname.' : 'Add servers to ~/.ssh/config and connect with a short alias.'}
            actionLabel={clientSearch ? '' : 'Add Host Profile'}
            actionIcon={Plus}
            onAction={openAddHost}
          />
        </div>
      {:else}
        <div class="vault-grid">
          {#each filteredClientHosts as host (host.host)}
            <article
              class="vault-card"
              oncontextmenu={(event) => {
                event.preventDefault();
                openMenu(event, host.host, sshHostCommand(host), hostMenuItems(host));
              }}
            >
              <div class="vault-card-head">
                <div class="vault-icon"><Server size={15} /></div>
                <div class="vault-title">
                  <h3>{host.host}</h3>
                  <span class="mono truncate" title={host.hostname}>
                    {host.user ? `${host.user}@` : ''}{host.hostname || 'No HostName'} : {host.port || '22'}
                  </span>
                </div>
                {#if host.proxy_jump}<Badge variant="info">ProxyJump</Badge>{/if}
                <button
                  class="icon-btn"
                  aria-label="Host profile actions"
                  title="Actions"
                  onclick={(event) => {
                    event.stopPropagation();
                    openMenu(event.currentTarget as HTMLElement, host.host, sshHostCommand(host), hostMenuItems(host));
                  }}
                >
                  <MoreVertical size={14} />
                </button>
              </div>

              <div class="vault-meta">
                <div class="meta-row">
                  <span class="meta-label">Identity</span>
                  <span class="meta-value mono truncate" title={host.identity_file || 'Default keys'}>
                    {host.identity_file || 'Default (~/.ssh/id_*)'}
                  </span>
                </div>
                {#if host.proxy_jump}
                  <div class="meta-row">
                    <span class="meta-label">Bastion</span>
                    <span class="meta-value mono truncate" title={host.proxy_jump}>{host.proxy_jump}</span>
                  </div>
                {/if}
                {#if host.extra_config}
                  <div class="meta-row">
                    <span class="meta-label">Extra</span>
                    <span class="meta-value truncate" title={host.extra_config}>{host.extra_config.split('\n').length} option line(s)</span>
                  </div>
                {/if}
              </div>

              <div class="vault-card-footer">
                <span class="status-chip success"><CheckCircle2 size={12} /> Configured</span>
                <div class="card-actions">
                  <Button variant="ghost" size="sm" onclick={() => copyText(sshHostCommand(host), 'SSH command')}>
                    <Terminal size={12} /> Copy ssh
                  </Button>
                  <Button variant="ghost" size="sm" onclick={() => openEditHost(host)}>
                    <Pencil size={12} /> Edit
                  </Button>
                </div>
              </div>
            </article>
          {/each}
        </div>
      {/if}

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
.mono { font-family: var(--font-mono); }
.success { color: var(--color-success); }
@media (max-width: 720px) {
  .vault-grid { grid-template-columns: 1fr; }
}
</style>
