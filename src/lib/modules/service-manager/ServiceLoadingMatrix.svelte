<script lang="ts">
  import type { LucideIcon } from '@lucide/svelte';

  let {
    title,
    subtitle,
    icon: Icon,
  }: {
    title: string;
    subtitle: string;
    icon: LucideIcon;
  } = $props();
</script>

<div class="cyber-loading-matrix">
  <div class="cyber-scanner-hero">
    <div class="cyber-radar-orb">
      <div class="radar-sweep"></div>
      <Icon size={24} class="radar-core-icon" />
    </div>
    <div class="cyber-scan-text">
      <div class="cyber-scan-title">{title}</div>
      <div class="cyber-scan-sub">{subtitle}</div>
    </div>
  </div>
  <div class="cyber-skeleton-rows">
    {#each [1, 2, 3, 4, 5, 6, 7] as _idx}
      <div class="cyber-shimmer-row" style="animation-delay: {_idx * 0.12}s">
        <div class="shimmer-col-name">
          <div class="shimmer-pill-title"></div>
          <div class="shimmer-pill-sub"></div>
        </div>
        <div class="shimmer-col-badge"></div>
        <div class="shimmer-col-state"></div>
        <div class="shimmer-col-actions"></div>
      </div>
    {/each}
  </div>
</div>

<style>
  .cyber-loading-matrix {
    display: flex;
    flex-direction: column;
    padding: 16px;
    gap: 14px;
    height: 100%;
    min-height: 380px;
    background: var(--color-bg-base);
  }
  .cyber-scanner-hero {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 12px 16px;
    border-radius: 8px;
    background: linear-gradient(135deg, rgba(0, 218, 243, 0.07) 0%, rgba(37, 99, 235, 0.04) 100%);
    border: 1px solid rgba(0, 218, 243, 0.22);
    box-shadow: 0 4px 20px rgba(0, 0, 0, 0.12), inset 0 0 16px rgba(0, 218, 243, 0.03);
  }
  .cyber-radar-orb {
    position: relative;
    width: 40px;
    height: 40px;
    border-radius: 50%;
    background: rgba(0, 218, 243, 0.08);
    border: 1.5px solid rgba(0, 218, 243, 0.35);
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
    box-shadow: 0 0 14px rgba(0, 218, 243, 0.25);
    overflow: hidden;
  }
  .radar-sweep {
    position: absolute;
    inset: 0;
    border-radius: 50%;
    background: conic-gradient(from 0deg, transparent 0deg, rgba(0, 218, 243, 0.3) 300deg, rgba(0, 218, 243, 0.75) 360deg);
    animation: radar-rotate 1.8s linear infinite;
  }
  @keyframes radar-rotate {
    from { transform: rotate(0deg); }
    to { transform: rotate(360deg); }
  }
  :global(.radar-core-icon) {
    position: relative;
    z-index: 2;
    color: var(--color-accent);
    filter: drop-shadow(0 0 4px var(--color-accent));
  }
  .cyber-scan-text {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .cyber-scan-title {
    font-size: 13px;
    font-weight: 700;
    color: var(--color-text-primary);
    letter-spacing: -0.01em;
  }
  .cyber-scan-sub {
    font-size: 11px;
    color: var(--color-text-muted);
  }
  .cyber-skeleton-rows {
    display: flex;
    flex-direction: column;
    gap: 7px;
    flex: 1;
  }
  .cyber-shimmer-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 10px 14px;
    border-radius: 6px;
    background: var(--color-bg-card);
    border: 1px solid var(--color-border);
    position: relative;
    overflow: hidden;
    gap: 14px;
  }
  .cyber-shimmer-row::after {
    content: '';
    position: absolute;
    top: 0;
    left: -150%;
    width: 150%;
    height: 100%;
    background: linear-gradient(90deg, transparent 0%, rgba(0, 218, 243, 0.09) 50%, transparent 100%);
    animation: cyber-shimmer 1.6s infinite ease-in-out;
  }
  @keyframes cyber-shimmer {
    0% { transform: translateX(0); }
    100% { transform: translateX(200%); }
  }
  .shimmer-col-name {
    display: flex;
    flex-direction: column;
    gap: 5px;
    flex: 1;
  }
  .shimmer-pill-title {
    width: 140px;
    height: 13px;
    border-radius: 4px;
    background: var(--color-bg-raised);
  }
  .shimmer-pill-sub {
    width: 220px;
    height: 9px;
    border-radius: 3px;
    background: var(--color-bg-hover);
  }
  .shimmer-col-badge {
    width: 54px;
    height: 18px;
    border-radius: 999px;
    background: var(--color-bg-raised);
  }
  .shimmer-col-state {
    width: 50px;
    height: 16px;
    border-radius: 4px;
    background: var(--color-bg-raised);
  }
  .shimmer-col-actions {
    width: 65px;
    height: 24px;
    border-radius: 6px;
    background: var(--color-bg-raised);
  }
</style>
