<script lang="ts">
  import Button from '../../components/ui/Button.svelte';
  import { RefreshCw, ShieldAlert } from '@lucide/svelte';

  let {
    warning,
    retrying,
    onretry,
  }: {
    warning: string | null;
    retrying: boolean;
    onretry: () => void;
  } = $props();
</script>

{#if warning}
  <div
    role="alert"
    style="display:flex; gap:12px; align-items:flex-start; margin:16px 0; padding:14px 16px; border:1px solid var(--color-error); border-left-width:5px; border-radius:8px; background:var(--color-bg-card);"
  >
    <ShieldAlert size={22} color="var(--color-error)" style="flex-shrink:0; margin-top:2px;" />
    <div style="flex:1; min-width:0;">
      <div style="font-weight:700; color:var(--color-error); font-size:13px;">
        systemd reload recovery required
      </div>
      <div style="font-size:12px; color:var(--color-text-secondary); margin-top:4px;">
        The unit file on disk was written or rolled back, but systemd could still hold the
        previous in-memory configuration. Run <strong>Retry daemon-reload</strong> to reload
        it without rewriting any configuration. This warning stays until that reload is confirmed successful.
      </div>
      <pre style="white-space:pre-wrap; word-break:break-word; font-size:11px; margin:8px 0; padding:8px; background:var(--color-bg-base); border-radius:6px; color:var(--color-text-muted);">{warning}</pre>
      <Button variant="outline" class="btn-sm" onclick={onretry} disabled={retrying}>
        <RefreshCw size={13} class={retrying ? 'animate-spin-slow' : ''} /> Retry daemon-reload
      </Button>
    </div>
  </div>
{/if}
