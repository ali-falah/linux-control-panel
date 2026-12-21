<script lang="ts">
  import type { Component } from 'svelte';
  import { ChevronDown, RefreshCw } from '@lucide/svelte';

  let {
    icon: Icon,
    countText,
    countTitle = '',
    secondaryText = undefined,
    actionLabel = undefined,
    actionTitle = '',
    actionDisabled = false,
    actionLoading = false,
    onAction = undefined,
  }: {
    icon: Component<any>;
    countText: string;
    countTitle?: string;
    secondaryText?: string;
    actionLabel?: string;
    actionTitle?: string;
    actionDisabled?: boolean;
    actionLoading?: boolean;
    onAction?: () => void;
  } = $props();
</script>

<div class="journal-table-footer">
  <div class="journal-footer-stats">
    <span class="journal-footer-count" title={countTitle}>
      <Icon size={12} />
      {countText}
    </span>
    {#if secondaryText}
      <span class="journal-footer-time">{secondaryText}</span>
    {/if}
  </div>
  {#if actionLabel}
    <button
      type="button"
      class="journal-footer-action"
      onclick={onAction}
      disabled={actionDisabled}
      title={actionTitle}
    >
      {#if actionLoading}<RefreshCw size={12} class="animate-spin-slow" />{:else}<ChevronDown size={12} />{/if}
      {actionLabel}
    </button>
  {/if}
</div>

<style>
  .journal-table-footer {
    display: flex;
    align-items: center;
    gap: 12px;
    flex-wrap: wrap;
    padding: 7px 12px;
    border-top: 1px solid var(--color-border);
    background: var(--color-bg-raised);
    font-size: 11.5px;
    color: var(--color-text-secondary);
    font-family: var(--font-sans);
    flex-shrink: 0;
  }

  .journal-footer-stats {
    display: flex;
    align-items: center;
    gap: 12px;
    min-width: 0;
  }

  .journal-footer-count {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-weight: 600;
    color: var(--color-text-primary);
  }

  .journal-footer-time {
    color: var(--color-text-muted);
  }

  .journal-footer-action {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    margin-left: auto;
    padding: 4px 10px;
    border: 1px solid var(--color-accent-glow);
    border-radius: 6px;
    background: var(--color-accent-muted);
    color: var(--color-accent);
    font-size: 11.5px;
    font-weight: 600;
    font-family: var(--font-sans);
    cursor: pointer;
    transition: border-color 0.15s ease;
  }

  .journal-footer-action:hover:not(:disabled) {
    border-color: var(--color-accent);
  }

  .journal-footer-action:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }

  .journal-footer-action:focus-visible {
    outline: 2px solid var(--color-accent);
    outline-offset: 1px;
  }
</style>
