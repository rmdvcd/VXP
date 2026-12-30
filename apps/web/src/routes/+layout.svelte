<script lang="ts">
  import { onMount } from 'svelte';
  import { goto } from '$app/navigation';
  import { page } from '$app/state';
  import AppShell from '#lib/components/AppShell.svelte';
  import { restoreSession, sessionReady, user } from '#lib/session.ts';
  import { getSettings, syncPendingOperations } from '#lib/api.ts';
  import { configureFormatting } from '#lib/format.ts';
  import { canAccessPath, canReadCommercial, hasAnyPermission } from '#lib/authz.ts';
  import { appMode, resolveAppMode, setAppMode } from '#lib/appMode.ts';
  import { initTheme } from '#lib/theme.ts';
  import '../app.css';
  interface Props {
    children?: import('svelte').Snippet;
  }

  let { children }: Props = $props();

  let mounted = $state(false);
  let isStandalone = $derived(page.url.pathname === '/acceso');
  let mode = $derived(resolveAppMode(page.url.search, $appMode));
  let allowed = $derived(canAccessPath(page.url.pathname, $user, mode === 'desktop'));
  $effect(() => {
    if (mode !== $appMode) setAppMode(mode);
  });
  $effect(() => {
    if (mounted && $sessionReady && !isStandalone && !$user) {
      void goto('/acceso', { replaceState: true });
    }
  });

  onMount(() => {
    initTheme();
    if (import.meta.env.PROD && 'serviceWorker' in navigator) {
      void navigator.serviceWorker.register('/sw.js').catch(() => undefined);
    }
    const synchronize = (refresh = false) => {
      if (!canReadCommercial($user)) return Promise.resolve();
      return syncPendingOperations(refresh).catch(() => undefined);
    };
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
      if (hasAnyPermission($user)) {
        try { configureFormatting(await getSettings()); } catch { /* valores regionales locales */ }
      }
      // Al abrir la PWA se solicita una instantánea completa solo si el
      // usuario puede leer datos comerciales; Administración no lo hace.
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
  <title>{mode === 'desktop' ? 'VXP Desktop · Gestión' : 'VXP · Ventas e inventario'}</title>
  <meta name="color-scheme" content="light dark" />
</svelte:head>

{#if !mounted && !isStandalone}
  <div class="app-loading" role="status"><span class="spinner"></span> Cargando VXP…</div>
{:else if isStandalone}
  {@render children?.()}
{:else if !$sessionReady}
  <div class="app-loading" role="status"><span class="spinner"></span> Preparando tu sesión…</div>
{:else if !$user}
  <div class="app-loading" role="status"><span class="spinner"></span> Redirigiendo al acceso…</div>
{:else if !allowed}
  <div class="centered-state"><h1>Acceso restringido</h1><p>Permisos insuficientes para este módulo.</p><a class="button button-primary" href="/">Panel</a></div>
{:else}
  <AppShell mode={mode}>{@render children?.()}</AppShell>
{/if}
