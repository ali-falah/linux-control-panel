<script lang="ts">
  import { onMount } from 'svelte';
  import Button from '../../components/ui/Button.svelte';
  import Badge from '../../components/ui/Badge.svelte';
  import EmptyState from '../../components/ui/EmptyState.svelte';
  import TabGroup from '../../components/ui/TabGroup.svelte';
  import SearchBar from '../../components/ui/SearchBar.svelte';
  import Toggle from '../../components/ui/Toggle.svelte';
  import KpiCard from '../../components/ui/KpiCard.svelte';

  import { invoke } from '@tauri-apps/api/core';
  import { open } from '@tauri-apps/plugin-dialog';
  import {
    Clock, Plus, Trash2, RefreshCw, ShieldAlert, FolderOpen,
    Copy, Check, Timer, CalendarClock, Info, Lock, User, PlayCircle
  } from '@lucide/svelte';
  import { uiStore } from '../../stores/ui.svelte.ts';
  import { statusStore } from '../../stores/status.svelte.ts';
  import PageHeader from '../../components/PageHeader.svelte';
  import SideDrawer from '../../components/SideDrawer.svelte';
  import {
    scheduleError, nextRun, humanizeSchedule,
    relativeLabel, relativePast, absoluteLabel, epochLabel
  } from '../../utils/cronSchedule.ts';

  let { addJob, adding, browseFile, canSave, cronState, loading = $bindable(), newCommand = $bindable(), newSchedule = $bindable(), previewHuman, previewNext, scheduleValid, setPreset, showAdd = $bindable() }: any = $props();
</script>

<SideDrawer bind:isOpen={showAdd} title="New scheduled task" width="520px">
  <div class="drawer-form">
    <div class="target-note">
      <User size={15} />
      <div>
        <strong>Added to {cronState.user ? `${cronState.user}'s` : 'your'} crontab</strong>
        <span>The command runs with your permissions. System cron files stay read-only.</span>
      </div>
    </div>

    <div class="field">
      <label class="field-label" for="cron-schedule">Schedule</label>
      <input
        id="cron-schedule"
        class="input mono-input"
        bind:value={newSchedule}
        spellcheck="false"
        autocomplete="off"
        aria-invalid={!scheduleValid}
      />
      <div class="schedule-preview" class:invalid={!scheduleValid}>
        <CalendarClock size={14} />
        <div class="preview-text">
          <strong>{scheduleValid ? previewHuman : 'Invalid schedule'}</strong>
          <span>
            {scheduleValid
              ? previewNext
              : scheduleError(newSchedule)}
          </span>
        </div>
      </div>
      <div class="preset-grid">
        {#each [
          { label: 'Every minute', value: '* * * * *' },
          { label: 'Every 5 min', value: '*/5 * * * *' },
          { label: 'Hourly', value: '0 * * * *' },
          { label: 'Daily 03:00', value: '0 3 * * *' },
          { label: 'Weekdays 09:00', value: '0 9 * * 1-5' },
          { label: 'At boot', value: '@reboot' }
        ] as preset}
          <button
            type="button"
            class="preset-btn"
            class:selected={newSchedule === preset.value}
            onclick={() => setPreset(preset.value)}
          >
            {preset.label}
          </button>
        {/each}
      </div>
    </div>

    <div class="field">
      <label class="field-label" for="cron-command">Command</label>
      <div class="value-group">
        <input
          id="cron-command"
          class="input mono-input"
          bind:value={newCommand}
          placeholder="/usr/local/bin/backup.sh"
          spellcheck="false"
          autocomplete="off"
          onkeydown={(event) => event.key === 'Enter' && addJob()}
        />
        <button type="button" class="group-btn" onclick={browseFile} title="Browse for a script">
          <FolderOpen size={14} />
        </button>
      </div>
      <span class="field-hint">Use an absolute path — cron starts jobs with a minimal PATH.</span>
    </div>

    <div class="line-preview">
      <span>Crontab line</span>
      <code>{newSchedule.trim() || '* * * * *'} {newCommand.trim() || '…'}</code>
    </div>

    <div class="drawer-actions">
      <Button variant="ghost" onclick={() => (showAdd = false)}>Cancel</Button>
      <Button variant="primary" onclick={addJob} disabled={!canSave || adding} loading={adding}>
        <Plus size={14} /> Add job
      </Button>
    </div>
  </div>
</SideDrawer>

<style>

.drawer-form {
    display: flex;
    flex-direction: column;
    gap: 18px;
  }
.target-note {
    display: flex;
    align-items: flex-start;
    gap: 9px;
    padding: 10px 12px;
    border-radius: 8px;
    background: var(--color-accent-muted);
    color: var(--color-accent);
  }
.target-note strong {
    display: block;
    font-size: 12px;
    color: var(--color-text-primary);
  }
.target-note span {
    display: block;
    margin-top: 2px;
    font-size: 11px;
    line-height: 1.4;
    color: var(--color-text-secondary);
  }
.field {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
.field-label {
    font-size: 11.5px;
    font-weight: 700;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--color-text-secondary);
  }
.mono-input {
    font-family: var(--font-mono);
    font-size: 12.5px;
  }
.field-hint {
    font-size: 10.5px;
    color: var(--color-text-muted);
  }
.schedule-preview {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    padding: 8px 10px;
    border-radius: 8px;
    background: var(--color-accent-muted);
    color: var(--color-accent);
  }
.preview-text {
    display: flex;
    flex-direction: column;
    gap: 1px;
    min-width: 0;
  }
.preview-text strong {
    font-size: 12px;
    color: var(--color-text-primary);
  }
.preview-text span {
    font-size: 10.5px;
    color: var(--color-text-secondary);
  }
.schedule-preview.invalid {
    background: var(--color-error-muted);
    color: var(--color-error);
  }
.schedule-preview.invalid .preview-text strong {
    color: var(--color-error);
  }
.preset-grid {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 6px;
  }
.preset-btn {
    width: 100%;
  }
.preset-btn {
    padding: 4px 9px;
    border-radius: 999px;
    border: 1px solid transparent;
    background: color-mix(in srgb, var(--color-text-muted) 8%, transparent);
    color: var(--color-text-secondary);
    font-size: 10.5px;
    font-weight: 600;
    font-family: var(--font-sans);
    cursor: pointer;
    transition: background 0.14s ease, color 0.14s ease;
  }
.preset-btn:hover {
    background: var(--color-bg-hover);
    color: var(--color-text-primary);
  }
.preset-btn.selected {
    background: var(--color-accent-muted);
    color: var(--color-accent);
  }
.value-group {
    display: flex;
    align-items: stretch;
  }
.value-group .input {
    border-top-right-radius: 0;
    border-bottom-right-radius: 0;
    min-width: 0;
    flex: 1;
  }
.group-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 36px;
    flex-shrink: 0;
    background: var(--color-bg-input);
    border: 1px solid var(--color-border);
    border-left: none;
    border-radius: 0 6px 6px 0;
    color: var(--color-text-muted);
    cursor: pointer;
    transition: background 0.15s ease, color 0.15s ease;
  }
.group-btn:hover {
    color: var(--color-accent);
    background: var(--color-accent-muted);
  }
.line-preview {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 9px 11px;
    border-radius: 8px;
    background: var(--color-bg-input);
    border: 1px solid var(--color-border-subtle);
  }
.line-preview span {
    font-size: 9.5px;
    font-weight: 700;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--color-text-muted);
  }
.line-preview code {
    font-family: var(--font-mono);
    font-size: 11.5px;
    color: var(--color-text-secondary);
    overflow-wrap: anywhere;
  }
.drawer-actions {
    display: flex;
    gap: 10px;
    justify-content: flex-end;
    margin-top: 2px;
  }
</style>
