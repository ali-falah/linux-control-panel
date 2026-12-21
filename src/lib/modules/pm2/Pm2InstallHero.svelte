<script lang="ts">
  import { AlertTriangle, Check, Copy, RotateCw } from '@lucide/svelte';
  import Button from '../../components/ui/Button.svelte';

  let {
    copiedCommand,
    copyToClipboard,
    loadData,
    refreshing,
  }: {
    copiedCommand: string | null;
    copyToClipboard: (text: string, label: string) => void;
    loadData: () => void | Promise<void>;
    refreshing: boolean;
  } = $props();
</script>

      <div class="not-installed-card">
        <div class="not-installed-hero">
          <div class="hero-icon-ring">
            <AlertTriangle size={36} class="text-amber" />
          </div>
          <h2>PM2 is not installed on this system</h2>
          <p class="hero-subtext">
            PM2 (Production Process Manager for Node.js) is required to monitor, restart, and scale your backend applications.
            Install it globally using one of the commands below:
          </p>
        </div>

        <div class="install-commands-grid">
          <div class="command-box">
            <div class="command-box-header">
              <span class="command-box-title">NPM Global (Recommended)</span>
              <span class="command-tag">Standard</span>
            </div>
            <p class="command-desc">Install PM2 globally for all system users via Node Package Manager:</p>
            <div class="code-terminal">
              <code>sudo npm install -g pm2</code>
              <button
                class="copy-btn"
                onclick={() => copyToClipboard('sudo npm install -g pm2', 'npm')}
                title="Copy command"
              >
                {#if copiedCommand === 'npm'}
                  <Check size={14} class="text-emerald" />
                {:else}
                  <Copy size={14} />
                {/if}
              </button>
            </div>
          </div>

          <div class="command-box">
            <div class="command-box-header">
              <span class="command-box-title">PNPM / Yarn</span>
              <span class="command-tag">Alternative</span>
            </div>
            <p class="command-desc">If using PNPM or Yarn modern package managers:</p>
            <div class="code-terminal">
              <code>pnpm add -g pm2</code>
              <button
                class="copy-btn"
                onclick={() => copyToClipboard('pnpm add -g pm2', 'pnpm')}
                title="Copy command"
              >
                {#if copiedCommand === 'pnpm'}
                  <Check size={14} class="text-emerald" />
                {:else}
                  <Copy size={14} />
                {/if}
              </button>
            </div>
          </div>

          <div class="command-box">
            <div class="command-box-header">
              <span class="command-box-title">Fedora / RHEL Prerequisites</span>
              <span class="command-tag">System</span>
            </div>
            <p class="command-desc">If Node.js and NPM are not yet installed on this machine:</p>
            <div class="code-terminal">
              <code>sudo dnf install -y nodejs npm</code>
              <button
                class="copy-btn"
                onclick={() => copyToClipboard('sudo dnf install -y nodejs npm', 'dnf')}
                title="Copy command"
              >
                {#if copiedCommand === 'dnf'}
                  <Check size={14} class="text-emerald" />
                {:else}
                  <Copy size={14} />
                {/if}
              </button>
            </div>
          </div>
        </div>

        <div class="not-installed-footer">
          <Button
            variant="primary"
            size="lg"
            onclick={() => loadData()}
            disabled={refreshing}
          >
            <RotateCw size={16} class={refreshing ? 'spin' : ''} />
            <span>Check Again / Refresh</span>
          </Button>
        </div>
      </div>

<style>
/* ═════════════════════════════════════════════════════════════════════════ */ /* NOT INSTALLED HERO CARD */ /* ═════════════════════════════════════════════════════════════════════════ */ .not-installed-card {
    background: var(--color-bg-card);
    border: 1px solid var(--color-border);
    border-radius: 12px;
    padding: 28px;
    display: flex;
    flex-direction: column;
    gap: 20px;
    max-width: 800px;
    margin: 0 auto;
  }.not-installed-hero {
    display: flex;
    flex-direction: column;
    align-items: center;
    text-align: center;
    gap: 10px;
  }.hero-icon-ring {
    width: 64px;
    height: 64px;
    border-radius: 50%;
    background: rgba(234, 179, 8, 0.12);
    display: flex;
    align-items: center;
    justify-content: center;
  }.not-installed-hero h2 {
    font-size: 18px;
    font-weight: 700;
    margin: 0;
  }.hero-subtext {
    font-size: 13px;
    color: var(--color-text-muted);
    max-width: 540px;
    margin: 0;
    line-height: 1.5;
  }.install-commands-grid {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }.command-box {
    background: var(--color-bg-raised);
    border: 1px solid var(--color-border-subtle);
    border-radius: 8px;
    padding: 12px 14px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }.command-box-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }.command-box-title {
    font-size: 12px;
    font-weight: 600;
  }.command-tag {
    font-size: 10px;
    background: var(--color-bg-surface);
    padding: 1px 6px;
    border-radius: 4px;
    color: var(--color-text-muted);
  }.command-desc {
    font-size: 11.5px;
    color: var(--color-text-muted);
    margin: 0;
  }.code-terminal {
    display: flex;
    align-items: center;
    justify-content: space-between;
    background: #090d13;
    border: 1px solid rgba(255, 255, 255, 0.08);
    border-radius: 6px;
    padding: 6px 10px;
  }.code-terminal code {
    font-family: var(--font-mono, monospace);
    font-size: 12px;
    color: #38bdf8;
  }.copy-btn {
    background: transparent;
    border: none;
    color: #94a3b8;
    cursor: pointer;
    padding: 2px 4px;
    border-radius: 4px;
    display: flex;
    align-items: center;
  }.copy-btn:hover {
    color: #f8fafc;
  }.not-installed-footer {
    display: flex;
    justify-content: center;
    padding-top: 8px;
  }</style>
