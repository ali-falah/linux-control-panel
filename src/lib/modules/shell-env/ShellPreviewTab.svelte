<script lang="ts">
  import { tableFeatures } from '../../actions/tableFeatures';
  import EmptyState from '../../components/ui/EmptyState.svelte';
  import { Eye, RefreshCw, CheckCircle2, AlertTriangle } from '@lucide/svelte';

  let { filteredLiveEnv, liveEnv, loadLiveEnv, previewLoading, shortPath }: any = $props();
</script>

      <div class="tab-section" style="display:flex; flex-direction:column; flex:1; min-height:0; padding: 0;">


        {#if liveEnv.length > 0}
          <!-- Diff table -->
          <div class="table-wrap module-content-scroll" style="flex: 1; min-height: 0;">
            <table use:tableFeatures class="preview-table">
              <colgroup>
                <col style="width: 19%;" />
                <col style="width: 27%;" />
                <col style="width: 26%;" />
                <col style="width: 12%;" />
                <col style="width: 16%;" />
              </colgroup>
              <thead>
                <tr>
                  <th>Variable</th>
                  <th>Live value (login shell)</th>
                  <th>Defined value (file)</th>
                  <th style="text-align:center">In sync</th>
                  <th>Source</th>
                </tr>
              </thead>
              <tbody>
                {#each filteredLiveEnv as v}
                  <tr class:row-unsynced={!v.in_sync}>
                    <td><code class="var-name">{v.name}</code></td>
                    <td><span class="var-value">{v.live_value || '(empty)'}</span></td>
                    <td>
                      {#if v.defined_value !== null}
                        <span class="var-value {!v.in_sync ? 'text-warn' : ''}">{v.defined_value}</span>
                      {:else}
                        <span class="text-muted">not in files</span>
                      {/if}
                    </td>
                    <td style="text-align:center">
                      {#if v.defined_value === null}
                        <span class="text-muted">—</span>
                      {:else if v.in_sync}
                        <CheckCircle2 size={14} style="color:var(--color-success)" />
                      {:else}
                        <AlertTriangle size={14} style="color:var(--color-warning)" />
                      {/if}
                    </td>
                    <td>
                      {#if v.source_path}
                        <span class="source-badge">{shortPath(v.source_path)}</span>
                      {:else}
                        <span class="text-muted">—</span>
                      {/if}
                    </td>
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
        {:else if !previewLoading}
          <EmptyState
            icon={Eye}
            title="No environment loaded"
            description="Load your login shell environment to compare the values defined in your profile files with what the shell actually resolves."
            actionLabel="Preview env"
            actionIcon={RefreshCw}
            onAction={loadLiveEnv}
          />
        {:else}
          <div class="center-state"><div class="spinner"></div> Running your login shell…</div>
        {/if}
      </div>

<style>

.tab-section { padding: 16px; display: flex; flex-direction: column; gap: 12px; flex: 1; min-height: 0; }
.spinner {
    width: 22px; height: 22px;
    border: 2px solid rgba(255,255,255,0.1);
    border-top-color: var(--color-accent);
    border-radius: 50%;
    animation: spin 0.8s linear infinite;
  }
.center-state {
    display: flex; align-items: center; justify-content: center;
    gap: 10px; padding: 48px; color: var(--color-text-muted);
  }
.var-name {
    font-family: var(--font-mono); font-size: 12px;
    color: var(--color-text-primary); font-weight: 600;
    overflow-wrap: anywhere;
  }
.preview-table {
    table-layout: fixed;
    min-width: 900px;
  }
.preview-table thead th { white-space: nowrap; }
.preview-table tbody td { vertical-align: top; }
.var-value {
    font-family: var(--font-mono); font-size: 12px;
    color: var(--color-text-secondary);
    word-break: break-all;
  }
.source-badge {
    display: inline-block;
    font-size: 10px;
    color: var(--color-text-muted);
    font-family: var(--font-mono);
    padding: 1px 5px;
    background: rgba(255,255,255,0.04);
    border-radius: 4px;
    margin-left: 6px;
  }
.row-unsynced { background: rgba(245,158,11,0.06); }
.text-warn { color: var(--color-warning) !important; }
.text-muted { color: var(--color-text-muted) !important; }
</style>
