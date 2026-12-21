<script lang="ts">
  import { FileKey, CheckCircle2, XCircle, Copy, Globe, Info, Clock } from '@lucide/svelte';
  import SearchBar from '../../components/ui/SearchBar.svelte';
  import FilterChips from '../../components/ui/FilterChips.svelte';
  import EmptyState from '../../components/ui/EmptyState.svelte';
  import Button from '../../components/ui/Button.svelte';
  import Badge from '../../components/ui/Badge.svelte';

  let { certFilter = $bindable(), certFilterOptions, certLabel, certProgress, certSearch = $bindable(), certTone, copyText, filteredSslCerts, showTlsModal = $bindable(), sslCerts }: any = $props();
</script>

      <div class="panel-toolbar">
        <SearchBar bind:value={certSearch} placeholder="Search subject, issuer, or SAN…" count={filteredSslCerts.length} total={sslCerts.length} />
        <FilterChips options={certFilterOptions} bind:value={certFilter} label="Filter certificates by validity" />
      </div>

      {#if filteredSslCerts.length === 0}
        <div class="vault-empty-card">
          <EmptyState
            icon={FileKey}
            title={certSearch ? 'No certificates match' : 'No local server certificates found'}
            description={certSearch ? 'Try another domain, issuer, or SAN.' : 'Scanned /etc/letsencrypt, nginx, Apache, httpd, and mkcert stores. Use Test Live TLS to inspect a remote endpoint.'}
            actionLabel={certSearch ? '' : 'Test Live TLS'}
            actionIcon={Globe}
            onAction={() => (showTlsModal = true)}
          />
        </div>
      {:else}
        <div class="vault-grid">
          {#each filteredSslCerts as cert (cert.path + cert.subject)}
            <article class="vault-card">
              <div class="vault-card-head">
                <div class="vault-icon" class:warn={cert.is_expiring_soon || cert.is_expired}>
                  <FileKey size={15} />
                </div>
                <div class="vault-title">
                  <h3>{cert.name}</h3>
                  <span class="truncate" title={cert.subject}>{cert.subject || 'Unknown subject'}</span>
                </div>
                <Badge variant={certTone(cert)}>{certLabel(cert)}</Badge>
              </div>

              <div class="cert-progress" title={cert.date_parse_error ? 'Expiry could not be parsed' : `${cert.days_valid} days remaining`}>
                <span class="cert-progress-fill {certTone(cert)}" style="width: {certProgress(cert)}%"></span>
              </div>

              <div class="vault-meta">
                <div class="meta-row">
                  <span class="meta-label">Issuer</span>
                  <span class="meta-value truncate" title={cert.issuer}>{cert.issuer || 'Unknown'}</span>
                </div>
                <div class="meta-row">
                  <span class="meta-label">Valid until</span>
                  <span class="meta-value">{cert.not_after || 'Unknown'}</span>
                </div>
                <div class="meta-row">
                  <span class="meta-label">Path</span>
                  <span class="meta-value mono truncate" title={cert.path}>{cert.path}</span>
                  <button class="copy-mini" onclick={() => copyText(cert.path, 'Certificate path')} title="Copy path" aria-label="Copy certificate path">
                    <Copy size={11} />
                  </button>
                </div>
              </div>

              {#if cert.san_domains.length > 0}
                <div class="san-pill-wrap">
                  {#each cert.san_domains.slice(0, 4) as san}
                    <span class="san-pill">{san}</span>
                  {/each}
                  {#if cert.san_domains.length > 4}
                    <span class="san-pill muted">+{cert.san_domains.length - 4} more</span>
                  {/if}
                </div>
              {/if}

              <div class="vault-card-footer">
                <span class="status-chip {certTone(cert)}">
                  {#if cert.is_expired}<XCircle size={12} /> Expired{:else if cert.date_parse_error}<Info size={12} /> Date unknown{:else if cert.is_expiring_soon}<Clock size={12} /> Renew soon{:else}<CheckCircle2 size={12} /> Valid{/if}
                </span>
                <div class="card-actions">
                  {#if cert.is_self_signed}<Badge variant="warning">Self-signed</Badge>{/if}
                  <Button variant="ghost" size="sm" onclick={() => copyText(cert.path, 'Certificate path')}>
                    <Copy size={12} /> Path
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
.vault-icon.warn { background: color-mix(in srgb, var(--color-warning) 14%, transparent); color: var(--color-warning); }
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
.copy-mini { border: 0; background: transparent; color: var(--color-text-muted); cursor: pointer;
    display: inline-flex; align-items: center; justify-content: center; padding: 3px; border-radius: 5px; }
.copy-mini:hover { color: var(--color-text-primary); background: var(--color-bg-hover); }
.status-chip { display: inline-flex; align-items: center; gap: 5px;
    padding: 3px 8px; border-radius: 6px; font-size: 10.5px; font-weight: 600; }
.status-chip:global(.success) { background: color-mix(in srgb, var(--color-success) 13%, transparent); color: var(--color-success); }
.status-chip:global(.warning) { background: color-mix(in srgb, var(--color-warning) 13%, transparent); color: var(--color-warning); }
.status-chip:global(.error), .status-chip:global(.danger) { background: color-mix(in srgb, var(--color-error) 13%, transparent); color: var(--color-error); }
.status-chip.muted { background: var(--color-bg-surface); color: var(--color-text-muted); }
.cert-progress { height: 5px; border-radius: 999px; background: var(--color-bg-surface); overflow: hidden; }
.cert-progress-fill { display: block; height: 100%; border-radius: inherit; background: var(--color-success); }
.cert-progress-fill:global(.warning) { background: var(--color-warning); }
.cert-progress-fill:global(.error) { background: var(--color-error); }
.san-pill-wrap { display: flex; flex-wrap: wrap; gap: 4px; }
.san-pill { font-family: var(--font-mono); font-size: 10px; padding: 1px 5px;
    border: 1px solid var(--color-border); border-radius: 4px; color: var(--color-text-secondary); }
.san-pill.muted { color: var(--color-text-muted); }
.mono { font-family: var(--font-mono); }
.muted { color: var(--color-text-muted); }
@media (max-width: 720px) {
  .vault-grid { grid-template-columns: 1fr; }
}
</style>
