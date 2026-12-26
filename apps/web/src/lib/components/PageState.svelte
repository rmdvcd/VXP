<script lang="ts">
  interface Props {
    loading?: boolean;
    error?: string;
    empty?: boolean;
    title?: string;
    message?: string;
    onRetry?: () => void | Promise<void>;
    children?: import('svelte').Snippet;
    loadingContent?: import('svelte').Snippet;
    errorContent?: import('svelte').Snippet;
    emptyContent?: import('svelte').Snippet;
  }

  let {
    loading = false,
    error = '',
    empty = false,
    title = 'Sin datos',
    message = '',
    onRetry,
    children,
    loadingContent,
    errorContent,
    emptyContent
  }: Props = $props();
</script>

{#if loading}
  {#if loadingContent}
    {@render loadingContent()}
  {:else}
    <div class="vxp-stack" aria-busy="true"><span class="skeleton"></span><span class="skeleton"></span><span class="skeleton"></span></div>
  {/if}
{:else if error}
  <div class="state-card vxp-card" role="alert">
    <h2>Error</h2><p>{error}</p>
    {#if errorContent}
      {@render errorContent()}
    {:else}
      <button class="button button-primary" type="button" onclick={() => void onRetry?.()}>Reintentar</button>
    {/if}
  </div>
{:else if empty}
  <div class="empty-state">
    <h3>{title}</h3>{#if message}<p>{message}</p>{/if}
    {#if emptyContent}{@render emptyContent()}{/if}
  </div>
{:else}
  {@render children?.()}
{/if}
