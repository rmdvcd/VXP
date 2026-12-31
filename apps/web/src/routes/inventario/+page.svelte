<script lang="ts">
  import { preventDefault } from 'svelte/legacy';
  import { onMount } from 'svelte';
  import {
    completeTransfer, createReservation, createTransfer, getActiveBranch,
    listBranches, listProducts, listReservations, listTransfers, releaseReservation
  } from '#lib/api.ts';
  import { canManageInventory, canManageSales } from '#lib/authz.ts';
  import { onBranchChange } from '#lib/branchEvents.ts';
  import { canReleaseReservation } from '#lib/inventory.ts';
  import { availableStock, errorMessage, formatDate, formatQuantity } from '#lib/format.ts';
  import { parseQuantity } from '#lib/quantity.ts';
  import { user } from '#lib/session.ts';
  import type { Branch, Product, StockReservation, StockTransfer } from '#lib/types.ts';
  import Feedback from '#lib/components/Feedback.svelte';
  import Icon from '#lib/components/Icon.svelte';
  import PageHeader from '#lib/components/PageHeader.svelte';
  import TableTools from '#lib/components/TableTools.svelte';

  let products: Product[] = $state([]);
  let branches: Branch[] = $state([]);
  let reservations: StockReservation[] = $state([]);
  let transfers: StockTransfer[] = $state([]);
  let loading = $state(true);
  let saving = $state(false);
  let error = $state('');
  let success = $state('');
  let reservationProduct = $state('');
  let reservationQuantity = $state(1);
  let transferProduct = $state('');
  let transferDestination = $state('');
  let transferQuantity = $state(1);
  let sortNewest = $state(true);
  let hideInactive = $state(true);

  let visibleReservations = $derived(reservations
    .filter((item) => !hideInactive || item.status === 'active')
    .sort((a, b) => sortNewest ? b.updated_at.localeCompare(a.updated_at) : a.updated_at.localeCompare(b.updated_at)));
  let visibleTransfers = $derived(transfers
    .filter((item) => !hideInactive || item.status === 'pending')
    .sort((a, b) => sortNewest ? b.created_at.localeCompare(a.created_at) : a.created_at.localeCompare(b.created_at)));
  let canWrite = $derived(canManageInventory($user) || canManageSales($user));
  let canTransfer = $derived(canManageInventory($user));
  let branch = $derived(getActiveBranch());

  onMount(() => {
    void load();
    return onBranchChange(() => { void load(); });
  });

  async function load(): Promise<void> {
    loading = true;
    error = '';
    try {
      const [productItems, branchResponse, reservationItems, transferItems] = await Promise.all([
        listProducts(), listBranches(), listReservations(), listTransfers()
      ]);
      products = productItems;
      branches = branchResponse.branches;
      reservations = reservationItems;
      transfers = transferItems;
      if (!products.some((product) => product.id === reservationProduct)) reservationProduct = products[0]?.id || '';
      if (!products.some((product) => product.id === transferProduct)) transferProduct = products[0]?.id || '';
      if (!branches.some((item) => item.id === transferDestination)) {
        transferDestination = branches.find((item) => item.id !== branch)?.id || '';
      }
    } catch (cause) { error = errorMessage(cause); }
    finally { loading = false; }
  }

  function productName(id: string): string {
    return products.find((product) => product.id === id)?.name || id;
  }

  function branchName(id: string): string {
    return branches.find((branch) => branch.id === id)?.name || id;
  }

  async function reserve(): Promise<void> {
    if (!canWrite || !reservationProduct) return;
    const product = products.find((item) => item.id === reservationProduct);
    if (!product) return;
    saving = true;
    error = '';
    success = '';
    try {
      await createReservation(product.id, parseQuantity(reservationQuantity), product.revision);
      success = 'Reserva creada.';
      await load();
    } catch (cause) { error = errorMessage(cause); }
    finally { saving = false; }
  }

  async function release(reservation: StockReservation): Promise<void> {
    if (!canWrite || !canReleaseReservation(reservation)) return;
    saving = true;
    error = '';
    try {
      await releaseReservation(reservation.id);
      success = 'Reserva liberada.';
      await load();
    } catch (cause) { error = errorMessage(cause); }
    finally { saving = false; }
  }

  async function transfer(): Promise<void> {
    if (!canTransfer || !transferProduct || !transferDestination) return;
    const product = products.find((item) => item.id === transferProduct);
    if (!product || transferDestination === branch) {
      error = 'Selecciona una sucursal destino diferente.';
      return;
    }
    saving = true;
    error = '';
    success = '';
    try {
      await createTransfer({
        product_id: product.id,
        to_branch_id: transferDestination,
        quantity_milesimas: parseQuantity(transferQuantity),
        expected_revision: product.revision
      });
      success = 'Transferencia registrada.';
      await load();
    } catch (cause) { error = errorMessage(cause); }
    finally { saving = false; }
  }

  async function complete(transfer: StockTransfer): Promise<void> {
    if (!canTransfer || transfer.status !== 'pending' || transfer.from_branch_id !== branch) return;
    const product = products.find((item) => item.id === transfer.product_id);
    if (!product) { error = 'No hay existencias locales del producto.'; return; }
    saving = true;
    error = '';
    try {
      await completeTransfer(transfer.id, product.revision);
      success = 'Transferencia completada.';
      await load();
    } catch (cause) { error = errorMessage(cause); }
    finally { saving = false; }
  }

  function toggleSort(): void { sortNewest = !sortNewest; }
  function toggleInactive(): void { hideInactive = !hideInactive; }
</script>

<svelte:head><title>Inventario · VXP</title></svelte:head>
<PageHeader title="Inventario y transferencias" />
<Feedback {error} {success} />

{#if canWrite || canTransfer}
<div class="dashboard-grid">
  {#if canWrite}<section class="vxp-card" data-detail="advanced">
    <div class="section-header"><h2>Nueva reserva</h2><span class="badge badge-primary">{branch}</span></div>
    <form class="form-grid" onsubmit={preventDefault(reserve)}>
      <div class="field field-full"><label for="reservation-product">Producto</label><select id="reservation-product" bind:value={reservationProduct} required><option value="">Selecciona</option>{#each products as product (product.id)}<option value={product.id}>{product.name} · {formatQuantity(availableStock(product))} disponibles</option>{/each}</select></div>
      <div class="field"><label for="reservation-quantity">Cantidad</label><input id="reservation-quantity" type="number" min="0.001" step="0.001" bind:value={reservationQuantity} required /></div>
      {#if canWrite}<div class="field field-full"><button class="button button-primary" type="submit" disabled={saving || loading}>{saving ? 'Guardando…' : 'Reservar existencias'}</button></div>{/if}
    </form>
  </section>{/if}

  {#if canTransfer}<section class="vxp-card" data-detail="advanced">
    <div class="section-header"><h2>Nueva transferencia</h2></div>
    <form class="form-grid" onsubmit={preventDefault(transfer)}>
      <div class="field field-full"><label for="transfer-product">Producto</label><select id="transfer-product" bind:value={transferProduct} required><option value="">Selecciona</option>{#each products as product (product.id)}<option value={product.id}>{product.name} · {formatQuantity(availableStock(product))} disponibles</option>{/each}</select></div>
      <div class="field"><label for="transfer-destination">Sucursal destino</label><select id="transfer-destination" bind:value={transferDestination} required><option value="">Selecciona</option>{#each branches.filter((item) => item.id !== branch) as item (item.id)}<option value={item.id}>{item.name}</option>{/each}</select></div>
      <div class="field"><label for="transfer-quantity">Cantidad</label><input id="transfer-quantity" type="number" min="0.001" step="0.001" bind:value={transferQuantity} required /></div>
      {#if canTransfer}<div class="field field-full"><button class="button button-primary" type="submit" disabled={saving || loading}>{saving ? 'Guardando…' : 'Registrar transferencia'}</button></div>{/if}
    </form>
  </section>{/if}
</div>
{/if}

<section class="vxp-card">
  <div class="section-header"><h2>Reservas</h2><div class="row"><span class="badge badge-primary">{visibleReservations.length}</span><TableTools title="Reservas" headers={['Producto', 'Cantidad', 'Estado', 'Actualizada']} rows={visibleReservations.map((item) => [productName(item.product_id), item.quantity_milesimas, item.status, item.updated_at])} filename="vxp-reservas" onSort={toggleSort} onFilter={toggleInactive} /></div></div>
  {#if loading}<p class="small">Cargando…</p>{:else if visibleReservations.length}
    <div class="table-wrap"><table><thead><tr><th>Producto</th><th>Cantidad</th><th>Estado</th><th>Actualizada</th>{#if canWrite}<th><span class="sr-only">Acciones</span></th>{/if}</tr></thead><tbody>
      {#each visibleReservations as reservation (reservation.id)}<tr>
        <td data-label="Producto">{productName(reservation.product_id)}</td>
        <td data-label="Cantidad">{formatQuantity(reservation.consumed_quantity_milesimas || 0)} / {formatQuantity(reservation.quantity_milesimas)}</td>
        <td data-label="Estado"><span class="badge {reservation.status === 'active' ? 'badge-success' : 'badge-warning'}">{reservation.status}</span></td>
        <td data-label="Actualizada">{formatDate(reservation.updated_at)}</td>
        {#if canWrite}<td data-label="Acciones">{#if canReleaseReservation(reservation)}<button class="button button-ghost button-small" type="button" disabled={saving} onclick={() => release(reservation)}>Liberar</button>{/if}</td>{/if}
      </tr>{/each}
    </tbody></table></div>
  {:else}<p class="small">{hideInactive ? 'No hay reservas activas en esta sucursal.' : 'No hay reservas en esta sucursal.'}</p>{/if}
</section>

<section class="vxp-card">
  <div class="section-header"><h2>Transferencias</h2><div class="row"><span class="badge badge-primary">{visibleTransfers.length}</span><TableTools title="Transferencias" headers={['Producto', 'Ruta', 'Cantidad', 'Estado']} rows={visibleTransfers.map((item) => [productName(item.product_id), `${branchName(item.from_branch_id)} → ${branchName(item.to_branch_id)}`, item.quantity_milesimas, item.status])} filename="vxp-transferencias" onSort={toggleSort} onFilter={toggleInactive} /></div></div>
  {#if visibleTransfers.length}
    <div class="table-wrap"><table><thead><tr><th>Producto</th><th>Ruta</th><th>Cantidad</th><th>Estado</th><th><span class="sr-only">Acciones</span></th></tr></thead><tbody>
      {#each visibleTransfers as transfer (transfer.id)}<tr>
        <td data-label="Producto">{productName(transfer.product_id)}<small>{formatDate(transfer.created_at)}</small></td>
        <td data-label="Ruta">{branchName(transfer.from_branch_id)} → {branchName(transfer.to_branch_id)}</td>
        <td data-label="Cantidad">{formatQuantity(transfer.quantity_milesimas)}</td>
        <td data-label="Estado"><span class="badge {transfer.status === 'pending' ? 'badge-warning' : 'badge-success'}">{transfer.status}</span></td>
        <td data-label="Acciones">{#if canTransfer && transfer.status === 'pending' && transfer.from_branch_id === branch}<button class="button button-secondary button-small" type="button" disabled={saving} onclick={() => complete(transfer)}>Completar</button>{/if}</td>
      </tr>{/each}
    </tbody></table></div>
  {:else}<p class="small">{hideInactive ? 'No hay transferencias pendientes relacionadas con esta sucursal.' : 'No hay transferencias relacionadas con esta sucursal.'}</p>{/if}
</section>
