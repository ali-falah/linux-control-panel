<script lang="ts">
  import { Key, CheckCircle2, Plus, Copy, Info, MoreVertical, Fingerprint } from '@lucide/svelte';
  import SearchBar from '../../components/ui/SearchBar.svelte';
  import FilterChips from '../../components/ui/FilterChips.svelte';
  import EmptyState from '../../components/ui/EmptyState.svelte';
  import Button from '../../components/ui/Button.svelte';
  import Badge from '../../components/ui/Badge.svelte';

  let { copyText, filteredSshKeys, keyFilter = $bindable(), keyFilterOptions, keyMenuItems, keySearch = $bindable(), openMenu, showGenModal = $bindable(), sshKeys }: any = $props();
</script>

      <div class="panel-toolbar">
        <SearchBar bind:value={keySearch} placeholder="Search key name, algorithm, fingerprint, or comment…" count={filteredSshKeys.length} total={sshKeys.length} />
        <FilterChips options={keyFilterOptions} bind:value={keyFilter} label="Filter SSH keys by completeness" />
      </div>

      {#if filteredSshKeys.length === 0}
        <div class="vault-empty-card">
          <EmptyState
            icon={Key}
            title={keySearch ? 'No keys match this search' : 'No SSH keys yet'}
            description={keySearch ? 'Try a different name, algorithm, or fingerprint.' : 'Generate an Ed25519 key pair for passwordless SSH, Git, and server access.'}
            actionLabel={keySearch ? '' : 'Generate Key'}
            actionIcon={Plus}
            onAction={() => (showGenModal = true)}
          />
        </div>
      {:else}
        <div class="vault-grid">
          {#each filteredSshKeys as key (key.path)}
            <article
              class="vault-card"
              oncontextmenu={(event) => {
                event.preventDefault();
                openMenu(event, key.name, key.path, keyMenuItems(key));
              }}
            >
              <div class="vault-card-head">
                <div class="vault-icon"><Key size={15} /></div>
                <div class="vault-title">
                  <h3>{key.name}</h3>
                  <span class="mono truncate" title={key.path}>{key.path}</span>
                </div>
                <Badge variant={key.key_type.includes('ed25519') ? 'info' : 'muted'}>{key.key_type}</Badge>
                <button
                  class="icon-btn"
                  aria-label="SSH key actions"
                  title="Actions"
                  onclick={(event) => {
                    event.stopPropagation();
                    openMenu(event.currentTarget as HTMLElement, key.name, key.path, keyMenuItems(key));
                  }}
                >
                  <MoreVertical size={14} />
                </button>
              </div>

              <div class="vault-meta">
                <div class="meta-row">
                  <span class="meta-label">Fingerprint</span>
                  <span class="meta-value mono truncate" title={key.fingerprint}>{key.fingerprint}</span>
                  <button class="copy-mini" onclick={() => copyText(key.fingerprint, 'Fingerprint')} title="Copy fingerprint" aria-label="Copy fingerprint">
                    <Copy size={11} />
                  </button>
                </div>
                <div class="meta-row">
                  <span class="meta-label">Comment</span>
                  <span class="meta-value truncate" title={key.comment}>{key.comment || 'No comment'}</span>
                </div>
              </div>

              <div class="vault-card-footer">
                <span class="status-chip {key.has_private ? 'success' : 'muted'}">
                  {#if key.has_private}<CheckCircle2 size={12} /> Key pair{:else}<Info size={12} /> Public only{/if}
                </span>
                <div class="card-actions">
                  <Button variant="ghost" size="sm" onclick={() => copyText(key.public_key, 'Public key')} disabled={!key.public_key}>
                    <Copy size={12} /> Public key
                  </Button>
                  <Button variant="ghost" size="sm" onclick={() => copyText(key.fingerprint, 'Fingerprint')}>
                    <Fingerprint size={12} /> Fingerprint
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
.copy-mini, .icon-btn { border: 0; background: transparent; color: var(--color-text-muted); cursor: pointer;
    display: inline-flex; align-items: center; justify-content: center; padding: 3px; border-radius: 5px; }
.copy-mini:hover, .icon-btn:hover { color: var(--color-text-primary); background: var(--color-bg-hover); }
.status-chip { display: inline-flex; align-items: center; gap: 5px;
    padding: 3px 8px; border-radius: 6px; font-size: 10.5px; font-weight: 600; }
.status-chip.success { background: color-mix(in srgb, var(--color-success) 13%, transparent); color: var(--color-success); }
.status-chip.muted { background: var(--color-bg-surface); color: var(--color-text-muted); }
.mono { font-family: var(--font-mono); }
.muted { color: var(--color-text-muted); }
.success { color: var(--color-success); }
@media (max-width: 720px) {
  .vault-grid { grid-template-columns: 1fr; }
}
</style>
