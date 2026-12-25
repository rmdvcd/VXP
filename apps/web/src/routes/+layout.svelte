<script lang="ts">
  import { onMount } from 'svelte';
  import { goto } from '$app/navigation';
  import { page } from '$app/stores';
  import AppShell from '$lib/components/AppShell.svelte';
  import { restoreSession, sessionReady, user } from '$lib/session';
  import { getSettings, syncPendingOperations } from '$lib/api';
  import { configureFormatting } from '$lib/format';
  import { canAccessPath } from '$lib/authz';
  import '../app.css';

  let mounted = false;
  $: isStandalone = $page.url.pathname.startsWith('/promo') || $page.url.pathname === '/acceso';
  $: allowed = canAccessPath($page.url.pathname, $user?.role);
  $: if (mounted && $sessionReady && !isStandalone && !$user) {
    void goto('/acceso', { replaceState: true });
  }

  onMount(() => {
    if (import.meta.env.PROD && 'serviceWorker' in navigator) {
      void navigator.serviceWorker.register('/sw.js').catch(() => undefined);
    }
    const synchronize = (refresh = false) => syncPendingOperations(refresh).catch(() => undefined);
    const online = () => { void synchronize(true); };
    const visibility = () => {
      if (document.visibilityState === 'visible' && navigator.onLine) void synchronize(true);
    };
    window.addEventListener('online', online);
    document.addEventListener('visibilitychange', visibility);
    const interval = window.setInterval(() => {
      if (navigator.onLine && document.visibilityState === 'visible') void synchronize(true);
    }, 30_000);
    void (async () => {
      await restoreSession();
      try { configureFormatting(await getSettings()); } catch { /* valores regionales locales */ }
      // Al abrir la PWA se solicita una instantánea completa, no solo la cola.
      await synchronize(true);
      mounted = true;
    })();
    return () => {
      window.removeEventListener('online', online);
      document.removeEventListener('visibilitychange', visibility);
      window.clearInterval(interval);
    };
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
{:else if !$user}
  <div class="app-loading" role="status"><span class="spinner"></span> Redirigiendo al acceso…</div>
{:else if !allowed}
  <div class="centered-state"><span class="state-icon">!</span><h1>Acceso restringido</h1><p>Tu rol no permite abrir esta sección. Contacta con un administrador.</p><a class="button button-primary" href="/">Volver al resumen</a></div>
{:else}
  <AppShell><slot /></AppShell>
{/if}
