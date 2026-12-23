<script lang="ts">
  import { onMount } from 'svelte';
  import { goto } from '$app/navigation';
  import { createPurchaseOrder, listContacts, listProducts, listPurchaseOrders, receivePurchaseOrder } from '$lib/api';
  import { canManageCatalog } from '$lib/authz';
  import { errorMessage, formatDate, formatMoney } from '$lib/format';
  import { user } from '$lib/session';
  import type { Contact, Product, PurchaseOrder, PurchaseOrderLineInput } from '$lib/types';
  import Feedback from '$lib/components/Feedback.svelte';
  import Icon from '$lib/components/Icon.svelte';
  import Modal from '$lib/components/Modal.svelte';
  import PageHeader from '$lib/components/PageHeader.svelte';
  import PageState from '$lib/components/PageState.svelte';

  let orders: PurchaseOrder[] = [];
  let suppliers: Contact[] = [];
  let products: Product[] = [];
  let loading = true;
  let saving = false;
  let error = '';
  let success = '';
  let showForm = false;
  let supplierId = '';
  let notes = '';
  let lines: PurchaseOrderLineInput[] = [newLine()];

  $: canWrite = canManageCatalog($user?.role);
  $: total = lines.reduce((sum, line) => sum + (Number(line.quantity) || 0) * (Number(line.unit_price_cents) || 0), 0);

  function newLine(): PurchaseOrderLineInput {
    return { product_id: '', quantity: 1, unit_price_cents: 0 };
  }

  onMount(() => { void load(); });

  async function load(): Promise<void> {
    loading = true;
    error = '';
    try {
      [orders, suppliers, products] = await Promise.all([listPurchaseOrders(), listContacts('suppliers'), listProducts()]);
    } catch (cause) {
      if (cause instanceof Error && 'status' in cause && cause.status === 401) await goto('/acceso');
      else error = errorMessage(cause);
    } finally { loading = false; }
  }

  function openCreate(): void {
    supplierId = suppliers[0]?.id || '';
    notes = '';
    lines = [newLine()];
    showForm = true;
    error = '';
  }

  function updateLine(index: number, key: 'product_id' | 'quantity' | 'unit_price_cents', event: Event): void {
    const target = event.currentTarget as HTMLInputElement | HTMLSelectElement;
    lines = lines.map((line, position) => {
      if (position !== index) return line;
      if (key === 'product_id') {
        const product = products.find((item) => item.id === target.value);
        return { ...line, product_id: target.value, unit_price_cents: product?.price_cents || line.unit_price_cents };
      }
      return { ...line, [key]: Number(target.value) };
    });
  }

  function addLine(): void { lines = [...lines, newLine()]; }
  function removeLine(index: number): void { lines = lines.length === 1 ? [newLine()] : lines.filter((_, position) => position !== index); }

  async function submit(): Promise<void> {
    if (!supplierId || lines.some((line) => !line.product_id || line.quantity <= 0 || line.unit_price_cents < 0)) {
      error = 'Selecciona proveedor, productos, cantidades y precios válidos.';
      return;
    }
    saving = true;
    error = '';
    try {
      await createPurchaseOrder({ supplier_id: supplierId, notes: notes.trim() || null, lines });
      showForm = false;
      success = 'Orden de compra creada.';
      await load();
    } catch (cause) { error = errorMessage(cause); }
    finally { saving = false; }
  }

  async function receive(order: PurchaseOrder): Promise<void> {
    if (!window.confirm(`¿Registrar la recepción completa de la orden ${order.id}?`)) return;
    error = '';
    try {
      await receivePurchaseOrder(order.id, order.revision);
      success = 'Recepción registrada y existencias actualizadas.';
      await load();
    } catch (cause) { error = errorMessage(cause); }
  }

  function supplierName(id: string): string { return suppliers.find((item) => item.id === id)?.name || id; }
  function productName(id: string): string { return products.find((item) => item.id === id)?.name || id; }
</script>

<svelte:head><title>Compras · VXP</title></svelte:head>

<PageHeader eyebrow="Aprovisionamiento" title="Órdenes de compra" description="Crea pedidos a proveedores y registra las recepciones que entran al inventario.">
  {#if canWrite}<button class="button button-primary" type="button" on:click={openCreate} disabled={!suppliers.length}><Icon name="plus" size={18} />Nueva orden</button>{/if}
</PageHeader>
<Feedback {error} {success} />

<PageState {loading} {error} empty={orders.length === 0} title="Sin órdenes de compra" message="Crea una orden para iniciar el aprovisionamiento." on:retry={load}>
  <div class="vxp-stack">{#each orders as order (order.id)}
    <article class="vxp-card">
      <div class="row-between"><div><p class="eyebrow">{order.status === 'received' ? 'Recibida' : 'Pendiente'}</p><h2>{supplierName(order.supplier_id)}</h2><p class="small">Creada {formatDate(order.created_at)}</p></div><strong>{formatMoney(order.total_cents)}</strong></div>
      <p class="small muted">{order.lines.map((line) => `${productName(line.product_id)} × ${line.quantity}`).join(' · ')}</p>
      {#if canWrite && order.status === 'pending'}<button class="button button-secondary button-small" type="button" on:click={() => receive(order)}>Registrar recepción</button>{/if}
    </article>
  {/each}</div>
</PageState>

{#if showForm}
  <Modal labelledBy="purchase-title" on:close={() => (showForm = false)}>
    <div class="vxp-modal-header"><div><p class="eyebrow">Nueva orden</p><h2 id="purchase-title">Compra a proveedor</h2></div><button class="icon-button" type="button" aria-label="Cerrar" on:click={() => (showForm = false)}><Icon name="close" /></button></div>
    <Feedback {error} />
    <form on:submit|preventDefault={submit}>
      <div class="form-grid">
        <div class="field field-full"><label for="purchase-supplier">Proveedor</label><select id="purchase-supplier" bind:value={supplierId} required><option value="">Selecciona un proveedor</option>{#each suppliers as supplier (supplier.id)}<option value={supplier.id}>{supplier.name}</option>{/each}</select></div>
        <div class="field field-full"><label for="purchase-notes">Notas</label><textarea id="purchase-notes" bind:value={notes}></textarea></div>
      </div>
      <div class="vxp-stack" style="margin-top:1rem">{#each lines as line, index (index)}
        <fieldset style="border:1px solid var(--border);border-radius:.75rem;padding:1rem;margin:0"><legend class="small">Línea {index + 1}</legend>
          <div class="form-grid">
            <div class="field field-full"><label for={`purchase-product-${index}`}>Producto</label><select id={`purchase-product-${index}`} value={line.product_id} on:change={(event) => updateLine(index, 'product_id', event)} required><option value="">Selecciona</option>{#each products as product (product.id)}<option value={product.id}>{product.name}</option>{/each}</select></div>
            <div class="field"><label for={`purchase-quantity-${index}`}>Cantidad</label><input id={`purchase-quantity-${index}`} type="number" min="1" step="1" value={line.quantity} on:input={(event) => updateLine(index, 'quantity', event)} required /></div>
            <div class="field"><label for={`purchase-price-${index}`}>Precio unitario (centavos)</label><input id={`purchase-price-${index}`} type="number" min="0" step="1" value={line.unit_price_cents} on:input={(event) => updateLine(index, 'unit_price_cents', event)} required /></div>
          </div>
          {#if lines.length > 1}<button class="button button-ghost button-small" type="button" on:click={() => removeLine(index)}>Quitar línea</button>{/if}
        </fieldset>
      {/each}</div>
      <button class="button button-secondary button-small" type="button" on:click={addLine}><Icon name="plus" size={16} />Añadir línea</button>
      <div class="row-between" style="margin:1rem 0"><span>Total</span><strong>{formatMoney(total)}</strong></div>
      <div class="vxp-modal-actions"><button class="button button-secondary" type="button" on:click={() => (showForm = false)}>Cancelar</button><button class="button button-primary" type="submit" disabled={saving}>{saving ? 'Creando…' : 'Crear orden'}</button></div>
    </form>
  </Modal>
{/if}
