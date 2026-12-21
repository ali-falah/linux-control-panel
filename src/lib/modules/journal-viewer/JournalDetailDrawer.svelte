<script lang="ts">
  import { Check, Copy, Sliders, Code, Filter, Terminal, Sparkles } from '@lucide/svelte';
  import SideDrawer from '../../components/SideDrawer.svelte';
  import Button from '../../components/ui/Button.svelte';
  import { uiStore } from '../../stores/ui.svelte.ts';
  import { aiStore } from '../../stores/aiStore.svelte.ts';
  import {
    formatTimestamp,
    getPriorityClass,
    getPriorityLabel,
    getStructuredLogFields,
  } from './journalFormat';

  let {
    selectedLog,
    isOpen = $bindable(false),
    activeDrawerTab = $bindable<'fields' | 'json'>('fields'),
    copiedField,
    onCopyField,
    onFilterByUnit,
    onFilterByPid,
  }: {
    selectedLog: any | null;
    isOpen?: boolean;
    activeDrawerTab?: 'fields' | 'json';
    copiedField: string | null;
    onCopyField: (name: string, value: string) => void;
    onFilterByUnit: (unitName: string) => void;
    onFilterByPid: (pid: string) => void;
  } = $props();
</script>

{#if selectedLog}
  <SideDrawer
    bind:isOpen
    title={selectedLog._SYSTEMD_UNIT || selectedLog.SYSLOG_IDENTIFIER || selectedLog._COMM || 'Log Entry'}
    subtitle={`${formatTimestamp(selectedLog.__REALTIME_TIMESTAMP)} · Priority ${selectedLog.PRIORITY} (${getPriorityLabel(selectedLog.PRIORITY)})`}
    width="580px"
  >
    {#snippet headerActions()}
      <div style="display: flex; align-items: center; gap: 6px; margin-right: 8px;">
        <Button
          variant={activeDrawerTab === 'fields' ? 'primary' : 'ghost'}
          size="sm"
          aria-pressed={activeDrawerTab === 'fields'}
          onclick={() => activeDrawerTab = 'fields'}
        >
          <Sliders size={12} /> Fields
        </Button>
        <Button
          variant={activeDrawerTab === 'json' ? 'primary' : 'ghost'}
          size="sm"
          aria-pressed={activeDrawerTab === 'json'}
          onclick={() => activeDrawerTab = 'json'}
        >
          <Code size={12} /> Raw JSON
        </Button>
        <Button
          variant="outline"
          size="sm"
          onclick={() => onCopyField('Raw JSON', JSON.stringify(selectedLog, null, 2))}
        >
          {#if copiedField === 'Raw JSON'}
            <Check size={12} style="color: var(--color-success);" /> Copied
          {:else}
            <Copy size={12} /> Copy JSON
          {/if}
        </Button>
      </div>
    {/snippet}

    <div class="log-drawer-body">
      <!-- Top Overview Banner -->
      <div class="drawer-overview-card {getPriorityClass(selectedLog.PRIORITY)}">
        <!-- Action Quick-Bar -->
        <div style="display: flex; align-items: center; flex-wrap: wrap; gap: 6px; margin-top: 10px; padding-top: 8px; border-top: 1px solid var(--color-border-subtle);">
          {#if selectedLog._SYSTEMD_UNIT || selectedLog.SYSLOG_IDENTIFIER}
            {@const u = selectedLog._SYSTEMD_UNIT || selectedLog.SYSLOG_IDENTIFIER}
            <button
              type="button"
              class="drawer-action-btn"
              onclick={() => onFilterByUnit(u)}
              title="Filter journal logs by {u}"
            >
              <Filter size={12} /> Filter by Unit
            </button>
          {/if}
          {#if selectedLog._PID}
            <button
              type="button"
              class="drawer-action-btn"
              onclick={() => onFilterByPid(String(selectedLog._PID))}
              title="Filter journal logs by PID {selectedLog._PID}"
            >
              <Terminal size={12} /> Filter by PID ({selectedLog._PID})
            </button>
          {/if}
          {#if uiStore.advancedFeatures && aiStore.enabled && selectedLog.MESSAGE}
            <button
              type="button"
              class="drawer-action-btn ai-btn"
              onclick={() => aiStore.diagnoseLogError(String(selectedLog.MESSAGE), selectedLog._SYSTEMD_UNIT || selectedLog.SYSLOG_IDENTIFIER || 'kernel')}
              title="Diagnose log with AI"
            >
              <Sparkles size={12} style="color: var(--color-accent);" /> Diagnose with AI
            </button>
          {/if}
        </div>
      </div>

      {#if activeDrawerTab === 'fields'}
        <!-- Message Box -->
        <div class="drawer-section">
          <div class="drawer-section-title">
            <span>Log Message</span>
            <button 
              type="button" 
              class="field-copy-btn"
              onclick={() => onCopyField('Message', String(selectedLog.MESSAGE || ''))}
              title="Copy message"
            >
              {#if copiedField === 'Message'}<Check size={11} /> Copied{:else}<Copy size={11} /> Copy{/if}
            </button>
          </div>
          <div class="drawer-msg-box">
            {selectedLog.MESSAGE || '(Empty log message)'}
          </div>
        </div>

        <!-- Structured Metadata Table -->
        <div class="drawer-section">
          <div class="drawer-section-title">
            <span>Systemd Metadata</span>
          </div>

          <div class="drawer-fields-table">
            {#each getStructuredLogFields(selectedLog) as item}
              <div class="drawer-field-row">
                <div class="drawer-field-key" title={item.desc || item.key}>{item.label || item.key}</div>
                <div class="drawer-field-val" title={String(item.val)}>
                  <code>{String(item.val)}</code>
                </div>
                <button
                  type="button"
                  class="field-row-copy-btn"
                  onclick={() => onCopyField(item.key, String(item.val))}
                  title="Copy {item.key}"
                >
                  {#if copiedField === item.key}
                    <Check size={11} style="color: var(--color-success);" />
                  {:else}
                    <Copy size={11} />
                  {/if}
                </button>
              </div>
            {/each}
          </div>
        </div>
      {:else}
        <!-- Raw JSON Inspector -->
        <div class="drawer-section">
          <pre class="drawer-raw-json"><code>{JSON.stringify(selectedLog, null, 2)}</code></pre>
        </div>
      {/if}
    </div>
  </SideDrawer>
{/if}

<style>
  /* ── Log Detail Drawer Styles ─────────────────────────────────────────── */
  .log-drawer-body {
    display: flex;
    flex-direction: column;
    gap: 16px;
    padding: 16px;
  }
  .drawer-overview-card {
    background: var(--color-bg-card);
    border: 1px solid var(--color-border);
    border-radius: 8px;
    padding: 14px;
    box-shadow: 0 2px 10px rgba(0, 0, 0, 0.2);
  }
  .drawer-action-btn {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 4px 8px;
    border-radius: 5px;
    border: 1px solid var(--color-border);
    background: var(--color-bg-raised);
    color: var(--color-text-secondary);
    font-size: 11px;
    font-family: var(--font-sans);
    cursor: pointer;
    transition: all 0.15s ease;
  }
  .drawer-action-btn:hover {
    background: var(--color-bg-hover);
    color: var(--color-text-primary);
    border-color: var(--color-accent);
  }
  .drawer-action-btn.ai-btn:hover {
    border-color: var(--color-accent);
    color: var(--color-accent);
  }
  .drawer-section {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .drawer-section-title {
    display: flex;
    align-items: center;
    justify-content: space-between;
    font-size: 11px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--color-text-muted);
  }
  .field-copy-btn {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    background: transparent;
    border: none;
    color: var(--color-text-muted);
    font-size: 11px;
    cursor: pointer;
    padding: 2px 4px;
    border-radius: 4px;
    transition: color 0.15s ease;
  }
  .field-copy-btn:hover {
    color: var(--color-accent);
  }
  .drawer-msg-box {
    background: var(--color-bg-base);
    border: 1px solid var(--color-border);
    border-radius: 6px;
    padding: 12px;
    font-family: var(--font-mono);
    font-size: 12px;
    line-height: 1.5;
    color: var(--color-text-primary);
    white-space: pre-wrap;
    word-break: break-word;
    max-height: 200px;
    overflow-y: auto;
  }
  .drawer-fields-table {
    display: flex;
    flex-direction: column;
    border: 1px solid var(--color-border);
    border-radius: 6px;
    overflow: hidden;
    background: var(--color-bg-card);
  }
  .drawer-field-row {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 7px 10px;
    border-bottom: 1px solid var(--color-border-subtle);
    font-size: 12px;
  }
  .drawer-field-row:last-child {
    border-bottom: none;
  }
  .drawer-field-row:hover {
    background: var(--color-bg-hover);
  }
  .drawer-field-key {
    width: 140px;
    flex-shrink: 0;
    font-weight: 600;
    color: var(--color-text-secondary);
    font-size: 11.5px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .drawer-field-val {
    flex: 1;
    min-width: 0;
    font-family: var(--font-mono);
    font-size: 11.5px;
    color: var(--color-text-primary);
    white-space: normal;
    overflow-wrap: anywhere;
  }
  .drawer-field-val code {
    background: transparent;
    padding: 0;
    color: inherit;
    font-family: inherit;
  }
  .field-row-copy-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 20px;
    height: 20px;
    padding: 0;
    border: none;
    background: transparent;
    color: var(--color-text-muted);
    border-radius: 4px;
    cursor: pointer;
    opacity: 0.6;
    transition: all 0.15s ease;
    flex-shrink: 0;
  }
  .field-row-copy-btn:hover {
    opacity: 1;
    color: var(--color-accent);
    background: var(--color-bg-hover);
  }
  .drawer-raw-json {
    background: var(--color-bg-base);
    border: 1px solid var(--color-border);
    border-radius: 6px;
    padding: 12px;
    font-family: var(--font-mono);
    font-size: 11.5px;
    line-height: 1.4;
    color: var(--color-text-secondary);
    white-space: pre-wrap;
    word-break: break-all;
    max-height: 500px;
    overflow-y: auto;
    margin: 0;
  }
  .drawer-action-btn:focus-visible,
  .field-copy-btn:focus-visible,
  .field-row-copy-btn:focus-visible {
    outline: 2px solid var(--color-accent);
    outline-offset: 1px;
  }
</style>
