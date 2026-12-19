<script lang="ts">
  import { onMount } from 'svelte';
  import { errorMessage } from '$lib/format';
  import { setTheme, theme } from '$lib/theme';
  import { gatewayHealth, pendingOfflineCount, syncPendingOperations } from '$lib/api';
  import Icon from '$lib/components/Icon.svelte';

  let health = 'Comprobando…';
  let pending = 0;
  let syncing = false;
  let message = '';
  let error = '';

  function refreshPending(): void { pending = pendingOfflineCount(); }

  async function checkHealth(): Promise<void> {
    try {
      await gatewayHealth();
      health = 'Gateway del móvil primario operativo';
    } catch {
      health = 'Sin conexión; las operaciones compatibles se conservarán offline';
    }
  }

  async function synchronize(): Promise<void> {
    syncing = true;
    error = '';
    message = '';
    try {
      const result = await syncPendingOperations();
      refreshPending();
      if (result.error) throw result.error;
      message = result.synced ? `${result.synced} operación(es) sincronizada(s).` : 'No hay operaciones pendientes.';
      await checkHealth();
    } catch (cause) {
      error = errorMessage(cause);
    } finally {
      syncing = false;
    }
  }

  onMount(() => {
    void checkHealth();
    refreshPending();
    const online = () => { void synchronize(); };
    window.addEventListener('online', online);
    return () => window.removeEventListener('online', online);
  });
</script>

<svelte:head><title>Ajustes · VXP</title></svelte:head>

<div class="page-header"><div><p class="eyebrow">Configuración</p><h1>Ajustes y sincronización</h1><p>Personaliza la interfaz y revisa las operaciones locales. La administración de conexiones está en Desktop.</p></div></div>
{#if error}<p class="form-error" role="alert">{error}</p>{/if}
{#if message}<p class="form-success" role="status">{message}</p>{/if}

<div class="vxp-stack">
  <section class="vxp-card">
    <div class="section-header"><div><p class="eyebrow">Apariencia</p><h2>Tema de la interfaz</h2></div></div>
    <div class="row">
      <button class="button { $theme === 'light' ? 'button-primary' : 'button-secondary' }" type="button" on:click={() => setTheme('light')}><Icon name="sun" size={18} />Clara</button>
      <button class="button { $theme === 'dark' ? 'button-primary' : 'button-secondary' }" type="button" on:click={() => setTheme('dark')}><Icon name="moon" size={18} />Oscura</button>
      <span class="badge badge-success" style="margin-left:auto">{health}</span>
    </div>
  </section>

  <section class="vxp-card">
    <div class="section-header"><div><p class="eyebrow">Sin conexión</p><h2>Operaciones pendientes</h2></div><span class="badge badge-primary">{pending}</span></div>
    <p class="small">Las ventas y los cambios de productos compatibles se guardan en este navegador y se envían al recuperar la conexión con el móvil primario.</p>
    <button class="button button-secondary" type="button" on:click={synchronize} disabled={syncing}>{syncing ? 'Sincronizando…' : 'Sincronizar ahora'}</button>
    <p class="field-hint">Si aparece un conflicto de revisión, la cola se detiene y no se sobrescribe el cambio del servidor.</p>
  </section>
</div>
