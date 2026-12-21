<script lang="ts">
  import { Layers } from '@lucide/svelte';
  import Button from '../../components/ui/Button.svelte';
  import { portal } from '../../actions/portal.ts';
  import type { Pm2Process } from './types';

  let {
    showScaleModal = $bindable(false),
    scaleTarget,
    scaleInstances = $bindable(1),
    scaling,
    submitScale,
  }: {
    showScaleModal?: boolean;
    scaleTarget: Pm2Process | null;
    scaleInstances?: number;
    scaling: boolean;
    submitScale: () => void | Promise<void>;
  } = $props();
</script>

{#if showScaleModal && scaleTarget}
  <div use:portal class="modal-backdrop" onclick={() => showScaleModal = false} role="presentation">
    <div
      class="modal-card scale-modal-card"
      onclick={(e) => e.stopPropagation()}
      onkeydown={(e) => e.stopPropagation()}
      role="dialog"
      aria-modal="true"
      aria-labelledby="scale-modal-title"
      tabindex="-1"
    >
      <div class="modal-header">
        <div class="modal-title-wrap">
          <Layers size={18} class="text-accent" />
          <h3 id="scale-modal-title">Scale {scaleTarget.name}</h3>
        </div>
        <button class="modal-close-btn" onclick={() => showScaleModal = false}>×</button>
      </div>
      <div class="modal-body">
        <p class="scale-copy">
          This application is running in cluster mode with
          <strong>{scaleTarget.instances}</strong> instance(s). PM2 will add or remove workers without
          a full restart.
        </p>
        <label class="form-label" for="scale-instances">Instances</label>
        <div class="scale-input-row">
          <input
            id="scale-instances"
            class="form-input"
            type="number"
            min="1"
            max="64"
            bind:value={scaleInstances}
          />
          <span class="scale-hint">1–64 workers</span>
        </div>
      </div>
      <div class="modal-footer">
        <Button variant="outline" onclick={() => showScaleModal = false} disabled={scaling}>
          Cancel
        </Button>
        <Button variant="primary" onclick={submitScale} disabled={scaling}>
          {scaling ? 'Scaling…' : 'Apply'}
        </Button>
      </div>
    </div>
  </div>
{/if}

<style>
  .modal-backdrop {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.65);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 99990;
    padding: 20px;
  }
  .modal-card {
    background: var(--color-bg-card);
    border: 1px solid var(--color-border);
    border-radius: 14px;
    width: 100%;
    max-width: 580px;
    max-height: 90vh;
    display: flex;
    flex-direction: column;
    box-shadow: 0 10px 30px rgba(0, 0, 0, 0.4);
    overflow: hidden;
  }
  .modal-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 16px 20px;
    border-bottom: 1px solid var(--color-border-subtle);
  }
  .modal-title-wrap {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .modal-title-wrap h3 {
    margin: 0;
    font-size: 14px;
    font-weight: 700;
    color: var(--color-text-primary);
  }
  .modal-close-btn {
    background: transparent;
    border: none;
    color: var(--color-text-muted);
    font-size: 20px;
    line-height: 1;
    cursor: pointer;
    padding: 2px 6px;
    border-radius: 6px;
  }
  .modal-body {
    padding: 18px 20px;
    overflow-y: auto;
  }
  .form-label {
    display: block;
    font-size: 11px;
    font-weight: 600;
    color: var(--color-text-secondary);
    margin-bottom: 6px;
  }
  .form-input {
    background: var(--color-bg-raised);
    border: 1px solid var(--color-border);
    border-radius: 7px;
    padding: 8px 10px;
    font-size: 12px;
    color: var(--color-text-primary);
    font-family: inherit;
    outline: none;
  }
  .form-input:focus {
    border-color: var(--color-accent);
  }
  .modal-footer {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    padding: 12px 20px;
    border-top: 1px solid var(--color-border-subtle);
  }
/* Scale modal */ .scale-modal-card {
    max-width: 440px;
    width: 100%;
  }.scale-copy {
    margin: 0 0 14px;
    font-size: 12px;
    line-height: 1.5;
    color: var(--color-text-secondary);
  }.scale-input-row {
    display: flex;
    align-items: center;
    gap: 10px;
  }.scale-input-row .form-input {
    max-width: 120px;
  }.scale-hint {
    font-size: 10.5px;
    color: var(--color-text-muted);
  }</style>
