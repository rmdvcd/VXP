<script lang="ts">
  import { onMount } from 'svelte';
  import { downloadBackup, gatewayHealth, getSettings, listAuditEvents, pendingOfflineCount, refreshAuthoritativeCache, restoreBackup, syncPendingOperations, updateSettings } from '$lib/api';
  import { canManageSettings, canManageUsers } from '$lib/authz';
  import { configureFormatting, errorMessage, formatDate } from '$lib/format';
  import { clearOfflineData, pendingOperations } from '$lib/offline';
  import { setTheme, theme } from '$lib/theme';
  import { user } from '$lib/session';
  import type { AuditEvent, Backup, Settings } from '$lib/types';
  import Feedback from '$lib/components/Feedback.svelte';
  import Icon from '$lib/components/Icon.svelte';
  import PageHeader from '$lib/components/PageHeader.svelte';

  let health = 'Comprobando…';
  let pending = 0;
  let syncing = false;
  let message = '';
  let error = '';
  let settings: Settings = { currency: 'USD', locale: 'es-ES', time_zone: 'UTC', utc_offset_minutes: 0 };
  let settingsAvailable = true;
  let savingSettings = false;
  let audit: AuditEvent[] = [];
  $: isAdmin = canManageSettings($user?.role) && canManageUsers($user?.role);
  $: queue = pendingOperations();

  function refreshPending(): void { pending = pendingOfflineCount(); }

  async function checkHealth(): Promise<void> {
    try { await gatewayHealth(); health = 'Servidor operativo'; }
    catch { health = 'Sin conexión; las operaciones compatibles se conservarán offline'; }
  }

  async function loadSettings(): Promise<void> {
    try {
      settings = await getSettings();
      configureFormatting(settings);
      settingsAvailable = true;
    } catch (cause) {
      settingsAvailable = false;
      if (cause instanceof Error && 'status' in cause && cause.status !== 404) error = errorMessage(cause);
    }
  }

  async function loadAudit(): Promise<void> {
    if (!isAdmin) return;
    try { audit = await listAuditEvents(); } catch (cause) { error = errorMessage(cause); }
  }

  async function synchronize(): Promise<void> {
    syncing = true;
    error = '';
    message = '';
    try {
      const result = await syncPendingOperations(true);
      refreshPending();
      if (result.error) throw result.error;
      message = result.synced ? `${result.synced} operación(es) sincronizada(s). Caché refrescada.` : 'No hay operaciones pendientes.';
      await checkHealth();
    } catch (cause) {
      error = `${errorMessage(cause)} La cola se conserva; revisa el servidor antes de reintentar.`;
    } finally { syncing = false; }
  }

  async function refresh(): Promise<void> {
    error = '';
    try { await refreshAuthoritativeCache(); message = 'Caché actualizada con el servidor.'; await loadSettings(); }
    catch (cause) { error = errorMessage(cause); }
  }

  async function saveRegional(): Promise<void> {
    if (!isAdmin) return;
    savingSettings = true;
    error = '';
    message = '';
    try {
      settings = await updateSettings({ ...settings, utc_offset_minutes: Number(settings.utc_offset_minutes) });
      configureFormatting(settings);
      message = 'Configuración regional guardada.';
    } catch (cause) { error = errorMessage(cause); }
    finally { savingSettings = false; }
  }

  async function backup(): Promise<void> {
    error = '';
    try { await downloadBackup(); message = 'Respaldo JSON descargado.'; }
    catch (cause) { error = errorMessage(cause); }
  }

  async function restoreFile(event: Event): Promise<void> {
    const input = event.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    if (!file) return;
    error = '';
    try {
      const backup = JSON.parse(await file.text()) as Backup;
      if (backup.format_version !== 1) throw new Error('La versión del respaldo no es compatible.');
      if (!window.confirm('La restauración sustituirá los datos comerciales actuales. ¿Continuar?')) { input.value = ''; return; }
      await restoreBackup(backup);
      message = 'Respaldo restaurado.';
      await refreshAuthoritativeCache();
      await loadSettings();
      await loadAudit();
    } catch (cause) { error = errorMessage(cause); }
    finally { input.value = ''; }
  }

  function clearLocal(): void {
    if (!window.confirm('¿Borrar caché y operaciones offline pendientes? Esta acción no cierra la sesión.')) return;
    clearOfflineData();
    refreshPending();
    message = 'Datos locales borrados.';
  }

  onMount(() => {
    void checkHealth();
    void loadSettings();
    void loadAudit();
    refreshPending();
    const online = () => { void synchronize(); };
    window.addEventListener('online', online);
    return () => window.removeEventListener('online', online);
  });
</script>

<svelte:head><title>Ajustes · VXP</title></svelte:head>

<PageHeader eyebrow="Configuración" title="Ajustes y sincronización" description="Personaliza la interfaz, revisa la cola local y administra el respaldo de SQLite." />
<Feedback {error} success={message} />

<div class="vxp-stack">
  <section class="vxp-card">
    <div class="section-header"><div><p class="eyebrow">Apariencia</p><h2>Tema de la interfaz</h2></div><span class="badge badge-primary">{health}</span></div>
    <div class="row"><button class="button {$theme === 'light' ? 'button-primary' : 'button-secondary'}" type="button" on:click={() => setTheme('light')}><Icon name="sun" size={18} />Clara</button><button class="button {$theme === 'dark' ? 'button-primary' : 'button-secondary'}" type="button" on:click={() => setTheme('dark')}><Icon name="moon" size={18} />Oscura</button></div>
  </section>

  <section class="vxp-card">
    <div class="section-header"><div><p class="eyebrow">Regional</p><h2>Moneda, idioma y zona horaria</h2></div>{#if !settingsAvailable}<span class="badge badge-warning">No disponible en este servidor</span>{/if}</div>
    {#if settingsAvailable}<form class="form-grid" on:submit|preventDefault={saveRegional}>
      <div class="field"><label for="settings-currency">Moneda ISO</label><input id="settings-currency" bind:value={settings.currency} maxlength="3" required disabled={!isAdmin} /></div>
      <div class="field"><label for="settings-locale">Locale</label><input id="settings-locale" bind:value={settings.locale} required disabled={!isAdmin} /></div>
      <div class="field"><label for="settings-timezone">Zona horaria</label><input id="settings-timezone" bind:value={settings.time_zone} required disabled={!isAdmin} /></div>
      <div class="field"><label for="settings-offset">Offset UTC (minutos)</label><input id="settings-offset" type="number" min="-840" max="840" bind:value={settings.utc_offset_minutes} required disabled={!isAdmin} /></div>
      {#if isAdmin}<div class="field-full"><button class="button button-primary" type="submit" disabled={savingSettings}>{savingSettings ? 'Guardando…' : 'Guardar configuración'}</button></div>{:else}<p class="field-hint field-full">Solo un administrador puede modificar la configuración regional.</p>{/if}
    </form>{:else}<p class="small">Este servidor no ofrece ajustes regionales persistentes; se conservan los valores locales.</p>{/if}
  </section>

  <section class="vxp-card">
    <div class="section-header"><div><p class="eyebrow">Sin conexión</p><h2>Operaciones pendientes</h2></div><span class="badge badge-primary">{pending}</span></div>
    <p class="small">Las ventas y cambios de productos compatibles se guardan en este navegador y se envían al recuperar la conexión.</p>
    <div class="row"><button class="button button-secondary" type="button" on:click={synchronize} disabled={syncing}>{syncing ? 'Sincronizando…' : 'Sincronizar ahora'}</button><button class="button button-ghost" type="button" on:click={refresh}>Refrescar caché</button><button class="button button-danger" type="button" on:click={clearLocal} disabled={syncing}>Borrar datos locales</button></div>
    {#if queue.length}<ul class="small">{#each queue as operation (operation.id)}<li>{operation.method} {operation.path}</li>{/each}</ul>{/if}
    <p class="field-hint">Un conflicto de revisión detiene la cola. No se sobrescribe el cambio del servidor.</p>
  </section>

  {#if isAdmin}
    <section class="vxp-card"><div class="section-header"><div><p class="eyebrow">Respaldo</p><h2>JSON versionado</h2></div></div><div class="row"><button class="button button-secondary" type="button" on:click={backup}><Icon name="download" size={18} />Descargar respaldo</button><label class="button button-secondary" for="restore-file">Restaurar archivo<input id="restore-file" class="sr-only" type="file" accept="application/json" on:change={restoreFile} /></label></div><p class="field-hint">La restauración es transaccional y requiere confirmación.</p></section>
    <section class="vxp-card"><div class="section-header"><div><p class="eyebrow">Trazabilidad</p><h2>Auditoría reciente</h2></div><span class="badge badge-primary">{audit.length}</span></div>{#if audit.length}<div class="table-wrap"><table><thead><tr><th>Fecha</th><th>Acción</th><th>Entidad</th></tr></thead><tbody>{#each audit as event (event.id)}<tr><td data-label="Fecha">{formatDate(event.created_at)}</td><td data-label="Acción">{event.action}</td><td data-label="Entidad">{event.entity_type} · {event.entity_id}</td></tr>{/each}</tbody></table></div>{:else}<p class="small">Aún no hay eventos de las funciones extendidas.</p>{/if}</section>
  {/if}
</div>
