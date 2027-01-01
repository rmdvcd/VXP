<script lang="ts">
  import { onMount } from 'svelte';
  import { preventDefault } from 'svelte/legacy';
  import { goto } from '$app/navigation';
  import { page } from '$app/state';
  import {
    addFiadoMovement, closeBusinessRecord, convertBusinessMoney, createBusinessRecord,
    deleteBusinessRecord, listBusinessRecords, printBusinessRecord, reopenBusinessRecord,
    restoreBusinessRecord, updateBusinessRecord
  } from '#lib/api.ts';
  import {
    canAccessBusinessModule, canPurgeBusinessModule, canWriteBusinessModule, hasCapability, roleLabel
  } from '#lib/authz.ts';
  import { errorMessage, formatMoney } from '#lib/format.ts';
  import { onBranchChange } from '#lib/branchEvents.ts';
  import { user } from '#lib/session.ts';
  import type { BusinessData, BusinessModule, BusinessRecord } from '#lib/types.ts';
  import Feedback from '#lib/components/Feedback.svelte';
  import PageHeader from '#lib/components/PageHeader.svelte';

  type FieldType = 'text' | 'number' | 'date' | 'select' | 'textarea' | 'checkbox' | 'json';
  interface Field {
    key: string;
    label: string;
    type: FieldType;
    required?: boolean;
    options?: string[];
    hint?: string;
  }

  const modules: { id: BusinessModule; label: string; description: string }[] = [
    { id: 'cuadre', label: 'Cuadre', description: 'Apertura, conteo, cierre y reapertura.' },
    { id: 'contabilidad', label: 'Contabilidad', description: 'Asientos balanceados NCIF/NIIF.' },
    { id: 'monedas', label: 'Tasas', description: 'Monedas y conversión exacta.' },
    { id: 'precios', label: 'Precios', description: 'Historial de precios por producto.' },
    { id: 'fichas-costo', label: 'Costo e IPV', description: 'Componentes, mano de obra e IPV.' },
    { id: 'fiados', label: 'Fiados', description: 'Límites, saldos, cargos y pagos.' },
    { id: 'licencia', label: 'Licencia', description: 'Generación, estado y eliminación.' },
    { id: 'impresiones', label: 'Impresiones', description: 'Documentos y vista de impresión.' }
  ];

  const fields: Record<BusinessModule, Field[]> = {
    cuadre: [
      { key: 'day', label: 'Día', type: 'date', required: true },
      { key: 'opening_cents', label: 'Apertura (centavos)', type: 'number', required: true },
      { key: 'expected_cents', label: 'Esperado (centavos)', type: 'number', required: true },
      { key: 'counted_cents', label: 'Contado (centavos)', type: 'number', required: true },
      { key: 'status', label: 'Estado', type: 'select', options: ['open', 'closed'] }
    ],
    contabilidad: [
      { key: 'date', label: 'Fecha', type: 'date', required: true },
      { key: 'description', label: 'Descripción', type: 'text', required: true },
      { key: 'standard', label: 'Normativa', type: 'select', options: ['NCIF', 'NIIF'], required: true },
      { key: 'entries', label: 'Asientos (JSON)', type: 'json', required: true, hint: 'Array de account, debit_cents y credit_cents; débitos y créditos deben balancear.' }
    ],
    monedas: [
      { key: 'base', label: 'Moneda base', type: 'text', required: true, hint: 'ISO de tres letras, por ejemplo USD.' },
      { key: 'quote', label: 'Moneda cotizada', type: 'text', required: true },
      { key: 'rate_millionths', label: 'Tasa en millonésimas', type: 'number', required: true, hint: '1.25 = 1_250_000.' }
    ],
    precios: [
      { key: 'product_id', label: 'Producto (ID)', type: 'text', required: true },
      { key: 'price_cents', label: 'Precio (centavos)', type: 'number', required: true },
      { key: 'valid_from', label: 'Válido desde', type: 'date', required: true },
      { key: 'valid_to', label: 'Válido hasta', type: 'date' }
    ],
    'fichas-costo': [
      { key: 'product_id', label: 'Producto (ID)', type: 'text', required: true },
      { key: 'components', label: 'Componentes (JSON)', type: 'json', hint: 'Array con name, quantity_milesimas y cost_unit_cents.' },
      { key: 'labor_cents', label: 'Mano de obra', type: 'number' },
      { key: 'other_cents', label: 'Otros costos', type: 'number' },
      { key: 'ipv_cents', label: 'IPV (centavos)', type: 'number' }
    ],
    fiados: [
      { key: 'customer_id', label: 'Cliente (ID)', type: 'text', required: true },
      { key: 'credit_limit_cents', label: 'Límite de crédito', type: 'number', required: true },
      { key: 'balance_cents', label: 'Saldo actual', type: 'number', required: true }
    ],
    licencia: [
      { key: 'device_id', label: 'Dispositivo', type: 'text', required: true },
      { key: 'perpetual', label: 'Licencia perpetua', type: 'checkbox' },
      { key: 'days', label: 'Días de vigencia', type: 'number' },
      { key: 'expires_at', label: 'Vence', type: 'date' },
      { key: 'status', label: 'Estado', type: 'select', options: ['active', 'revoked', 'expired'] }
    ],
    impresiones: [
      { key: 'document_type', label: 'Tipo de documento', type: 'text', required: true },
      { key: 'document_id', label: 'Identificador', type: 'text', required: true },
      { key: 'content', label: 'Contenido', type: 'textarea', required: true },
      { key: 'status', label: 'Estado', type: 'select', options: ['queued', 'printed', 'failed'] }
    ]
  };

  const visibleModules = $derived(modules.filter((module) => canAccessBusinessModule($user, module.id)));
  let selected = $state<BusinessModule>('cuadre');
  let mounted = $state(false);
  let records = $state<BusinessRecord[]>([]);
  let loading = $state(true);
  let saving = $state(false);
  let error = $state('');
  let success = $state('');
  let includeDeleted = $state(false);
  let showForm = $state(false);
  let editing: BusinessRecord | null = $state(null);
  let formValues: Record<string, string> = $state({});

  let canWrite = $derived(canWriteBusinessModule($user, selected));
  let canPurge = $derived(canPurgeBusinessModule($user, selected));
  let canReopen = $derived(hasCapability($user, 'cash_reopen'));
  let currentModule = $derived(modules.find((module) => module.id === selected));

  function today(): string { return new Date().toISOString().slice(0, 10); }

  function defaultData(module: BusinessModule): BusinessData {
    const base: BusinessData = {};
    switch (module) {
      case 'cuadre': return { day: today(), opening_cents: 0, expected_cents: 0, counted_cents: 0, status: 'open', ...base };
      case 'contabilidad': return {
        date: today(), description: '', standard: 'NCIF', entries: [
          { account: '1000', debit_cents: 100, credit_cents: 0 },
          { account: '4000', debit_cents: 0, credit_cents: 100 }
        ]
      };
      case 'monedas': return { base: 'USD', quote: 'EUR', rate_millionths: 1_000_000 };
      case 'precios': return { product_id: '', price_cents: 0, valid_from: today(), valid_to: null };
      case 'fichas-costo': return { product_id: '', components: [], labor_cents: 0, other_cents: 0, ipv_cents: 0 };
      case 'fiados': return { customer_id: '', credit_limit_cents: 0, balance_cents: 0, movements: [] };
      case 'licencia': return { device_id: '', perpetual: false, days: 30, status: 'active' };
      case 'impresiones': return { document_type: 'Documento', document_id: '', content: '', status: 'queued' };
    }
  }

  function draftFromData(data: BusinessData): Record<string, string> {
    const draft: Record<string, string> = {};
    for (const field of fields[selected]) {
      const value = data[field.key];
      if (value === null || value === undefined) draft[field.key] = '';
      else if (field.type === 'json') draft[field.key] = JSON.stringify(value, null, 2);
      else if (field.type === 'checkbox') draft[field.key] = value === true ? 'true' : 'false';
      else draft[field.key] = String(value);
    }
    return draft;
  }

  function selectModule(module: BusinessModule): void {
    if (!canAccessBusinessModule($user, module)) return;
    selected = module;
    editing = null;
    showForm = false;
    includeDeleted = false;
    error = '';
    success = '';
    formValues = draftFromData(defaultData(module));
    // Shallow routing mantiene el estado de SvelteKit y crea una entrada real
    // para que los botones atrás/adelante restauren también el módulo.
    void goto(`/operaciones?modulo=${module}`, { shallow: true, state: {} });
    void load();
  }

  function syncModuleFromUrl(): void {
    // En shallow routing page.url conserva la ruta anterior; el destino real
    // está en page.shallow.url. También este valor cambia al volver/avanzar.
    const url = page.shallow?.url ?? page.url;
    const requested = url.searchParams.get('modulo') as BusinessModule | null;
    const next = requested && modules.some((module) => module.id === requested && canAccessBusinessModule($user, requested))
      ? requested
      : visibleModules[0]?.id;
    if (!next || next === selected) return;
    selected = next;
    editing = null;
    showForm = false;
    includeDeleted = false;
    error = '';
    success = '';
    formValues = draftFromData(defaultData(next));
    void load();
  }

  async function load(): Promise<void> {
    if (!canAccessBusinessModule($user, selected)) { loading = false; records = []; return; }
    loading = true;
    error = '';
    try { records = await listBusinessRecords(selected, includeDeleted); }
    catch (cause) { error = errorMessage(cause); }
    finally { loading = false; }
  }

  function openCreate(): void {
    if (!canWrite) return;
    editing = null;
    formValues = draftFromData(defaultData(selected));
    showForm = true;
    error = '';
    success = '';
  }

  function openEdit(record: BusinessRecord): void {
    if (!canWrite || record.deleted_at) return;
    editing = record;
    formValues = draftFromData(record.data);
    showForm = true;
    error = '';
    success = '';
  }

  function readFormData(): BusinessData {
    const data: BusinessData = editing ? { ...editing.data } : {};
    for (const field of fields[selected]) {
      const raw = (formValues[field.key] || '').trim();
      if (!raw) {
        if (field.required) throw new Error(`${field.label} es obligatorio.`);
        continue;
      }
      if (field.type === 'number') {
        const value = Number(raw);
        if (!Number.isSafeInteger(value)) throw new Error(`${field.label} debe ser un entero.`);
        data[field.key] = value;
      } else if (field.type === 'checkbox') {
        data[field.key] = raw === 'true';
      } else if (field.type === 'json') {
        try {
          const value: unknown = JSON.parse(raw);
          if (field.key === 'entries' || field.key === 'components') {
            if (!Array.isArray(value)) throw new Error('debe ser un array');
          }
          data[field.key] = value;
        } catch (cause) {
          throw new Error(`${field.label}: ${cause instanceof Error ? cause.message : 'JSON no válido'}`);
        }
      } else {
        data[field.key] = raw;
      }
    }
    if (selected === 'licencia' && data.perpetual === true) delete data.days;
    return data;
  }

  async function submit(): Promise<void> {
    if (!canWrite) return;
    saving = true;
    error = '';
    success = '';
    try {
      const data = readFormData();
      if (editing) await updateBusinessRecord(selected, editing.id, data, editing.revision);
      else await createBusinessRecord(selected, data);
      showForm = false;
      editing = null;
      success = 'Registro guardado y validado por el servidor.';
      await load();
    } catch (cause) { error = errorMessage(cause); }
    finally { saving = false; }
  }

  async function remove(record: BusinessRecord, permanent: boolean): Promise<void> {
    if (!canWrite && !permanent) return;
    if (permanent && !canPurge) return;
    const message = permanent
      ? '¿Eliminar definitivamente este registro? Esta acción no se puede deshacer.'
      : '¿Enviar este registro a la papelera?';
    if (!window.confirm(message)) return;
    saving = true;
    error = '';
    try {
      await deleteBusinessRecord(selected, record.id, record.revision, permanent);
      success = permanent ? 'Registro eliminado definitivamente.' : 'Registro enviado a la papelera.';
      await load();
    } catch (cause) { error = errorMessage(cause); }
    finally { saving = false; }
  }

  async function restore(record: BusinessRecord): Promise<void> {
    if (!canWrite) return;
    saving = true;
    error = '';
    try {
      await restoreBusinessRecord(selected, record.id, record.revision);
      success = 'Registro restablecido.';
      await load();
    } catch (cause) { error = errorMessage(cause); }
    finally { saving = false; }
  }

  async function cashAction(record: BusinessRecord, reopen: boolean): Promise<void> {
    if (!canWrite && !reopen) return;
    if (reopen && !canReopen) return;
    if (!window.confirm(reopen ? '¿Reabrir este día cerrado?' : '¿Cerrar este cuadre?')) return;
    saving = true;
    error = '';
    try {
      if (reopen) await reopenBusinessRecord(selected, record.id, record.revision);
      else await closeBusinessRecord(selected, record.id, record.revision);
      success = reopen ? 'Cuadre reabierto.' : 'Cuadre cerrado.';
      await load();
    } catch (cause) { error = errorMessage(cause); }
    finally { saving = false; }
  }

  async function fiadoMovement(record: BusinessRecord): Promise<void> {
    if (!canWrite) return;
    const kind = window.prompt('Tipo de movimiento: charge (cargo) o payment (pago)', 'payment');
    if (kind !== 'charge' && kind !== 'payment') return;
    const amount = Number(window.prompt('Importe en centavos', '0'));
    const reason = window.prompt('Motivo', '');
    if (!Number.isSafeInteger(amount) || amount <= 0 || !reason?.trim()) {
      error = 'Indica un importe positivo y un motivo.';
      return;
    }
    saving = true;
    error = '';
    try {
      await addFiadoMovement(record.id, { kind, amount_cents: amount, reason: reason.trim(), expected_revision: record.revision });
      success = 'Movimiento de fiado registrado; el saldo fue recalculado.';
      await load();
    } catch (cause) { error = errorMessage(cause); }
    finally { saving = false; }
  }

  async function convert(record: BusinessRecord): Promise<void> {
    if (!canWrite) return;
    const amount = Number(window.prompt('Importe en centavos de la moneda base', '0'));
    if (!Number.isSafeInteger(amount)) { error = 'Importe no válido.'; return; }
    saving = true;
    error = '';
    try {
      const result = await convertBusinessMoney(record.id, amount);
      success = `Conversión: ${formatMoney(result.converted_cents)} (tasa ${result.rate_millionths}).`;
    } catch (cause) { error = errorMessage(cause); }
    finally { saving = false; }
  }

  async function print(record: BusinessRecord): Promise<void> {
    if (!canAccessBusinessModule($user, 'impresiones')) return;
    saving = true;
    error = '';
    try {
      const blob = await printBusinessRecord(record.id);
      const url = URL.createObjectURL(blob);
      window.open(url, '_blank', 'noopener');
      window.setTimeout(() => URL.revokeObjectURL(url), 60_000);
    } catch (cause) { error = errorMessage(cause); }
    finally { saving = false; }
  }

  function value(record: BusinessRecord, key: string): string {
    const raw = record.data[key];
    return raw === null || raw === undefined ? '—' : String(raw);
  }

  function summary(record: BusinessRecord): string {
    switch (record.module) {
      case 'cuadre': return `${value(record, 'day')} · diferencia ${formatMoney(Number(record.data.difference_cents || 0))}`;
      case 'contabilidad': return `${value(record, 'date')} · ${value(record, 'standard')} · ${Array.isArray(record.data.entries) ? record.data.entries.length : 0} líneas`;
      case 'monedas': return `${value(record, 'base')} / ${value(record, 'quote')} · ${value(record, 'rate_millionths')}`;
      case 'precios': return `${value(record, 'product_id')} · ${formatMoney(Number(record.data.price_cents || 0))}`;
      case 'fichas-costo': return `${value(record, 'product_id')} · costo ${formatMoney(Number(record.data.total_cents || 0))}`;
      case 'fiados': return `${value(record, 'customer_id')} · saldo ${formatMoney(Number(record.data.balance_cents || 0))}`;
      case 'licencia': return `${value(record, 'device_id')} · ${value(record, 'status')}`;
      case 'impresiones': return `${value(record, 'document_type')} · ${value(record, 'status')}`;
    }
  }

  $effect(() => {
    const url = page.shallow?.url ?? page.url;
    if (mounted && url.pathname === '/operaciones') syncModuleFromUrl();
  });

  onMount(() => {
    mounted = true;
    const url = page.shallow?.url ?? page.url;
    const requested = url.searchParams.get('modulo') as BusinessModule | null;
    if (requested && modules.some((module) => module.id === requested && canAccessBusinessModule($user, requested))) {
      selected = requested;
    } else if (visibleModules.length) selected = visibleModules[0].id;
    formValues = draftFromData(defaultData(selected));
    void load();
    const stopBranchChange = onBranchChange(() => { void load(); });
    return () => {
      mounted = false;
      stopBranchChange();
    };
  });
</script>

<svelte:head><title>Operaciones · VXP</title></svelte:head>
<PageHeader title="Operaciones">
  {#if canWrite}<button class="button button-primary" type="button" onclick={openCreate}>Nuevo registro</button>{/if}
</PageHeader>

<Feedback {error} {success} />
<nav class="module-tabs" aria-label="Módulos operativos">
  {#each visibleModules as module (module.id)}
    <button type="button" class={selected === module.id ? 'active' : ''} onclick={() => selectModule(module.id)}>{module.label}</button>
  {/each}
</nav>
{#if currentModule}<p class="small muted">{currentModule.description} · Sesión: {roleLabel($user?.role || 'reader')}</p>{/if}

<section class="vxp-card records-card">
  <div class="section-header">
    <h2>{currentModule?.label || 'Registros'}</h2>
    <div class="row">
      {#if canWrite || canPurge}
        <label class="small"><input type="checkbox" bind:checked={includeDeleted} onchange={load} /> Incluir papelera</label>
      {/if}
      <button class="button button-ghost button-small" type="button" onclick={load}>Actualizar</button>
    </div>
  </div>
  {#if loading}<p role="status">Cargando registros…</p>
  {:else if records.length === 0}<p class="empty-state">No hay registros{includeDeleted ? ' en la papelera' : ''}.</p>
  {:else}<div class="table-wrap"><table><thead><tr><th>Registro</th><th>Revisión</th><th>Estado</th><th>Acciones</th></tr></thead><tbody>
    {#each records as record (record.id)}
      <tr>
        <td data-label="Registro"><strong>{summary(record)}</strong><small>{record.id}</small></td>
        <td data-label="Revisión">{record.revision}</td>
        <td data-label="Estado">{#if record.deleted_at}<span class="badge badge-warning">Papelera</span>{:else}<span class="badge badge-success">Activo</span>{/if}</td>
        <td data-label="Acciones"><div class="row actions">
          {#if !record.deleted_at && canWrite}<button class="button button-ghost button-small" type="button" onclick={() => openEdit(record)}>Editar</button>{/if}
          {#if selected === 'cuadre' && !record.deleted_at && value(record, 'status') === 'closed' && canReopen}<button class="button button-ghost button-small" type="button" onclick={() => cashAction(record, true)}>Reabrir</button>{/if}
          {#if selected === 'cuadre' && !record.deleted_at && value(record, 'status') !== 'closed' && canWrite}<button class="button button-ghost button-small" type="button" onclick={() => cashAction(record, false)}>Cerrar</button>{/if}
          {#if selected === 'fiados' && !record.deleted_at && canWrite}<button class="button button-ghost button-small" type="button" onclick={() => fiadoMovement(record)}>Cargo / pago</button>{/if}
          {#if selected === 'monedas' && !record.deleted_at && canWrite}<button class="button button-ghost button-small" type="button" onclick={() => convert(record)}>Convertir</button>{/if}
          {#if selected === 'impresiones' && !record.deleted_at}<button class="button button-ghost button-small" type="button" onclick={() => print(record)}>Imprimir</button>{/if}
          {#if record.deleted_at && canWrite}<button class="button button-ghost button-small" type="button" onclick={() => restore(record)}>Restablecer</button>{/if}
          {#if !record.deleted_at && canWrite && selected !== 'licencia'}<button class="button button-danger button-small" type="button" onclick={() => remove(record, false)}>Papelera</button>{/if}
          {#if canPurge && (record.deleted_at || selected === 'licencia')}<button class="button button-danger button-small" type="button" onclick={() => remove(record, true)}>Eliminar</button>{/if}
        </div></td>
      </tr>
    {/each}
  </tbody></table></div>{/if}
</section>

{#if showForm}
  <section class="vxp-card form-card">
    <div class="section-header"><h2>{editing ? 'Editar' : 'Nuevo'} {currentModule?.label}</h2><button class="icon-button" type="button" aria-label="Cerrar formulario" onclick={() => { showForm = false; editing = null; }}>×</button></div>
    <form class="vxp-stack" onsubmit={preventDefault(submit)}>
      {#each fields[selected] as field (field.key)}
        <div class="field">
          <label for={`field-${field.key}`}>{field.label}{field.required ? ' *' : ''}</label>
          {#if field.type === 'textarea' || field.type === 'json'}
            <textarea id={`field-${field.key}`} rows={field.type === 'json' ? 8 : 5} bind:value={formValues[field.key]} required={field.required}></textarea>
          {:else if field.type === 'select'}
            <select id={`field-${field.key}`} bind:value={formValues[field.key]} required={field.required}>
              {#each field.options || [] as option}<option value={option}>{option}</option>{/each}
            </select>
          {:else if field.type === 'checkbox'}
            <input id={`field-${field.key}`} type="checkbox" checked={formValues[field.key] === 'true'} onchange={(event) => { formValues[field.key] = event.currentTarget.checked ? 'true' : 'false'; }} />
          {:else}
            <input id={`field-${field.key}`} type={field.type === 'number' ? 'number' : field.type === 'date' ? 'date' : 'text'} step={field.type === 'number' ? 1 : undefined} bind:value={formValues[field.key]} required={field.required} />
          {/if}
          {#if field.hint}<span class="field-hint">{field.hint}</span>{/if}
        </div>
      {/each}
      <div class="row"><button class="button button-primary" type="submit" disabled={saving}>{saving ? 'Guardando…' : 'Guardar'}</button><button class="button button-secondary" type="button" onclick={() => { showForm = false; editing = null; }}>Cancelar</button></div>
    </form>
  </section>
{/if}

<style>
  .module-tabs { display: flex; flex-wrap: wrap; gap: .4rem; margin-bottom: 1rem; }
  .module-tabs button { border: 1px solid var(--border); background: var(--surface); color: var(--text); border-radius: 999px; padding: .45rem .8rem; cursor: pointer; }
  .module-tabs button.active { background: var(--primary); color: var(--primary-contrast, white); border-color: var(--primary); }
  .records-card, .form-card { margin-top: 1rem; }
  .actions { justify-content: flex-end; flex-wrap: wrap; }
  td small { display: block; overflow-wrap: anywhere; color: var(--muted); }
  textarea { width: 100%; font-family: ui-monospace, monospace; }
</style>
