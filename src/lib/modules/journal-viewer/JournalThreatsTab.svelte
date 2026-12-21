<script lang="ts">
  import { RefreshCw, ShieldAlert, ShieldCheck, Shield } from '@lucide/svelte';
  import Badge from '../../components/ui/Badge.svelte';
  import Button from '../../components/ui/Button.svelte';
  import EmptyState from '../../components/ui/EmptyState.svelte';
  import { uiStore } from '../../stores/ui.svelte.ts';
  import HighlightedText from './HighlightedText.svelte';
  import JournalLoadingState from './JournalLoadingState.svelte';
  import JournalTableFooter from './JournalTableFooter.svelte';

  let {
    loadingThreats,
    filteredThreats,
    threatsError,
    hasActiveSearch,
    searchQuery,
    threatRules,
    onClearSearch,
    onRetry,
  }: {
    loadingThreats: boolean;
    filteredThreats: any[];
    threatsError: string;
    hasActiveSearch: boolean;
    searchQuery: string;
    threatRules: any[];
    onClearSearch: () => void;
    onRetry: () => void;
  } = $props();
</script>

{#if loadingThreats}
  <JournalLoadingState label="Analyzing runtime threats…" />
{:else if filteredThreats.length === 0 && hasActiveSearch}
  <EmptyState
    icon={ShieldCheck}
    title="No Matching Threats"
    description={`No threat findings matched "${searchQuery}". Clear the search or rescan the selected range.`}
    actionLabel="Clear Search"
    onAction={onClearSearch}
  />
{:else if filteredThreats.length === 0 && threatsError}
  <EmptyState
    icon={ShieldAlert}
    title="Threat scan unavailable"
    description="The correlation engine could not complete. Check the error above and retry."
    actionLabel="Retry Scan"
    onAction={onRetry}
  />
{:else if filteredThreats.length === 0}
  <div style="display:flex; flex-direction:column; gap:16px; padding:12px 8px; box-sizing:border-box; width:100%;">
    <!-- Status Card -->
    <div style="background:var(--color-bg-card); border:1px solid var(--color-border); border-radius:12px; padding:20px; display:flex; align-items:center; justify-content:space-between; flex-wrap:wrap; gap:16px;">
      <div style="display:flex; align-items:center; gap:16px;">
        <div style="width:44px; height:44px; border-radius:50%; background:rgba(34,197,94,0.12); display:flex; align-items:center; justify-content:center; flex-shrink:0;">
          <ShieldCheck size={26} color="var(--color-success)" />
        </div>
        <div>
          <div style="font-size:15px; font-weight:700; color:var(--color-text-primary); display:flex; align-items:center; gap:8px;">
            No Active Runtime Threats Detected
            <span style="font-size:10px; font-weight:700; padding:2px 8px; border-radius:10px; background:rgba(34,197,94,0.15); color:var(--color-success); font-family:var(--font-mono);">PROTECTED</span>
          </div>
          <div style="font-size:12px; color:var(--color-text-muted); margin-top:2px;">
            The real-time threat correlation engine evaluated authentication & audit logs for the selected range with 0 security violations.
          </div>
        </div>
      </div>
      <button class="header-refresh-btn" onclick={onRetry} disabled={loadingThreats}>
        <RefreshCw size={13} class={loadingThreats ? 'animate-spin-slow' : ''} /> Rescan Logs
      </button>
    </div>

    <!-- Active Safeguard Rules Grid -->
    <div style="background:var(--color-bg-raised); border:1px solid var(--color-border); border-radius:10px; padding:16px;">
      <div style="font-size:11px; font-weight:700; text-transform:uppercase; letter-spacing:0.05em; color:var(--color-text-muted); margin-bottom:12px;">
        Built-in Detection Rules
      </div>
      <div style="display:grid; grid-template-columns:repeat(auto-fit, minmax(260px, 1fr)); gap:10px;">
        {#if threatRules.length > 0}
          {#each threatRules as rule (rule.id)}
            <div style="background:var(--color-bg-card); border:1px solid var(--color-border); border-radius:8px; padding:10px 12px; display:flex; align-items:flex-start; gap:10px;">
              <ShieldCheck size={16} color="var(--color-success)" style="margin-top:2px; flex-shrink:0;" />
              <div>
                <div style="font-size:12px; font-weight:600; color:var(--color-text-primary);">{rule.title}</div>
                <div style="font-size:11px; color:var(--color-text-muted);">{rule.description}</div>
              </div>
            </div>
          {/each}
        {:else}
          <div style="font-size:11.5px; color:var(--color-text-muted);">Detection-rule metadata is unavailable.</div>
        {/if}
      </div>
    </div>
  </div>
{:else}
  <div style="display:flex; flex-direction:column; gap:12px; padding: 8px; box-sizing: border-box; width: 100%;">
    {#each filteredThreats as threat}
      <div style="background: var(--color-bg-card); border: 1px solid var(--color-border); border-radius: 8px; padding: 16px; display: flex; justify-content: space-between; align-items: flex-start; gap: 16px; box-sizing: border-box; width: 100%;">
        <div style="display:flex; flex-direction:column; gap:6px;">
          <div style="display:flex; align-items:center; gap:8px;">
            <ShieldAlert size={16} color={threat.severity === 'Critical' ? 'var(--color-error)' : 'var(--color-warning)'} />
            <h3 style="font-size: 14px; font-weight: 700; margin: 0; color: var(--color-text-primary);">
              <HighlightedText text={threat.title} query={searchQuery} />
            </h3>
            <Badge variant={threat.severity === 'Critical' ? 'error' : 'warning'} style="text-transform: uppercase;">
              {threat.severity}
            </Badge>
            <span style="font-size: 11px; color: var(--color-text-muted); font-family: var(--font-mono);">{threat.timestamp}</span>
          </div>
          <p style="font-size: 12px; color: var(--color-text-secondary); margin: 4px 0 0 0; line-height: 1.5;">
            <HighlightedText text={threat.description} query={searchQuery} />
          </p>
          <div style="margin-top: 8px;">
            <Badge variant="muted" style="text-transform: uppercase; background: var(--color-bg-hover); color: var(--color-text-muted);">
              {threat.category}
            </Badge>
          </div>
        </div>
        <Button 
          variant="ghost" 
          style="border-color: var(--color-border);"
          onclick={() => {
            uiStore.securityCategoryFilter = 'Runtime Threats';
            uiStore.securitySeverityFilter = 'all';
            uiStore.setActiveTab('security-auditor');
          }}
        >
          Investigate
        </Button>
      </div>
    {/each}
  </div>
  {#if filteredThreats.length > 0}
    <JournalTableFooter
      icon={Shield}
      countText={`${filteredThreats.length.toLocaleString()} threats in range`}
    />
  {/if}
{/if}
