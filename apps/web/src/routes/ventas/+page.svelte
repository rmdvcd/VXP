<script lang="ts">
  import { preventDefault } from 'svelte/legacy';

  import { onMount } from 'svelte';
  import { goto } from '$app/navigation';
  import { cancelSale, createSale, getSaleDetail, listContacts, listProducts, listSalesPage, pendingOfflineCount } from '#lib/api.ts';
  import { canManageCatalog, canManageSales, canMonitor } from '#lib/authz.ts';
  import { availableStock, errorMessage, formatDate, formatMoney, formatQuantity } from '#lib/format.ts';
  import { parseQuantity, subtotalCents as calculateSubtotalCents } from '#lib/quantity.ts';
  import { user } from '#lib/session.ts';
  import type { Contact, Product, Sale, SaleDetail, SaleLineInput } from '#lib/types.ts';
  import Feedback from '#lib/components/Feedback.svelte';
  import { onBranchChange } from '#lib/branchEvents.ts';
  import Icon from '#lib/components/Icon.svelte';
  import Modal from '#lib/components/Modal.svelte';
  import PageHeader from '#lib/components/PageHeader.svelte';
  import TableTools from '#lib/components/TableTools.svelte';

  interface SaleLineForm {
    product_id: string;
    /** Valor de formulario en unidades; se convierte a milésimas al enviar. */
    quantity: number | string;
    unit_price_cents: number;
  }

  let products: Product[] = $state([]);
  let customers: Contact[] = $state([]);
  let sales: Sale[] = $state([]);
  let salesTotal: number | null = $state(null);
  let loadingMoreSales = $state(false);
  let lines: SaleLineForm[] = $state([newLine()]);
  let customerId = $state('');
  let paymentMethod = $state('');
  let notes = $state('');
  let discountCents = $state(0);
  let taxCents = $state(0);
  let loading = $state(true);
  let saving = $state(false);
  let error = $state('');
  let success = $state('');
  let selected: SaleDetail | null = $state(null);
  let detailLoading = $state(false);
  let showCancel = $state(false);
  let cancelReason = $state('');
  let cancelling = $state(false);
  let sortNewest = $state(true);
  let hideEmptySales = $state(true);

  let visibleSales = $derived(sales
    .filter((sale) => !hideEmptySales || sale.lines.length > 0)
    .sort((a, b) => sortNewest ? b.created_at.localeCompare(a.created_at) : a.created_at.localeCompare(b.created_at)));
  let canWrite = $derived(canManageSales($user));
  let canCancel = $derived(canManageCatalog($user));
  let canViewReports = $derived(canMonitor($user));
  let subtotalCents = $derived(lines.reduce((total, line) => total + lineSubtotal(line), 0));
  let totalCents = $derived(subtotalCents + (Number(taxCents) || 0) - (Number(discountCents) || 0));
  let hasMoreSales = $derived(salesTotal === null ? sales.length >= 50 : sales.length < salesTotal);

  function newLine(): SaleLineForm {
    return { product_id: '', quantity: 1, unit_price_cents: 0 };
  }

  function lineSubtotal(line: SaleLineForm): number {
    try {
      return calculateSubtotalCents(Number(line.unit_price_cents), parseQuantity(line.quantity));
    } catch {
      return 0;
    }
  }

  onMount(() => {
    void load();
    return onBranchChange(() => { void load(); });
  });

  async function load(): Promise<void> {
    loading = true;
    error = '';
    try {
      const customersRequest = listContacts('customers').catch(() => [] as Contact[]);
      const [productItems, salesPage, customerItems] = await Promise.all([
        listProducts(), listSalesPage({ limit: 50, offset: 0 }), customersRequest
      ]);
      products = productItems;
      sales = salesPage.items;
      salesTotal = salesPage.total;
      customers = customerItems;
    } catch (cause) {
      if (cause instanceof Error && 'status' in cause && cause.status === 401) await goto('/acceso');
      else error = errorMessage(cause);
    } finally { loading = false; }
  }

  async function loadMoreSales(): Promise<void> {
    if (loadingMoreSales || !hasMoreSales) return;
    loadingMoreSales = true;
    error = '';
    try {
      const page = await listSalesPage({ limit: 50, offset: sales.length });
      sales = [...sales, ...page.items.filter((item) => !sales.some((current) => current.id === item.id))];
      salesTotal = page.total;
    } catch (cause) { error = errorMessage(cause); }
    finally { loadingMoreSales = false; }
  }

  function updateLine(index: number, key: 'product_id' | 'quantity' | 'unit_price_cents', event: Event): void {
    const target = event.currentTarget as HTMLInputElement | HTMLSelectElement;
    const value = target.value;
    if (key === 'product_id') {
      const product = products.find((item) => item.id === value);
      lines = lines.map((line, position) => position === index ? { ...line, product_id: value, unit_price_cents: product?.price_cents ?? line.unit_price_cents } : line);
    } else if (key === 'quantity') {
      lines = lines.map((line, position) => position === index ? { ...line, quantity: value } : line);
    } else {
      lines = lines.map((line, position) => position === index ? { ...line, unit_price_cents: Number(value) } : line);
    }
  }

  function addLine(): void { lines = [...lines, newLine()]; }
  function removeLine(index: number): void { lines = lines.length === 1 ? [newLine()] : lines.filter((_, position) => position !== index); }

  function validLines(): boolean {
    const quantities = new Map<string, number>();
    try {
      for (const line of lines) {
        const quantityMilesimas = parseQuantity(line.quantity);
        const price = Number(line.unit_price_cents);
        if (!line.product_id.trim() || quantityMilesimas <= 0 || !Number.isSafeInteger(price) || price < 0) return false;
        calculateSubtotalCents(price, quantityMilesimas);
        const aggregate = (quantities.get(line.product_id) || 0) + quantityMilesimas;
        if (!Number.isSafeInteger(aggregate)) return false;
        quantities.set(line.product_id, aggregate);
      }
    } catch {
      return false;
    }
    return Number.isSafeInteger(subtotalCents) && Number.isSafeInteger(totalCents) && totalCents >= 0;
  }

  async function submitSale(): Promise<void> {
    if (!canWrite) return;
    error = '';
    success = '';
    if (!validLines()) { error = 'Completa productos, cantidades válidas (hasta tres decimales), precios y totales dentro del rango permitido.'; return; }
    saving = true;
    try {
      const saleLines: SaleLineInput[] = lines.map((line) => ({
        product_id: line.product_id,
        quantity_milesimas: parseQuantity(line.quantity),
        unit_price_cents: Number(line.unit_price_cents)
      }));
      const pendingBefore = pendingOfflineCount();
      await createSale(saleLines, {
        customer_id: customerId || null,
        payment_method: paymentMethod.trim() || null,
        notes: notes.trim() || null,
        discount_cents: Number(discountCents) || 0,
        tax_cents: Number(taxCents) || 0
      });
      const queuedOffline = pendingOfflineCount() > pendingBefore;
      success = queuedOffline ? 'Venta guardada offline; se enviará al recuperar la conexión.' : 'Venta registrada y existencias actualizadas.';
      lines = [newLine()];
      customerId = '';
      paymentMethod = '';
      notes = '';
      discountCents = 0;
      taxCents = 0;
      await load();
    } catch (cause) { error = errorMessage(cause); }
    finally { saving = false; }
  }

  async function openDetail(sale: Sale): Promise<void> {
    detailLoading = true;
    error = '';
    showCancel = false;
    cancelReason = '';
    try { selected = await getSaleDetail(sale.id); }
    catch (cause) { error = errorMessage(cause); }
    finally { detailLoading = false; }
  }

  function requestCancel(): void {
    if (!selected || !canCancel || selected.metadata.status === 'cancelled') return;
    cancelReason = '';
    error = '';
    showCancel = true;
  }

  function closeDetail(): void {
    if (cancelling) return;
    selected = null;
    showCancel = false;
    cancelReason = '';
    error = '';
  }

  async function cancelSelected(): Promise<void> {
    if (!selected || !canCancel) return;
    if (!cancelReason.trim()) {
      error = 'Indica el motivo de la cancelación.';
      return;
    }
    cancelling = true;
    error = '';
    try {
      selected = await cancelSale(selected.sale.id, {
        expected_revision: selected.metadata.revision,
        reason: cancelReason.trim()
      });
      showCancel = false;
      success = 'Venta cancelada y existencias restauradas.';
      await load();
    } catch (cause) { error = errorMessage(cause); }
    finally { cancelling = false; }
  }

  function productName(id: string): string { return products.find((product) => product.id === id)?.name || id; }
  function toggleSort(): void { sortNewest = !sortNewest; }
  function toggleEmptySales(): void { hideEmptySales = !hideEmptySales; }
</script>

<svelte:head><title>Ventas · VXP</title></svelte:head>

<PageHeader title="Ventas">
  {#if canViewReports}<a class="button button-secondary" href="/reportes"><Icon name="chart" size={18} />Ver reportes</a>{/if}
</PageHeader>
<Feedback {error} {success} />

<div class="dashboard-grid">
  {#if canWrite}<section class="vxp-card" data-detail="advanced">
    <div class="section-header"><div><h2>Detalle de la venta</h2></div><button class="button button-secondary button-small" type="button" onclick={addLine}><Icon name="plus" size={16} />Añadir línea</button></div>
    <form onsubmit={preventDefault(submitSale)}>
      <div class="vxp-stack" style="gap:1rem">{#each lines as line, index (index)}
        <fieldset style="border:1px solid var(--border);border-radius:.75rem;padding:1rem;margin:0"><legend class="small" style="padding:0 .4rem">Línea {index + 1}</legend>
          <div class="form-grid">
            <div class="field field-full"><label for={`sale-product-${index}`}>Producto</label><select id={`sale-product-${index}`} value={line.product_id} onchange={(event) => updateLine(index, 'product_id', event)} required><option value="">Selecciona un producto</option>{#each products as product (product.id)}<option value={product.id}>{product.name} · {formatQuantity(availableStock(product))} uds. · {formatMoney(product.price_cents)}</option>{/each}</select></div>
            <div class="field"><label for={`sale-quantity-${index}`}>Cantidad</label><input id={`sale-quantity-${index}`} type="number" min="0.001" step="0.001" value={line.quantity} oninput={(event) => updateLine(index, 'quantity', event)} required /></div>
            <div class="field"><label for={`sale-price-${index}`}>Precio unitario (centavos)</label><input id={`sale-price-${index}`} type="number" min="0" step="1" value={line.unit_price_cents} oninput={(event) => updateLine(index, 'unit_price_cents', event)} required /></div>
          </div>
          <div class="row-between" style="margin-top:.75rem"><span class="small muted">Subtotal: <strong>{formatMoney(lineSubtotal(line))}</strong></span>{#if lines.length > 1}<button class="button button-ghost button-small" type="button" onclick={() => removeLine(index)}>Quitar línea</button>{/if}</div>
        </fieldset>
      {/each}</div>
      <div class="form-grid" style="margin-top:1rem">
        <div class="field"><label for="sale-customer">Cliente</label><select id="sale-customer" bind:value={customerId}><option value="">Sin cliente</option>{#each customers as customer (customer.id)}<option value={customer.id}>{customer.name}</option>{/each}</select></div>
        <div class="field"><label for="sale-payment">Método de pago</label><input id="sale-payment" bind:value={paymentMethod} placeholder="Efectivo, tarjeta…" /></div>
        <div class="field"><label for="sale-discount">Descuento (centavos)</label><input id="sale-discount" type="number" min="0" step="1" bind:value={discountCents} /></div>
        <div class="field"><label for="sale-tax">Impuesto (centavos)</label><input id="sale-tax" type="number" min="0" step="1" bind:value={taxCents} /></div>
        <div class="field field-full"><label for="sale-notes">Notas</label><textarea id="sale-notes" bind:value={notes}></textarea></div>
      </div>
      <div class="row-between" style="margin:1.25rem 0"><span class="muted">Total de la venta</span><strong style="font-size:1.5rem">{formatMoney(totalCents)}</strong></div>
      <button class="button button-primary button-full" type="submit" disabled={saving || loading || !products.length}>{#if saving}<span class="spinner"></span>{/if}{saving ? 'Registrando venta…' : 'Confirmar venta'}<Icon name="arrow" size={18} /></button>
      {#if !loading && !products.length}<p class="field-hint" style="margin-top:.75rem">Primero crea un producto en el catálogo.</p>{/if}
    </form>
  </section>{/if}

  <section class="vxp-card">
    <div class="section-header"><div><h2>Ventas recientes</h2></div><div class="row"><span class="badge badge-primary">{visibleSales.length}</span><TableTools title="Ventas" headers={['Venta', 'Fecha', 'Líneas', 'Total']} rows={visibleSales.map((sale) => [sale.id, sale.created_at, sale.lines.length, sale.total_cents])} filename="vxp-ventas" onSort={toggleSort} onFilter={toggleEmptySales} /></div></div>
    {#if loading}<span class="skeleton" style="height:180px"></span>{:else if visibleSales.length}
      <div class="vxp-stack" style="gap:.75rem">{#each visibleSales as sale (sale.id)}<article class="vxp-card vxp-card-flat" style="padding:.85rem"><div class="row-between"><div><strong class="sale-id" title={sale.id}>#{sale.id}</strong><p class="small" style="margin:.2rem 0 0">{formatDate(sale.created_at)}</p></div><strong>{formatMoney(sale.total_cents)}</strong></div><p class="small muted" style="margin:.6rem 0 0">{sale.lines.map((line) => `${productName(line.product_id)} × ${formatQuantity(line.quantity_milesimas)}`).join(' · ')}</p><button class="button button-ghost button-small" type="button" data-detail="advanced" disabled={detailLoading} onclick={() => openDetail(sale)}>Ver detalle</button></article>{/each}</div>
    {:else}<div class="empty-state"><h3>{sales.length ? 'No hay ventas que coincidan con el filtro' : 'Sin ventas'}</h3></div>{/if}
    {#if hasMoreSales && !loading}<button class="button button-secondary button-full" type="button" disabled={loadingMoreSales} onclick={loadMoreSales}>{loadingMoreSales ? 'Cargando…' : 'Cargar más ventas'}</button>{/if}
  </section>
</div>

{#if selected}
  <Modal labelledBy="sale-detail-title" onClose={closeDetail}>
    <div class="vxp-modal-header"><div><h2 id="sale-detail-title">Venta {selected.sale.id}</h2></div><button class="icon-button" type="button" aria-label="Cerrar" disabled={cancelling} onclick={closeDetail}><Icon name="close" /></button></div>
    {#if error}<p class="form-error" role="alert">{error}</p>{/if}
    {#if showCancel}
      <p class="small">Se restaurarán las existencias.</p>
      <form onsubmit={preventDefault(cancelSelected)}>
        <div class="field"><label for="cancel-reason">Motivo de la cancelación</label><textarea id="cancel-reason" bind:value={cancelReason} required maxlength="500" placeholder="Explica el motivo"></textarea></div>
        <div class="vxp-modal-actions"><button class="button button-secondary" type="button" disabled={cancelling} onclick={() => (showCancel = false)}>Volver</button><button class="button button-danger" type="submit" disabled={cancelling || !cancelReason.trim()}>{cancelling ? 'Cancelando…' : 'Confirmar cancelación'}</button></div>
      </form>
    {:else}
      <p><span class="badge {selected.metadata.status === 'cancelled' ? 'badge-danger' : 'badge-success'}">{selected.metadata.status === 'cancelled' ? 'Cancelada' : 'Completada'}</span></p>
      <p class="small">{formatDate(selected.sale.created_at)} · {formatMoney(selected.sale.total_cents)}</p>
      {#if selected.metadata.customer_id}<p class="small">Cliente: {selected.metadata.customer_id}</p>{/if}
      {#if selected.metadata.payment_method}<p class="small">Pago: {selected.metadata.payment_method}</p>{/if}
      {#if selected.metadata.notes}<p class="small">Notas: {selected.metadata.notes}</p>{/if}
      {#if selected.metadata.cancellation_reason}<p class="form-error">Motivo: {selected.metadata.cancellation_reason}</p>{/if}
      <div class="vxp-modal-actions">{#if canCancel && selected.metadata.status !== 'cancelled'}<button class="button button-danger" type="button" onclick={requestCancel}>Cancelar venta</button>{/if}<button class="button button-secondary" type="button" onclick={closeDetail}>Cerrar</button></div>
    {/if}
  </Modal>
{/if}
