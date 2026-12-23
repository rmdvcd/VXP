<script lang="ts">
  import { createEventDispatcher } from 'svelte';
  export let loading = false;
  export let error = '';
  export let empty = false;
  export let title = 'No hay datos para mostrar';
  export let message = '';
  const dispatch = createEventDispatcher();
</script>

{#if loading}
  <slot name="loading"><div class="vxp-stack" aria-busy="true"><span class="skeleton"></span><span class="skeleton"></span><span class="skeleton"></span></div></slot>
{:else if error}
  <div class="state-card vxp-card" role="alert"><span class="state-icon">!</span><h2>No pudimos cargar la información</h2><p>{error}</p><slot name="error"><button class="button button-primary" type="button" on:click={() => dispatch('retry')}>Reintentar</button></slot></div>
{:else if empty}
  <div class="empty-state"><span class="state-icon">○</span><h3>{title}</h3><p>{message}</p><slot name="empty" /></div>
{:else}
  <slot />
{/if}
