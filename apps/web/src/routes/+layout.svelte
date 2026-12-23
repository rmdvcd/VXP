<script lang="ts">
  import { onMount } from 'svelte';
  import { page } from '$app/stores';
  import AppShell from '$lib/components/AppShell.svelte';
  import { restoreSession, sessionReady } from '$lib/session';
  import { syncPendingOperations } from '$lib/api';
  import '../app.css';

  let mounted = false;
  $: isStandalone = $page.url.pathname.startsWith('/promo') || $page.url.pathname === '/acceso';

  onMount(() => {
    if (import.meta.env.PROD && 'serviceWorker' in navigator) {
      void navigator.serviceWorker.register('/sw.js').catch(() => undefined);
    }
    const synchronize = () => { void syncPendingOperations().catch(() => undefined); };
    window.addEventListener('online', synchronize);
    void (async () => {
      await restoreSession();
      synchronize();
      mounted = true;
    })();
    return () => window.removeEventListener('online', synchronize);
  });
</script>

<svelte:head>
  <title>VXP · Ventas e inventario</title>
  <meta name="color-scheme" content="light dark" />
</svelte:head>

{#if !mounted && !isStandalone}
  <div class="app-loading" role="status"><span class="spinner"></span> Cargando VXP…</div>
{:else if isStandalone}
  <slot />
{:else if !$sessionReady}
  <div class="app-loading" role="status"><span class="spinner"></span> Preparando tu sesión…</div>
{:else}
  <AppShell><slot /></AppShell>
{/if}
