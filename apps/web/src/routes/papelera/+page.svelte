<script lang="ts">
  import { onMount } from 'svelte';
  import {
    deleteMovement, listMovements, listProductTrash, purgeMovement, purgeProduct,
    restoreMovement, restoreProduct
  } from '#lib/api.ts';
  import { canEditMovements, canPurgeProducts, canTrashProducts, hasCapability } from '#lib/authz.ts';
  import { errorMessage } from '#lib/format.ts';
  import { onBranchChange } from '#lib/branchEvents.ts';
  import { user } from '#lib/session.ts';
  import type { Product, StockMovement } from '#lib/types.ts';
  import Feedback from '#lib/components/Feedback.svelte';
  import PageHeader from '#lib/components/PageHeader.svelte';

  let products = $state<Product[]>([]);
  let movements = $state<StockMovement[]>([]);
  let loading = $state(true);
  let saving = $state(false);
  let error = $state('');
  let success = $state('');

  let canRestoreProducts = $derived(canTrashProducts($user));
  let canPurge = $derived(canPurgeProducts($user));
  let canModifyMovements = $derived(canEditMovements($user));
  let canPurgeMovements = $derived(hasCapability($user, 'movements_purge'));

  async function load(): Promise<void> {
    loading = true;
    error = '';
    const requests: Promise<unknown>[] = [];
    if (canRestoreProducts || canPurge) requests.push(listProductTrash().then((value) => { products = value; }));
    if (canModifyMovements || canPurgeMovements) requests.push(listMovements(true).then((value) => { movements = value; }));
    const results = await Promise.allSettled(requests);
    const failure = results.find((result) => result.status === 'rejected');
    if (failure?.status === 'rejected') error = errorMessage(failure.reason);
    loading = false;
  }

  async function run(action: () => Promise<unknown>, message: string): Promise<void> {
    if (!window.confirm(message)) return;
    saving = true;
    error = '';
    success = '';
    try {
      await action();
      success = 'Operación completada.';
      await load();
    } catch (cause) { error = errorMessage(cause); }
    finally { saving = false; }
  }

  onMount(() => {
    void load();
    return onBranchChange(() => { void load(); });
  });
</script>

<svelte:head><title>Papelera · VXP</title></svelte:head>
<PageHeader title="Papelera" />
<Feedback {error} {success} />
<p class="small muted">El borrado lógico conserva la trazabilidad. El borrado definitivo sólo está disponible cuando no existe historial comercial que deba preservarse.</p>

<section class="vxp-card">
  <div class="section-header"><h2>Productos</h2><button class="button button-ghost button-small" type="button" onclick={load}>Actualizar</button></div>
  {#if loading}<p>Cargando…</p>
  {:else if products.length === 0}<p class="empty-state">No hay productos en la papelera.</p>
  {:else}<div class="table-wrap"><table><thead><tr><th>Producto</th><th>SKU</th><th>Acciones</th></tr></thead><tbody>
    {#each products as product (product.id)}<tr>
      <td data-label="Producto"><strong>{product.name}</strong><small>{product.id}</small></td>
      <td data-label="SKU">{product.sku}</td>
      <td data-label="Acciones"><div class="row">
        {#if canRestoreProducts}<button class="button button-secondary button-small" type="button" disabled={saving} onclick={() => run(() => restoreProduct(product.id, product.revision), '¿Restablecer este producto?')}>Restablecer</button>{/if}
        {#if canPurge}<button class="button button-danger button-small" type="button" disabled={saving} onclick={() => run(() => purgeProduct(product.id, product.revision), '¿Eliminar definitivamente este producto?')}>Eliminar</button>{/if}
      </div></td>
    </tr>{/each}
  </tbody></table></div>{/if}
</section>

<section class="vxp-card">
  <div class="section-header"><h2>Movimientos</h2><span class="small muted">{movements.filter((movement) => movement.deleted_at).length} en papelera</span></div>
  {#if loading}<p>Cargando…</p>
  {:else if movements.length === 0}<p class="empty-state">No hay movimientos.</p>
  {:else}<div class="table-wrap"><table><thead><tr><th>Movimiento</th><th>Estado</th><th>Acciones</th></tr></thead><tbody>
    {#each movements as movement (movement.id)}<tr>
      <td data-label="Movimiento"><strong>{movement.reason}</strong><small>{movement.product_id} · {movement.quantity_delta_milesimas} milésimas</small></td>
      <td data-label="Estado">{#if movement.deleted_at}<span class="badge badge-warning">Papelera</span>{:else}<span class="badge badge-success">Activo</span>{/if}</td>
      <td data-label="Acciones"><div class="row">
        {#if !movement.deleted_at && canModifyMovements}<button class="button button-danger button-small" type="button" disabled={saving} onclick={() => run(() => deleteMovement(movement.id), '¿Enviar este movimiento a la papelera?')}>Papelera</button>{/if}
        {#if movement.deleted_at && canModifyMovements}<button class="button button-secondary button-small" type="button" disabled={saving} onclick={() => run(() => restoreMovement(movement.id), '¿Restablecer este movimiento?')}>Restablecer</button>{/if}
        {#if movement.deleted_at && canPurgeMovements}<button class="button button-danger button-small" type="button" disabled={saving} onclick={() => run(() => purgeMovement(movement.id), '¿Eliminar definitivamente este movimiento?')}>Eliminar</button>{/if}
      </div></td>
    </tr>{/each}
  </tbody></table></div>{/if}
</section>

<p class="small">Para fiados, contabilidad, costo, tasas, licencias e impresiones, usa la opción “Incluir papelera” en <a href="/operaciones">Operaciones</a>.</p>

<style>
  section { margin-top: 1rem; }
  td small { display: block; color: var(--muted); overflow-wrap: anywhere; }
</style>
