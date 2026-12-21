<script lang="ts">
  import { FileCode, Folder } from '@lucide/svelte';
  import Button from '../../components/ui/Button.svelte';
  import { portal } from '../../actions/portal.ts';
  import Select from '../../components/ui/Select.svelte';

  let {
    showNewEcosystemModal = $bindable(false),
    newEcosystemPath = $bindable(''),
    newEcosystemTemplate = $bindable('express'),
    browseEcosystemDestination,
    createNewEcosystemFile,
  }: {
    showNewEcosystemModal?: boolean;
    newEcosystemPath?: string;
    newEcosystemTemplate?: 'express' | 'nest' | 'next' | 'microservice';
    browseEcosystemDestination: () => void | Promise<void>;
    createNewEcosystemFile: () => void | Promise<void>;
  } = $props();
</script>

{#if showNewEcosystemModal}
  <div use:portal class="modal-backdrop" onclick={() => showNewEcosystemModal = false} role="presentation">
    <div class="modal-card" onclick={(e) => e.stopPropagation()} onkeydown={(e) => e.stopPropagation()} role="dialog" tabindex="-1">
      <div class="modal-header">
        <div class="modal-title-wrap">
          <FileCode size={18} class="text-accent" />
          <h3>Create Ecosystem Configuration</h3>
        </div>
        <button class="modal-close-btn" onclick={() => showNewEcosystemModal = false}>×</button>
      </div>

      <div class="modal-body">
        <div class="form-group">
          <label for="eco-path-input" class="form-label">Destination File Path *</label>
          <div class="input-browse-wrap">
            <input
              id="eco-path-input"
              type="text"
              placeholder="/var/www/my-project/ecosystem.config.js"
              bind:value={newEcosystemPath}
              class="form-input"
            />
            <Button variant="outline" onclick={browseEcosystemDestination} title="Browse destination directory">
              <Folder size={14} class="text-accent" />
              <span>Browse...</span>
            </Button>
          </div>
          <small class="form-help">Absolute path where ecosystem.config.js will be created.</small>
        </div>

        <div class="form-group">
          <label for="template-select" class="form-label">Preset Architecture Template</label>
          <Select id="template-select" bind:value={newEcosystemTemplate}>
            <option value="express">Express.js API Server (Cluster Mode)</option>
            <option value="nest">NestJS Microservice (Production Cluster)</option>
            <option value="next">Next.js SSR Application</option>
            <option value="microservice">Background Worker Script (Fork Mode)</option>
          </Select>
        </div>
      </div>

      <div class="modal-footer">
        <Button variant="outline" onclick={() => showNewEcosystemModal = false}>Cancel</Button>
        <Button variant="primary" onclick={createNewEcosystemFile}>
          <FileCode size={13} />
          <span>Create Configuration</span>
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
  .input-browse-wrap {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .input-browse-wrap .form-input {
    flex: 1;
    min-width: 0;
  }
  .form-help {
    display: block;
    margin-top: 5px;
    font-size: 10.5px;
    color: var(--color-text-muted);
  }
  .form-group {
    display: flex;
    flex-direction: column;
    margin-bottom: 14px;
  }
</style>
