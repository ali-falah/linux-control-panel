<script lang="ts">
  import { AlertTriangle, FileCode, Play, Plus, Save } from '@lucide/svelte';
  import Button from '../../components/ui/Button.svelte';
  import CodeEditor from '../../components/CodeEditor.svelte';
  import type { Pm2EcosystemFile } from './types';

  let {
    ecosystemFiles,
    selectedEcosystemFile,
    showNewEcosystemModal = $bindable(false),
    selectEcosystemFile,
    isEcosystemDirty,
    openSaveEcosystemModal,
    ecosystemValidating,
    startEcosystemFile,
    ecosystemOnly = $bindable(''),
    ecosystemEnv = $bindable(''),
    ecosystemValidationError = $bindable(''),
    ecosystemContent = $bindable(''),
  }: {
    ecosystemFiles: Pm2EcosystemFile[];
    selectedEcosystemFile: Pm2EcosystemFile | null;
    showNewEcosystemModal?: boolean;
    selectEcosystemFile: (file: Pm2EcosystemFile) => void;
    isEcosystemDirty: boolean;
    openSaveEcosystemModal: () => void;
    ecosystemValidating: boolean;
    startEcosystemFile: () => void | Promise<void>;
    ecosystemOnly?: string;
    ecosystemEnv?: string;
    ecosystemValidationError?: string;
    ecosystemContent?: string;
  } = $props();
</script>

        <div class="ecosystem-layout">
          <!-- Sidebar -->
          <div class="ecosystem-sidebar">
            <div class="ecosystem-sidebar-header">
              <h3>Discovered Files</h3>
              <Button
                variant="primary"
                size="sm"
                onclick={() => showNewEcosystemModal = true}
              >
                <Plus size={13} />
                <span>New</span>
              </Button>
            </div>

            {#if ecosystemFiles.length === 0}
              <div class="sidebar-empty">
                <FileCode size={24} class="text-muted" />
                <p>No ecosystem.config.js found in user directory or /var/www</p>
                <Button variant="outline" size="sm" onclick={() => showNewEcosystemModal = true}>
                  Create Config File
                </Button>
              </div>
            {:else}
              <div class="files-list">
                {#each ecosystemFiles as f}
                  <button
                    class="file-item-btn"
                    class:active={selectedEcosystemFile?.path === f.path}
                    onclick={() => selectEcosystemFile(f)}
                  >
                    <FileCode size={16} class="file-icon text-accent" />
                    <div class="file-info">
                      <span class="file-name">{f.name}</span>
                      <span class="file-path-sub">{f.path}</span>
                    </div>
                  </button>
                {/each}
              </div>
            {/if}
          </div>

          <!-- Code Editor Panel -->
          <div class="ecosystem-editor-panel">
            {#if selectedEcosystemFile}
              <div class="editor-toolbar">
                <div class="editor-title-row">
                  <span class="editor-file-title font-mono">{selectedEcosystemFile.path}</span>
                  {#if isEcosystemDirty}
                    <span class="dirty-badge">Unsaved changes</span>
                  {/if}
                </div>

                <div class="editor-actions">
                  <Button
                    variant="outline"
                    size="sm"
                    onclick={openSaveEcosystemModal}
                    disabled={!isEcosystemDirty || ecosystemValidating}
                  >
                    <Save size={13} />
                    <span>{ecosystemValidating ? 'Checking…' : 'Save'}</span>
                  </Button>

                  <Button
                    variant="primary"
                    size="sm"
                    onclick={startEcosystemFile}
                    title="Launch apps configured in this ecosystem file"
                  >
                    <Play size={13} />
                    <span>Start from Config</span>
                  </Button>
                </div>
              </div>

              <div class="ecosystem-start-options">
                <label class="eco-option-field">
                  <span>Only apps</span>
                  <input
                    class="form-input form-input-sm"
                    bind:value={ecosystemOnly}
                    list="ecosystem-app-names"
                    placeholder="api,worker"
                    title="Comma-separated app names; leave empty to start every app in the config"
                  />
                </label>
                <label class="eco-option-field">
                  <span>Environment</span>
                  <input
                    class="form-input form-input-sm"
                    bind:value={ecosystemEnv}
                    placeholder="e.g. production"
                  />
                </label>
                <span class="eco-option-hint">
                  Optional <code>--only</code> and <code>--env</code> flags for <code>pm2 start</code>
                </span>
                <datalist id="ecosystem-app-names">
                  {#each selectedEcosystemFile.app_names as appName}
                    <option value={appName}></option>
                  {/each}
                </datalist>
              </div>

              {#if ecosystemValidationError}
                <div class="ecosystem-validation-error" role="alert">
                  <AlertTriangle size={13} class="flex-shrink-0" />
                  <pre>{ecosystemValidationError}</pre>
                  <button
                    type="button"
                    class="eco-error-close"
                    onclick={() => ecosystemValidationError = ''}
                    aria-label="Dismiss validation error"
                  >
                    ×
                  </button>
                </div>
              {/if}

              <div class="code-editor-wrap">
                <CodeEditor
                  value={ecosystemContent}
                  language="javascript"
                  height="100%"
                  onchange={(newVal) => { ecosystemContent = newVal; ecosystemValidationError = ''; }}
                />
              </div>
            {:else}
              <div class="editor-empty">
                <FileCode size={36} class="text-muted" />
                <h3>Select an ecosystem file to view and edit</h3>
                <p>You can configure cluster instances, environment variables, and watch settings.</p>
              </div>
            {/if}
          </div>
        </div>


<style>
  .file-item-btn :global(.file-icon) { flex-shrink: 0; color: var(--color-accent); }
  .form-input {
    background: var(--color-bg-raised);
    border: 1px solid var(--color-border);
    border-radius: 6px;
    padding: 8px 10px;
    font-size: 12.5px;
    color: var(--color-text-primary);
    font-family: inherit;
    outline: none;
  }
  .form-input:focus {
    border-color: var(--color-accent);
  }
  .form-input-sm {
    padding: 5px 8px;
    font-size: 11.5px;
  }
/* ═════════════════════════════════════════════════════════════════════════ */ /* VIEW 2: ECOSYSTEM CONFIG STUDIO */ /* ═════════════════════════════════════════════════════════════════════════ */ .ecosystem-layout {
    display: flex;
    gap: 14px;
    flex: 1;
    min-height: 0;
    overflow: hidden;
  }.ecosystem-sidebar {
    width: 280px;
    flex-shrink: 0;
    background: var(--color-bg-card);
    border: 1px solid var(--color-border);
    border-radius: 12px;
    padding: 14px;
    display: flex;
    flex-direction: column;
    gap: 12px;
    overflow: hidden;
  }.ecosystem-sidebar-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }.ecosystem-sidebar-header h3 {
    font-size: 13px;
    font-weight: 600;
    margin: 0;
  }.files-list {
    display: flex;
    flex-direction: column;
    gap: 6px;
    overflow-y: auto;
    flex: 1;
  }.file-item-btn {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 10px;
    border-radius: 8px;
    background: var(--color-bg-raised);
    border: 1px solid var(--color-border-subtle);
    color: var(--color-text-primary);
    cursor: pointer;
    text-align: left;
    transition: all 0.15s ease;
    font-family: inherit;
  }.file-item-btn:hover {
    background: var(--color-bg-hover);
    border-color: var(--color-border);
  }.file-item-btn.active {
    background: var(--color-accent-muted);
    border-color: var(--color-accent);
  }.file-info {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }.file-name {
    font-size: 12px;
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }.file-path-sub {
    font-size: 10px;
    color: var(--color-text-muted);
    font-family: var(--font-mono, monospace);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }.ecosystem-editor-panel {
    flex: 1;
    min-width: 0;
    background: var(--color-bg-card);
    border: 1px solid var(--color-border);
    border-radius: 12px;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }.editor-toolbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 10px 16px;
    border-bottom: 1px solid var(--color-border-subtle);
    background: var(--color-bg-surface);
  }.editor-title-row {
    display: flex;
    align-items: center;
    gap: 8px;
  }.editor-file-title {
    font-size: 12px;
    font-weight: 600;
  }.dirty-badge {
    font-size: 10px;
    font-weight: 600;
    background: rgba(234, 179, 8, 0.15);
    color: #eab308;
    border: 1px solid rgba(234, 179, 8, 0.3);
    padding: 1px 6px;
    border-radius: 4px;
  }.editor-actions {
    display: flex;
    align-items: center;
    gap: 8px;
  }.ecosystem-start-options {
    display: flex;
    align-items: flex-end;
    gap: 10px;
    flex-wrap: wrap;
    padding: 8px 16px;
    border-bottom: 1px solid var(--color-border-subtle);
    background: var(--color-bg-card);
  }.eco-option-field {
    display: flex;
    flex-direction: column;
    gap: 3px;
    font-size: 10px;
    font-weight: 600;
    color: var(--color-text-muted);
  }.eco-option-field .form-input {
    width: 170px;
    margin: 0;
  }.eco-option-hint {
    font-size: 10.5px;
    color: var(--color-text-muted);
    padding-bottom: 5px;
  }.eco-option-hint code {
    font-family: var(--font-mono);
    font-size: 10px;
    color: var(--color-accent);
  }.ecosystem-validation-error {
    display: flex;
    align-items: flex-start;
    gap: 7px;
    margin: 8px 16px 0;
    padding: 7px 9px;
    border: 1px solid rgba(244, 63, 94, 0.35);
    border-radius: 7px;
    background: rgba(244, 63, 94, 0.08);
    color: var(--color-error);
    font-size: 11px;
  }.ecosystem-validation-error pre {
    flex: 1;
    min-width: 0;
    margin: 0;
    max-height: 130px;
    overflow: auto;
    white-space: pre-wrap;
    word-break: break-word;
    font-family: var(--font-mono);
    font-size: 10.5px;
    line-height: 1.45;
  }.eco-error-close {
    flex-shrink: 0;
    border: none;
    background: transparent;
    color: inherit;
    font-size: 16px;
    line-height: 1;
    cursor: pointer;
    padding: 0 2px;
  }.code-editor-wrap {
    flex: 1;
    min-height: 0;
    overflow: hidden;
  }.editor-empty, .sidebar-empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    height: 100%;
    min-height: 200px;
    gap: 8px;
    text-align: center;
    color: var(--color-text-muted);
    padding: 20px;
  }.editor-empty h3 {
    font-size: 14px;
    color: var(--color-text-primary);
    margin: 0;
  }.editor-empty p, .sidebar-empty p {
    font-size: 12px;
    max-width: 320px;
    margin: 0;
  }</style>
