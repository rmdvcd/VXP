<script lang="ts">
  import { createEventDispatcher } from 'svelte';
  export let loading = false;
  export let error = '';
  export let empty = false;
  export let title = 'Sin datos';
  export let message = '';
  const dispatch = createEventDispatcher();
</script>

{#if loading}
  <slot name="loading"><div class="vxp-stack" aria-busy="true"><span class="skeleton"></span><span class="skeleton"></span><span class="skeleton"></span></div></slot>
{:else if error}
  <div class="state-card vxp-card" role="alert"><h2>Error</h2><p>{error}</p><slot name="error"><button class="button button-primary" type="button" on:click={() => dispatch('retry')}>Reintentar</button></slot></div>
{:else if empty}
  <div class="empty-state"><h3>{title}</h3>{#if message}<p>{message}</p>{/if}<slot name="empty" /></div>
{:else}
  <slot />
{/if}
