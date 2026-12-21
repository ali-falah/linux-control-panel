<script lang="ts">
  import { Clock, Terminal, Trash2 } from '@lucide/svelte';
  import SideDrawer from '../../components/SideDrawer.svelte';
  import Button from '../../components/ui/Button.svelte';
  import { formatActivityTime } from './pm2Format';
  import type { Pm2Activity } from './types';

  let {
    showActivityDrawer = $bindable(false),
    activityLog,
    clearActivity,
    openActivityProcess,
  }: {
    showActivityDrawer?: boolean;
    activityLog: Pm2Activity[];
    clearActivity: () => void;
    openActivityProcess: (event: Pm2Activity) => void;
  } = $props();
</script>

<SideDrawer bind:isOpen={showActivityDrawer} title="PM2 Activity" width="520px">
  <div class="activity-drawer">
    <div class="activity-head">
      <div>
        <strong>Recent activity</strong>
        <span>Actions and incidents, newest first (last 50).</span>
      </div>
      <Button variant="outline" size="xs" onclick={clearActivity} disabled={activityLog.length === 0}>
        <Trash2 size={12} /> Clear
      </Button>
    </div>

    {#if activityLog.length === 0}
      <div class="activity-empty">
        <Clock size={28} />
        <p>No activity recorded yet.</p>
      </div>
    {:else}
      <div class="activity-list">
        {#each activityLog as event (event.id)}
          <div class="activity-row tone-{event.tone}">
            <span class="activity-dot"></span>
            <div class="activity-body">
              <div class="activity-title">{event.title}</div>
              {#if event.detail}
                <div class="activity-detail">{event.detail}</div>
              {/if}
              <div class="activity-time">{formatActivityTime(event.time)}</div>
            </div>
            {#if event.pmId != null}
              <Button
                variant="outline"
                size="xs"
                onclick={() => openActivityProcess(event)}
                title="Open logs for this process"
              >
                <Terminal size={12} />
                <span>Open logs</span>
              </Button>
            {/if}
          </div>
        {/each}
      </div>
    {/if}
  </div>
</SideDrawer>

<style>
/* Activity drawer */ .activity-drawer {
    display: flex;
    flex-direction: column;
    gap: 12px;
    min-height: 0;
  }.activity-head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 10px;
  }.activity-head > div {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }.activity-head strong {
    font-size: 12px;
    color: var(--color-text-primary);
  }.activity-head span {
    font-size: 10.5px;
    color: var(--color-text-muted);
  }.activity-empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 8px;
    padding: 40px 16px;
    color: var(--color-text-muted);
    font-size: 11px;
  }.activity-list {
    display: flex;
    flex-direction: column;
    overflow-y: auto;
    border: 1px solid var(--color-border-subtle);
    border-radius: 8px;
  }.activity-row {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    padding: 8px 10px;
    border-bottom: 1px solid var(--color-border-subtle);
  }.activity-row:last-child {
    border-bottom: none;
  }.activity-dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--color-text-muted);
    margin-top: 4px;
    flex-shrink: 0;
  }.activity-row.tone-success .activity-dot {
    background: var(--color-success);
  }.activity-row.tone-warning .activity-dot {
    background: var(--color-warning);
  }.activity-row.tone-error .activity-dot {
    background: var(--color-error);
  }.activity-body {
    display: flex;
    flex-direction: column;
    gap: 1px;
    min-width: 0;
    flex: 1;
  }.activity-title {
    font-size: 11.5px;
    font-weight: 600;
    color: var(--color-text-primary);
  }.activity-detail {
    font-size: 10.5px;
    color: var(--color-text-secondary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }.activity-time {
    font-family: var(--font-mono);
    font-size: 9.5px;
    color: var(--color-text-muted);
  }</style>
