<script lang="ts">
  import { onMount } from 'svelte';
  import {
    createBackup, downloadBackup, getSystemHealth, listAuditEvents, restoreBackup
  } from '#lib/api.ts';
  import { hasCapability } from '#lib/authz.ts';
  import { errorMessage, formatDate } from '#lib/format.ts';
  import { user } from '#lib/session.ts';
  import type { AuditEvent, SystemHealth } from '#lib/types.ts';
  import Feedback from '#lib/components/Feedback.svelte';
  import PageHeader from '#lib/components/PageHeader.svelte';

  let health = $state<SystemHealth | null>(null);
  let events = $state<AuditEvent[]>([]);
  let loading = $state(true);
  let saving = $state(false);
  let error = $state('');
  let success = $state('');
  let backupFile: File | null = $state(null);

  let canHealth = $derived(hasCapability($user, 'system_health_read'));
  let canAudit = $derived(hasCapability($user, 'audit_read'));
  let canCreateBackup = $derived(hasCapability($user, 'backup_create'));
  let canRestoreBackup = $derived(hasCapability($user, 'backup_restore'));

  async function load(): Promise<void> {
    loading = true;
    error = '';
    const requests: Promise<unknown>[] = [];
    if (canHealth) requests.push(getSystemHealth().then((value) => { health = value; }));
    if (canAudit) requests.push(listAuditEvents().then((value) => { events = value; }));
    const results = await Promise.allSettled(requests);
    const failure = results.find((result) => result.status === 'rejected');
    if (failure?.status === 'rejected') error = errorMessage(failure.reason);
    loading = false;
  }

  async function createCopy(): Promise<void> {
    if (!canCreateBackup) return;
    saving = true;
    error = '';
    try {
      const blob = await createBackup();
      const url = URL.createObjectURL(blob);
      const anchor = document.createElement('a');
      anchor.href = url;
      anchor.download = 'vxp-backup.json';
      document.body.appendChild(anchor);
      anchor.click();
      anchor.remove();
      window.setTimeout(() => URL.revokeObjectURL(url), 1000);
      success = 'Copia creada y descargada.';
    } catch (cause) { error = errorMessage(cause); }
    finally { saving = false; }
  }

  async function downloadCopy(): Promise<void> {
    if (!canRestoreBackup) return;
    saving = true;
    error = '';
    try { await downloadBackup(); success = 'Copia descargada.'; }
    catch (cause) { error = errorMessage(cause); }
    finally { saving = false; }
  }

  async function restoreCopy(): Promise<void> {
    if (!canRestoreBackup || !backupFile) { error = 'Selecciona una copia JSON.'; return; }
    if (!window.confirm('¿Restablecer los datos con esta copia? Se invalidarán las sesiones de otros usuarios si la copia incluye usuarios.')) return;
    saving = true;
    error = '';
    try {
      const input = JSON.parse(await backupFile.text());
      await restoreBackup(input);
      backupFile = null;
      success = 'Copia restablecida correctamente.';
      await load();
    } catch (cause) { error = errorMessage(cause); }
    finally { saving = false; }
  }

  onMount(() => { void load(); });
</script>

<svelte:head><title>Sistema · VXP</title></svelte:head>
<PageHeader title="Sistema y seguridad" />
<Feedback {error} {success} />

{#if canHealth}
  <section class="vxp-card">
    <div class="section-header"><h2>Salud del sistema</h2><button class="button button-ghost button-small" type="button" onclick={load}>Actualizar</button></div>
    {#if loading}<p>Cargando…</p>{:else if health}<dl class="health-grid">
      <div><dt>Estado</dt><dd>{health.status} / {health.database}</dd></div>
      <div><dt>Usuarios activos</dt><dd>{health.active_users}</dd></div>
      <div><dt>Sucursales activas</dt><dd>{health.active_branches}</dd></div>
      <div><dt>Registros operativos</dt><dd>{health.business_records}</dd></div>
    </dl><p class="small muted">Actualizado: {formatDate(health.time)}</p>{/if}
  </section>
{/if}

{#if canCreateBackup || canRestoreBackup}
  <section class="vxp-card">
    <div class="section-header"><h2>Copias de seguridad</h2></div>
    <div class="row">
      {#if canCreateBackup}<button class="button button-primary" type="button" disabled={saving} onclick={createCopy}>Crear y descargar copia</button>{/if}
      {#if canRestoreBackup}<button class="button button-secondary" type="button" disabled={saving} onclick={downloadCopy}>Descargar copia actual</button>{/if}
    </div>
    {#if canRestoreBackup}
      <div class="field"><label for="backup-file">Restablecer desde JSON</label><input id="backup-file" type="file" accept="application/json,.json" onchange={(event) => { backupFile = event.currentTarget.files?.[0] || null; }} /></div>
      <button class="button button-danger" type="button" disabled={saving || !backupFile} onclick={restoreCopy}>Restablecer datos</button>
    {/if}
  </section>
{/if}

{#if canAudit}
  <section class="vxp-card">
    <div class="section-header"><h2>Auditoría, seguridad e impresiones</h2><a href="/operaciones?modulo=impresiones">Impresiones</a></div>
    {#if loading}<p>Cargando…</p>{:else if events.length === 0}<p class="empty-state">No hay eventos de auditoría.</p>
    {:else}<div class="table-wrap"><table><thead><tr><th>Fecha</th><th>Actor</th><th>Acción</th><th>Entidad</th></tr></thead><tbody>
      {#each events as event (event.id)}<tr><td data-label="Fecha">{formatDate(event.created_at)}</td><td data-label="Actor">{event.actor_id}</td><td data-label="Acción">{event.action}</td><td data-label="Entidad">{event.entity_type}:{event.entity_id}</td></tr>{/each}
    </tbody></table></div>{/if}
  </section>
{/if}

<style>
  section { margin-top: 1rem; }
  .health-grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(10rem, 1fr)); gap: 1rem; }
  .health-grid dt { color: var(--muted); font-size: .85rem; }
  .health-grid dd { margin: .25rem 0 0; font-weight: 600; }
</style>
