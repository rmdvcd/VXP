<script lang="ts">
  import Icon from './Icon.svelte';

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
    <Icon name="error" size={28} />
    <h2>Error</h2><p>{error}</p>
    {#if errorContent}
      {@render errorContent()}
    {:else}
      <button class="button button-primary" type="button" onclick={() => void onRetry?.()}><Icon name="sincronizar" size={16} />Reintentar</button>
    {/if}
  </div>
{:else if empty}
  <div class="empty-state">
    <Icon name="inventario" size={28} />
    <h3>{title}</h3>{#if message}<p>{message}</p>{/if}
    {#if emptyContent}{@render emptyContent()}{/if}
  </div>
{:else}
  {@render children?.()}
{/if}
