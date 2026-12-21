<script lang="ts">
  import { AlertTriangle, FileText } from '@lucide/svelte';
  import Button from '../../components/ui/Button.svelte';
  import { portal } from '../../actions/portal.ts';
  import type { AttentionSummary, NeedsAttentionItem } from './types';

  let {
    showAttentionModal = $bindable(false),
    attentionSummary,
    openLogsFor,
  }: {
    showAttentionModal?: boolean;
    attentionSummary: AttentionSummary;
    openLogsFor: (filter: NonNullable<NeedsAttentionItem['logFilter']>) => void;
  } = $props();
</script>

{#if showAttentionModal}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <div use:portal class="modal-backdrop" onclick={(e) => { if(e.target === e.currentTarget) showAttentionModal = false; }} role="presentation">
    <div class="modal-glass-card modal-attention-card" onclick={(e) => e.stopPropagation()} role="dialog" aria-modal="true" tabindex="-1">
      <div class="modal-header-row">
        <div style="display:flex; align-items:center; gap:10px;">
          <AlertTriangle size={20} style="color: {attentionSummary.severity === 'critical' ? 'var(--color-error)' : 'var(--color-warning)'};" />
          <div>
            <h3 style="margin:0; font-size:16px; font-weight:700; color:var(--color-text-primary);">
              Needs Attention ({attentionSummary.count})
            </h3>
            <span style="font-size:11.5px; color:var(--color-text-muted);">
              System conditions that exceed normal thresholds and require administrative review
            </span>
          </div>
        </div>
        <button type="button" class="close-modal-btn" onclick={() => showAttentionModal = false}>&times;</button>
      </div>

      <div class="attention-modal-list">
        {#each attentionSummary.list as item (item.id)}
          <div class="attention-modal-item {item.severity}">
            <div class="attention-item-left">
              <span class="status-dot {item.severity}"></span>
              <div class="attention-item-info">
                <span class="attention-item-label">{item.label}</span>
                <span class="attention-item-val mono">{item.value}</span>
                <span class="attention-item-val">{item.checkedAt}</span>
                <span class="attention-item-guidance">{item.guidance}</span>
              </div>
            </div>
            <div class="attention-item-buttons">
              {#if item.logFilter}
                <Button
                  variant="ghost"
                  size="sm"
                  title="Open the journal entries that prove this problem"
                  onclick={() => {
                    showAttentionModal = false;
                    openLogsFor(item.logFilter!);
                  }}
                >
                  <FileText size={13} /> View evidence
                </Button>
              {/if}
              <Button
                variant="primary"
                size="sm"
                onclick={() => {
                  showAttentionModal = false;
                  item.action();
                }}
              >
                <span>{item.actionLabel} &rarr;</span>
              </Button>
            </div>
          </div>
        {/each}
      </div>

      <div style="margin-top:16px; display:flex; justify-content:flex-end;">
        <Button variant="default" size="sm" onclick={() => showAttentionModal = false}>Close</Button>
      </div>
    </div>
  </div>
{/if}

<style>
  /* ── Needs Attention Modal Styles ── */
  .modal-glass-card.modal-attention-card {
    width: 900px !important;
    max-width: calc(100vw - 40px) !important;
    max-height: 88vh !important;
    display: flex !important;
    flex-direction: column !important;
    box-sizing: border-box !important;
    padding: 22px !important;
  }

  .attention-modal-list {
    display: flex;
    flex-direction: column;
    gap: 10px;
    margin-top: 14px;
    overflow-y: auto;
    max-height: 60vh;
    padding-right: 4px;
  }

  .attention-item-buttons {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-shrink: 0;
    margin-left: auto;
  }

  .attention-modal-item {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    padding: 10px 14px;
    border-radius: 8px;
    background: var(--color-bg-base);
    border: 1px solid var(--color-border-subtle);
    gap: 10px 12px;
  }

  .attention-modal-item.critical {
    border-left: 3.5px solid var(--color-error);
  }

  .attention-modal-item.warning {
    border-left: 3.5px solid var(--color-warning);
  }

  .attention-item-left {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
    flex: 1;
  }

  .attention-item-info {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .attention-item-label {
    font-size: 13px;
    font-weight: 600;
    color: var(--color-text-primary);
  }

  .attention-item-val {
    font-size: 11.5px;
    color: var(--color-text-secondary);
  }

  .attention-item-guidance {
    margin-top: 3px;
    font-size: 11.5px;
    line-height: 1.35;
    color: var(--color-text-secondary);
    max-width: 52ch;
  }

  .modal-header-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 12px;
    padding-bottom: 8px;
    border-bottom: 1px solid var(--color-border);
  }

  /* ── Modal Backdrop ── */
  .modal-backdrop {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.65);
    z-index: 99990;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 16px;
  }

  .modal-glass-card {
    background: var(--color-bg-card);
    border: 1px solid var(--color-border);
    border-radius: 14px;
    padding: 20px;
    box-shadow: 0 20px 50px rgba(0, 0, 0, 0.45);
  }

  .close-modal-btn {
    background: transparent;
    border: none;
    color: var(--color-text-muted);
    font-size: 18px;
    cursor: pointer;
    padding: 0 4px;
  }


  .mono { font-family: var(--font-mono); }

  .status-dot { width: 7px; height: 7px; border-radius: 50%; flex-shrink: 0; }
  .status-dot:global(.active) { background: var(--color-success); }
  .status-dot:global(.critical) { background: var(--color-error); }
  .status-dot:global(.warning) { background: var(--color-warning); }
  .status-dot:global(.inactive) { background: #6b7280; }
</style>
