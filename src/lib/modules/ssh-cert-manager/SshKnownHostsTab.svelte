<script lang="ts">
  import { Trash2, Copy, ShieldAlert, Globe, Fingerprint } from '@lucide/svelte';
  import SearchBar from '../../components/ui/SearchBar.svelte';
  import EmptyState from '../../components/ui/EmptyState.svelte';
  import Button from '../../components/ui/Button.svelte';
  import Badge from '../../components/ui/Badge.svelte';

  let { askRemoveKnownHost, copyText, filteredKnownHosts, knownHostMenuItems, knownHosts, knownSearch = $bindable(), openMenu }: any = $props();
</script>

      <div class="panel-toolbar">
        <SearchBar bind:value={knownSearch} placeholder="Search host, key type, or fingerprint…" count={filteredKnownHosts.length} total={knownHosts.length} />
      </div>

      {#if filteredKnownHosts.length === 0}
        <div class="vault-empty-card">
          <EmptyState icon={Globe} title="No known hosts" description={knownSearch ? 'No entries match this search.' : 'OpenSSH will add host keys here the first time you connect to a server.'} />
        </div>
      {:else}
        <div class="vault-list">
          {#each filteredKnownHosts as host (host.line_number)}
            <article
              class="vault-row-card"
              oncontextmenu={(event) => {
                event.preventDefault();
                openMenu(event, host.host, `Line ${host.line_number}`, knownHostMenuItems(host));
              }}
            >
              <div class="vault-row-main">
                <div class="vault-icon"><Globe size={14} /></div>
                <div class="vault-title">
                  <h3>
                    {host.host}
                    {#if host.marker}<Badge variant="warning">{host.marker.replace('@', '')}</Badge>{/if}
                  </h3>
                  <span class="mono truncate" title={host.fingerprint}>{host.fingerprint}</span>
                </div>
                <Badge variant="muted">{host.key_type}</Badge>
              </div>
              <div class="vault-row-actions">
                <span class="line-number mono">#{host.line_number}</span>
                <button class="icon-btn" onclick={() => copyText(host.fingerprint, 'Fingerprint')} title="Copy fingerprint" aria-label="Copy fingerprint">
                  <Copy size={13} />
                </button>
                <Button variant="danger" size="sm" onclick={() => askRemoveKnownHost(host)} title="Remove this host key">
                  <Trash2 size={12} /> Remove
                </Button>
              </div>
            </article>
          {/each}
        </div>
        <div class="vault-note">
          <ShieldAlert size={14} />
          Only remove a host key when you trust the new fingerprint. Removing entries exposes you to a first-connection trust prompt.
        </div>
      {/if}

<style>
.panel-toolbar { display: flex;
    align-items: center;
    gap: 12px;
    flex-wrap: wrap; }
.panel-toolbar :global(.search-bar), .panel-toolbar :global(.search-container) { flex: 1 1 280px;
    max-width: 520px; }
.vault-empty-card, .vault-row-card { background: var(--color-bg-card);
    border: 1px solid var(--color-border);
    border-radius: 12px;
    box-sizing: border-box; }
.vault-empty-card { padding: 30px 16px; }
.vault-row-card { padding: 10px 14px; display: flex; align-items: center; justify-content: space-between; gap: 12px; }
.vault-row-card:hover { border-color: color-mix(in srgb, var(--color-accent) 45%, var(--color-border)); }
.vault-icon { width: 30px; height: 30px; flex-shrink: 0;
    display: flex; align-items: center; justify-content: center;
    border-radius: 8px;
    background: color-mix(in srgb, var(--color-accent) 12%, transparent);
    color: var(--color-accent); }
.vault-title { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; }
.vault-title h3 { margin: 0; font-size: 13px; font-weight: 650; color: var(--color-text-primary); display: flex; align-items: center; gap: 6px; }
.vault-title span { font-size: 11px; color: var(--color-text-muted); }
.truncate { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.icon-btn { border: 0; background: transparent; color: var(--color-text-muted); cursor: pointer;
    display: inline-flex; align-items: center; justify-content: center; padding: 3px; border-radius: 5px; }
.icon-btn:hover { color: var(--color-text-primary); background: var(--color-bg-hover); }
.vault-list { display: flex; flex-direction: column; gap: 6px; }
.vault-row-main { display: flex; align-items: center; gap: 10px; min-width: 0; flex: 1; }
.vault-row-actions { display: flex; align-items: center; gap: 6px; flex-shrink: 0; }
.line-number { color: var(--color-text-muted); font-size: 10.5px; }
.vault-note { display: flex; align-items: center; gap: 8px;
    padding: 8px 12px; font-size: 11.5px; color: var(--color-text-muted);
    border: 1px dashed var(--color-border); border-radius: 8px; }
.mono { font-family: var(--font-mono); }
@media (max-width: 720px) {
  .vault-row-card { align-items: flex-start; flex-direction: column; }
  .vault-row-actions { width: 100%; justify-content: flex-end; }
}
</style>
