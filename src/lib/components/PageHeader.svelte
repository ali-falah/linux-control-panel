<script lang="ts">
  import type { Snippet } from 'svelte';

  let {
    title,
    subtitle = '',
    description = '',
    children = undefined,
  }: {
    title: string;
    subtitle?: string;
    description?: string;
    children?: Snippet;
  } = $props();
</script>

<div class="header-wrapper">
  <div class="module-header">
    <div class="header-titles">
      <h1 class="module-title">{title}</h1>
      {#if subtitle || description}
        <div class="module-subtitle">{subtitle || description}</div>
      {/if}
    </div>
    <div class="header-actions">
      {#if children}
        {@render children()}
      {/if}
    </div>
  </div>
</div>

<style>
  .header-wrapper {
    display: flex;
    flex-direction: column;
    margin: -24px -24px calc(var(--page-header-gap) - var(--page-content-gap)) -24px;
    padding-top: 6px;
  }

  /* header-wrapper cancels the module page's 24px padding; restore it on the
     row so the title and actions line up with the content. The border still
     spans the full-bleed row. */
  .module-header {
    padding-left: 24px;
    padding-right: 24px;
  }

  .header-titles {
    min-width: 0;
  }

  .header-actions {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    flex-wrap: wrap;
    gap: 8px;
    margin-left: auto;
    /* may give way, but never below its own content width */
    flex-shrink: 1;
    min-width: 0;
  }
</style>
