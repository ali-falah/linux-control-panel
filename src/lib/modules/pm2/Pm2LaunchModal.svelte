<script lang="ts">
  import { AlertTriangle, Check, Copy, FileText, Folder, Layers, Play, Plus, Sparkles, Terminal, Zap } from '@lucide/svelte';
  import Button from '../../components/ui/Button.svelte';
  import Stepper from '../../components/ui/Stepper.svelte';
  import { portal } from '../../actions/portal.ts';
  import { uiStore } from '../../stores/ui.svelte.ts';

  interface LaunchFormState {
    script_path: string;
    name: string;
    cwd: string;
    exec_mode: string;
    instances: number;
    watch: boolean;
    max_memory_restart: string;
    args: string;
    env_vars: Array<{ key: string; value: string }>;
  }

  let {
    showLaunchModal = $bindable(false),
    launchStep = $bindable(1),
    launchForm,
    bulkEnvText = $bindable(''),
    showBulkEnvInput = $bindable(false),
    detectedRuntime,
    launchPathLooksLikeFolder,
    launchDuplicateError,
    livePm2Command,
    copiedCommand,
    copyToClipboard,
    launchProcess,
    browseScriptFile,
    browseWorkingDir,
    inferLaunchHints,
    addEnvRow,
    parseAndApplyBulkEnv,
    addEnvPreset,
    removeEnvRow,
  }: {
    showLaunchModal?: boolean;
    launchStep?: 1 | 2 | 3;
    launchForm: LaunchFormState;
    bulkEnvText?: string;
    showBulkEnvInput?: boolean;
    detectedRuntime: { label: string; badge: string; type: string } | null;
    launchPathLooksLikeFolder: boolean;
    launchDuplicateError: string | null;
    livePm2Command: string;
    copiedCommand: string | null;
    copyToClipboard: (text: string, label: string) => void;
    launchProcess: () => void | Promise<void>;
    browseScriptFile: () => void | Promise<void>;
    browseWorkingDir: () => void | Promise<void>;
    inferLaunchHints: (forceName?: boolean, forceCwd?: boolean) => void;
    addEnvRow: () => void;
    parseAndApplyBulkEnv: () => void;
    addEnvPreset: (key: string, value: string) => void;
    removeEnvRow: (index: number) => void;
  } = $props();

  const launchTemplates = [
    {
      label: 'Node.js Server',
      apply: () => {
        if (!launchForm.script_path.trim()) launchForm.script_path = 'dist/server.js';
        launchForm.exec_mode = 'fork';
        launchForm.instances = 1;
        launchForm.args = '';
        launchForm.max_memory_restart = '512M';
        inferLaunchHints(false, false);
      },
    },
    {
      label: 'npm run start',
      apply: () => {
        launchForm.script_path = 'npm';
        launchForm.args = 'run start';
        launchForm.exec_mode = 'fork';
        launchForm.instances = 1;
      },
    },
    {
      label: 'Clustered API',
      apply: () => {
        if (!launchForm.script_path.trim()) launchForm.script_path = 'dist/main.js';
        launchForm.exec_mode = 'cluster';
        launchForm.instances = 2;
        launchForm.args = '';
        launchForm.max_memory_restart = '1G';
        inferLaunchHints(false, false);
      },
    },
  ];
</script>

{#if showLaunchModal}
  <div use:portal class="modal-backdrop" onclick={() => showLaunchModal = false} role="presentation">
    <div class="modal-card modal-wizard-card" onclick={(e) => e.stopPropagation()} onkeydown={(e) => e.stopPropagation()} role="dialog" tabindex="-1">
      <!-- Modal Header -->
      <div class="modal-header">
        <div class="modal-title-wrap">
          <Plus size={18} class="text-accent" />
          <h3>Launch Application</h3>
        </div>
        <button class="modal-close-btn" onclick={() => showLaunchModal = false}>×</button>
      </div>

      <!-- Stepper Progress Bar (Reusable Component) -->
      <Stepper
        bind:currentStep={launchStep}
        steps={[
          { label: 'Target & Script' },
          { label: 'Scaling & Limits' },
          { label: 'Environment & CLI' }
        ]}
        onchange={(s) => {
          if (s > 1 && !launchForm.script_path.trim()) {
            uiStore.showToast('Please specify a script path first', 'warning');
            launchStep = 1;
          }
        }}
      />

      <!-- Modal Body (Step Specific) -->
      <div class="modal-body wizard-body">
        {#if launchStep === 1}
          <!-- ─── STEP 1: TARGET & SCRIPT ────────────────────────────── -->
          <div class="step-pane">
            <div class="template-row" role="group" aria-label="Quick start templates">
              <span class="template-label">Quick template:</span>
              {#each launchTemplates as tpl}
                <Button variant="outline" size="xs" onclick={tpl.apply}>{tpl.label}</Button>
              {/each}
            </div>

            <div class="form-group">
              <label for="script-path-input" class="form-label">Script / Entrypoint Path <span class="text-rose">*</span></label>
              <div class="input-browse-wrap">
                <input
                  id="script-path-input"
                  type="text"
                  placeholder="/var/www/my-app/dist/main.js, ./server.js, or script.py"
                  bind:value={launchForm.script_path}
                  onblur={() => inferLaunchHints()}
                  class="form-input"
                />
                <Button variant="outline" onclick={browseScriptFile} title="Browse for executable script file">
                  <Folder size={14} class="text-accent" />
                  <span>Browse...</span>
                </Button>
              </div>

              <small class="form-help">
                Select the entry <strong>file</strong> (for example <code>dist/main.js</code>), not its folder.
              </small>

              {#if launchPathLooksLikeFolder}
                <div class="launch-warning">
                  <AlertTriangle size={13} class="flex-shrink-0" />
                  <span>
                    That looks like a folder or build directory. Pick the entry file inside it, such as
                    <code>dist/main.js</code>.
                  </span>
                </div>
              {:else if launchDuplicateError}
                <div class="launch-warning">
                  <AlertTriangle size={13} class="flex-shrink-0" />
                  <span>{launchDuplicateError}</span>
                </div>
              {/if}

              {#if detectedRuntime}
                <div class="runtime-badge-pill">
                  <span>Detected:</span>
                  <strong>{detectedRuntime.badge}</strong>
                  <span class="text-muted">({detectedRuntime.label})</span>
                </div>
              {:else}
                <small class="form-help">Supported: JavaScript (*.js, *.mjs, *.cjs), TypeScript (*.ts), Python (*.py), Shell (*.sh), or Ecosystem JSON.</small>
              {/if}
            </div>

            <div class="form-row">
              <!-- App Name -->
              <div class="form-group">
                <label for="app-name-input" class="form-label">Application Name</label>
                <input
                  id="app-name-input"
                  type="text"
                  placeholder="e.g. billing-backend"
                  bind:value={launchForm.name}
                  class="form-input"
                />
                <small class="form-help">Process name in PM2 table (auto-inferred from folder if empty)</small>
              </div>

              <!-- Working Directory with Browse Button -->
              <div class="form-group">
                <label for="app-cwd-input" class="form-label">Working Directory (CWD)</label>
                <div class="input-browse-wrap">
                  <input
                    id="app-cwd-input"
                    type="text"
                    placeholder="e.g. /var/www/my-app"
                    bind:value={launchForm.cwd}
                    class="form-input"
                  />
                  <Button variant="outline" onclick={browseWorkingDir} title="Browse for Working Directory">
                    <Folder size={14} />
                  </Button>
                </div>
                <small class="form-help">Root execution folder</small>
              </div>
            </div>

            <div class="step-info-card">
              <Sparkles size={16} class="text-accent flex-shrink-0" />
              <div class="text-xs text-secondary">
                Need to launch fast? Click <strong>Quick Launch</strong> to start immediately with standard defaults, or click <strong>Next</strong> to configure cluster instances, memory limits, and environment variables.
              </div>
            </div>
          </div>

        {:else if launchStep === 2}
          <!-- ─── STEP 2: SCALING & RESOURCES ────────────────────────── -->
          <div class="step-pane">
            <div class="form-group">
              <span class="form-label">Execution Mode</span>
              <div class="mode-card-grid">
                <button
                  type="button"
                  class="mode-card"
                  class:active={launchForm.exec_mode === 'fork'}
                  onclick={() => launchForm.exec_mode = 'fork'}
                >
                  <div class="mode-card-header">
                    <Zap size={16} class="text-amber" />
                    <strong>Fork Mode</strong>
                  </div>
                  <span class="mode-card-desc">Single-instance execution. Best for background workers, cron scripts, Python, or standard Node.js scripts.</span>
                </button>

                <button
                  type="button"
                  class="mode-card"
                  class:active={launchForm.exec_mode === 'cluster'}
                  onclick={() => launchForm.exec_mode = 'cluster'}
                >
                  <div class="mode-card-header">
                    <Layers size={16} class="text-accent" />
                    <strong>Cluster Mode</strong>
                  </div>
                  <span class="mode-card-desc">Multi-core load balancing with zero-downtime reloads. Best for HTTP APIs (NestJS, Express, etc.).</span>
                </button>
              </div>
            </div>

            {#if launchForm.exec_mode === 'cluster'}
              <div class="form-group" style="margin-top: 4px;">
                <label for="instances-input" class="form-label">CPU Instances (0 = All Cores / Max)</label>
                <div style="display: flex; align-items: center; gap: 10px;">
                  <input
                    id="instances-input"
                    type="number"
                    min="0"
                    max="64"
                    bind:value={launchForm.instances}
                    class="form-input font-mono"
                    style="width: 120px;"
                  />
                  <span class="text-xs text-muted">Set <code>0</code> or <code>max</code> to scale across all detected CPU cores automatically.</span>
                </div>
              </div>
            {/if}

            <div class="form-row" style="margin-top: 4px;">
              <div class="form-group">
                <label for="max-mem-input" class="form-label">Max Memory Restart Limit</label>
                <input
                  id="max-mem-input"
                  type="text"
                  placeholder="500M, 1G, 2G"
                  bind:value={launchForm.max_memory_restart}
                  class="form-input font-mono"
                />
                <div class="preset-pill-row">
                  {#each ['256M', '512M', '1G', '2G'] as mem}
                    <button
                      type="button"
                      class="preset-pill {launchForm.max_memory_restart === mem ? 'active' : ''}"
                      onclick={() => launchForm.max_memory_restart = mem}
                    >
                      {mem}
                    </button>
                  {/each}
                </div>
              </div>

              <div class="form-group">
                <span class="form-label">File Watch Mode</span>
                <label class="toggle-card-label">
                  <input type="checkbox" bind:checked={launchForm.watch} />
                  <div>
                    <strong>Watch Mode</strong>
                    <p class="text-xs text-muted" style="margin: 2px 0 0 0;">Auto-restart when files change in CWD</p>
                  </div>
                </label>
              </div>
            </div>
          </div>

        {:else if launchStep === 3}
          <!-- ─── STEP 3: ENVIRONMENT & CLI ──────────────────────────── -->
          <div class="step-pane">
            <div class="form-group">
              <label for="app-args-input" class="form-label">CLI Arguments (Passed to process)</label>
              <input
                id="app-args-input"
                type="text"
                placeholder="--port 8080 --verbose --env staging"
                bind:value={launchForm.args}
                class="form-input font-mono"
              />
            </div>

            <!-- Environment Variables Section with Presets & Bulk Import -->
            <div class="env-section">
              <div class="env-section-header">
                <div>
                  <span class="form-label" style="font-weight: 600;">Environment Variables</span>
                  <span class="text-muted" style="font-size: 11px; margin-left: 6px;">({launchForm.env_vars.length} configured)</span>
                </div>
                <div style="display: flex; gap: 6px;">
                  <Button variant="ghost" size="xs" onclick={() => showBulkEnvInput = !showBulkEnvInput}>
                    <FileText size={12} />
                    <span>{showBulkEnvInput ? 'Cancel Paste' : 'Paste .env'}</span>
                  </Button>
                  <Button variant="ghost" size="xs" onclick={addEnvRow}>+ Add Variable</Button>
                </div>
              </div>

              {#if showBulkEnvInput}
                <div class="bulk-env-box">
                  <textarea
                    bind:value={bulkEnvText}
                    placeholder="Paste .env contents here (e.g. PORT=3000&#10;NODE_ENV=production)"
                    class="form-textarea font-mono text-xs"
                    rows="4"
                  ></textarea>
                  <div style="display: flex; justify-content: flex-end; gap: 6px; margin-top: 6px;">
                    <Button variant="ghost" size="xs" onclick={() => showBulkEnvInput = false}>Close</Button>
                    <Button variant="primary" size="xs" onclick={parseAndApplyBulkEnv}>Import Variables</Button>
                  </div>
                </div>
              {/if}

              <!-- Quick Env Presets -->
              <div class="preset-pill-row">
                <span style="font-size: 10px; color: var(--color-text-muted); font-weight: 600;">Quick Presets:</span>
                <button type="button" class="preset-pill" onclick={() => addEnvPreset('NODE_ENV', 'production')}>+ NODE_ENV=production</button>
                <button type="button" class="preset-pill" onclick={() => addEnvPreset('PORT', '3000')}>+ PORT=3000</button>
                <button type="button" class="preset-pill" onclick={() => addEnvPreset('PORT', '8080')}>+ PORT=8080</button>
              </div>

              <div class="env-rows-scroll">
                {#each launchForm.env_vars as env, idx}
                  <div class="modal-env-row">
                    <input
                      type="text"
                      placeholder="KEY (e.g. PORT)"
                      bind:value={env.key}
                      class="form-input form-input-sm font-mono"
                    />
                    <input
                      type="text"
                      placeholder="VALUE (e.g. 3000)"
                      bind:value={env.value}
                      class="form-input form-input-sm font-mono"
                    />
                    <button class="btn-remove-row text-rose" onclick={() => removeEnvRow(idx)} title="Remove variable">×</button>
                  </div>
                {/each}
              </div>
            </div>

            <!-- Pre-flight PM2 Command Preview Box -->
            <div class="terminal-preview-box">
              <div class="terminal-header">
                <div style="display: flex; align-items: center; gap: 6px;">
                  <Terminal size={13} style="color: #38bdf8;" />
                  <span>Pre-flight Command Preview</span>
                </div>
                <button
                  type="button"
                  class="terminal-copy-btn"
                  onclick={() => copyToClipboard(livePm2Command, 'preview-cmd')}
                  title="Copy command to clipboard"
                >
                  {#if copiedCommand === 'preview-cmd'}
                    <Check size={12} style="color: #34d399;" />
                    <span style="color: #34d399;">Copied</span>
                  {:else}
                    <Copy size={12} />
                    <span>Copy</span>
                  {/if}
                </button>
              </div>
              <div class="terminal-code font-mono">
                <span class="terminal-prompt">$</span>
                <span class="terminal-cmd">{livePm2Command}</span>
              </div>
            </div>
          </div>
        {/if}
      </div>

      <!-- Modal Footer (Step-aware) -->
      <div class="modal-footer">
        {#if launchStep === 1}
          <Button variant="ghost" onclick={() => showLaunchModal = false}>Cancel</Button>
          <div style="display: flex; gap: 8px; margin-left: auto;">
            <Button
              variant="outline"
              onclick={launchProcess}
              disabled={!launchForm.script_path.trim() || launchPathLooksLikeFolder || !!launchDuplicateError}
              title="Launch immediately with standard defaults"
            >
              <Zap size={13} class="text-amber" />
              <span>Quick Launch</span>
            </Button>
            <Button
              variant="primary"
              onclick={() => {
                if (!launchForm.script_path.trim()) {
                  uiStore.showToast('Please specify a script path first', 'warning');
                  return;
                }
                if (launchPathLooksLikeFolder) {
                  uiStore.showToast(
                    'Select the entry file inside that folder, such as dist/main.js.',
                    'warning'
                  );
                  return;
                }
                if (launchDuplicateError) {
                  uiStore.showToast(launchDuplicateError, 'warning');
                  return;
                }
                inferLaunchHints();
                launchStep = 2;
              }}
            >
              <span>Next: Scaling &amp; Limits &rarr;</span>
            </Button>
          </div>
        {:else if launchStep === 2}
          <Button variant="outline" onclick={() => launchStep = 1}>&larr; Back</Button>
          <div style="display: flex; gap: 8px; margin-left: auto;">
            <Button
              variant="outline"
              onclick={launchProcess}
              title="Launch with settings configured so far"
            >
              <Zap size={13} class="text-amber" />
              <span>Launch Now</span>
            </Button>
            <Button variant="primary" onclick={() => launchStep = 3}>
              <span>Next: Environment &amp; CLI &rarr;</span>
            </Button>
          </div>
        {:else if launchStep === 3}
          <Button variant="outline" onclick={() => launchStep = 2}>&larr; Back</Button>
          <div style="display: flex; gap: 8px; margin-left: auto;">
            <Button variant="primary" onclick={launchProcess}>
              <Play size={13} />
              <span>Launch Application</span>
            </Button>
          </div>
        {/if}
      </div>
    </div>
  </div>
{/if}

<style>
  .template-row {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
    padding-bottom: 4px;
  }
  .template-label {
    font-size: 11px;
    font-weight: 600;
    color: var(--color-text-muted);
    margin-right: 2px;
  }
/* ═════════════════════════════════════════════════════════════════════════ */ /* MODALS & STEPPER WIZARD */ /* ═════════════════════════════════════════════════════════════════════════ */ .modal-backdrop {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.65);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 99990;
    padding: 20px;
  }.modal-card {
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
  }.modal-wizard-card {
    width: 704px;
    max-width: calc(100vw - 32px);
    height: 600px;
    max-height: 92vh;
  }.modal-header {
    padding: 14px 20px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    border-bottom: 1px solid var(--color-border-subtle);
  }.modal-title-wrap {
    display: flex;
    align-items: center;
    gap: 8px;
  }.modal-title-wrap h3 {
    font-size: 15px;
    font-weight: 600;
    margin: 0;
  }.modal-close-btn {
    background: transparent;
    border: none;
    font-size: 20px;
    color: var(--color-text-muted);
    cursor: pointer;
  }.modal-body {
    padding: 20px 22px;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }.wizard-body {
    flex: 1;
    min-height: 0;
    padding: 18px 20px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
  }.step-pane {
    display: flex;
    flex-direction: column;
    gap: 13px;
    flex: 1;
  }.step-info-card {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 14px;
    background: var(--color-bg-surface);
    border: 1px solid var(--color-border-subtle);
    border-radius: 8px;
    margin-top: auto;
  }/* Mode selection cards */ .mode-card-grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
  }.mode-card {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 12px 14px;
    border-radius: 10px;
    background: var(--color-bg-raised);
    border: 1.5px solid var(--color-border);
    cursor: pointer;
    text-align: left;
    transition: all 0.15s ease;
    font-family: inherit;
  }.mode-card:hover {
    background: var(--color-bg-hover);
    border-color: var(--color-border-hover);
  }.mode-card.active {
    background: var(--color-accent-muted);
    border-color: var(--color-accent);
    box-shadow: 0 0 12px rgba(0, 218, 243, 0.15);
  }.mode-card-header {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 13px;
    color: var(--color-text-primary);
  }.mode-card-desc {
    font-size: 11px;
    color: var(--color-text-secondary);
    line-height: 1.35;
  }.toggle-card-label {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 12px;
    background: var(--color-bg-raised);
    border: 1px solid var(--color-border);
    border-radius: 8px;
    cursor: pointer;
  }.toggle-card-label strong {
    font-size: 12px;
    color: var(--color-text-primary);
  }/* Pre-flight Terminal box */ .terminal-preview-box {
    background: #0b1320;
    border: 1px solid #1e293b;
    border-radius: 10px;
    padding: 10px 14px;
    display: flex;
    flex-direction: column;
    gap: 8px;
    margin-top: auto;
    box-shadow: 0 4px 16px rgba(0, 0, 0, 0.25);
  }.terminal-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    font-size: 10.5px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: #94a3b8;
  }.terminal-copy-btn {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    background: rgba(255, 255, 255, 0.06);
    border: 1px solid rgba(255, 255, 255, 0.12);
    border-radius: 4px;
    padding: 2px 7px;
    font-size: 10.5px;
    color: #cbd5e1;
    cursor: pointer;
    transition: all 0.15s ease;
    font-family: inherit;
  }.terminal-copy-btn:hover {
    background: rgba(255, 255, 255, 0.12);
    color: #ffffff;
    border-color: rgba(255, 255, 255, 0.25);
  }.terminal-code {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    font-size: 12px;
    line-height: 1.5;
    background: rgba(0, 0, 0, 0.35);
    padding: 8px 10px;
    border-radius: 6px;
    border: 1px solid rgba(255, 255, 255, 0.05);
    max-height: 80px;
    overflow-y: auto;
    overflow-x: hidden;
  }.terminal-prompt {
    color: #38bdf8;
    font-weight: 700;
    user-select: none;
    flex-shrink: 0;
  }.terminal-cmd {
    color: #f1f5f9;
    word-break: break-all;
    white-space: pre-wrap;
    font-weight: 500;
  }.runtime-badge-pill {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 3px 8px;
    border-radius: 4px;
    background: rgba(0, 218, 243, 0.08);
    border: 1px solid rgba(0, 218, 243, 0.25);
    color: var(--color-accent);
    font-size: 11px;
    font-weight: 500;
    margin-top: 4px;
    width: fit-content;
  }.bulk-env-box {
    background: var(--color-bg-surface);
    border: 1px solid var(--color-border);
    border-radius: 8px;
    padding: 8px;
    margin-bottom: 6px;
  }.form-textarea {
    width: 100%;
    background: var(--color-bg-base);
    border: 1px solid var(--color-border);
    border-radius: 6px;
    padding: 8px;
    color: var(--color-text-primary);
    outline: none;
    resize: vertical;
    box-sizing: border-box;
    font-family: inherit;
  }.env-rows-scroll {
    max-height: 120px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding-right: 2px;
  }.form-group {
    display: flex;
    flex-direction: column;
    gap: 5px;
  }.form-row {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
  }.form-label {
    font-size: 11.5px;
    font-weight: 600;
    color: var(--color-text-secondary);
  }.form-input {
    background: var(--color-bg-raised);
    border: 1px solid var(--color-border);
    border-radius: 6px;
    padding: 8px 10px;
    font-size: 12.5px;
    color: var(--color-text-primary);
    font-family: inherit;
    outline: none;
  }.form-input:focus {
    border-color: var(--color-accent);
  }.form-input-sm {
    padding: 5px 8px;
    font-size: 11.5px;
  }.form-help {
    font-size: 11px;
    color: var(--color-text-muted);
  }.launch-warning {
    display: flex;
    align-items: flex-start;
    gap: 6px;
    padding: 6px 8px;
    border: 1px solid rgba(245, 158, 11, 0.35);
    border-radius: 6px;
    background: rgba(245, 158, 11, 0.08);
    color: var(--color-warning);
    font-size: 11px;
    line-height: 1.45;
  }.launch-warning code {
    font-family: var(--font-mono);
    font-size: 10.5px;
  }.env-section {
    display: flex;
    flex-direction: column;
    gap: 8px;
    background: var(--color-bg-raised);
    padding: 10px;
    border-radius: 8px;
    border: 1px solid var(--color-border-subtle);
  }.env-section-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }.modal-env-row {
    display: grid;
    grid-template-columns: 1fr 1fr 24px;
    gap: 6px;
    align-items: center;
  }.input-browse-wrap {
    display: flex;
    gap: 8px;
    align-items: center;
  }.input-browse-wrap .form-input {
    flex: 1;
    min-width: 0;
  }.preset-pill-row {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
    margin-top: 5px;
  }.preset-pill {
    padding: 2px 8px;
    border-radius: 4px;
    font-size: 10.5px;
    font-weight: 500;
    background: var(--color-bg-surface);
    color: var(--color-text-secondary);
    border: 1px solid var(--color-border-subtle);
    cursor: pointer;
    transition: all 0.12s ease;
  }.preset-pill:hover {
    color: var(--color-accent);
    border-color: var(--color-accent);
    background: var(--color-bg-hover);
  }.preset-pill.active {
    background: var(--color-accent-muted);
    color: var(--color-accent);
    border-color: var(--color-accent);
    font-weight: 600;
  }.btn-remove-row {
    background: transparent;
    border: none;
    font-size: 16px;
    cursor: pointer;
  }.modal-footer {
    padding: 12px 20px;
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 10px;
    border-top: 1px solid var(--color-border-subtle);
    background: var(--color-bg-surface);
  }</style>
