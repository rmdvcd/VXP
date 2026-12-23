<script lang="ts">
  import { onMount } from 'svelte';
  import { goto } from '$app/navigation';
  import { createSale, listProducts, listSales, pendingOfflineCount } from '$lib/api';
  import { availableStock, errorMessage, formatDate, formatMoney } from '$lib/format';
  import type { Product, Sale, SaleLineInput } from '$lib/types';
  import Icon from '$lib/components/Icon.svelte';

  let products: Product[] = [];
  let sales: Sale[] = [];
  let lines: SaleLineInput[] = [newLine()];
  let loading = true;
  let saving = false;
  let error = '';
  let success = '';

  $: totalCents = lines.reduce((total, line) => total + (Number(line.quantity) || 0) * (Number(line.unit_price_cents) || 0), 0);

  function newLine(): SaleLineInput {
    return { product_id: '', quantity: 1, unit_price_cents: 0 };
  }

  onMount(() => { void load(); });

  async function load(): Promise<void> {
    loading = true;
    error = '';
    try {
      [products, sales] = await Promise.all([listProducts(), listSales()]);
    } catch (cause) {
      if (cause instanceof Error && 'status' in cause && cause.status === 401) {
        await goto('/acceso');
        return;
      }
      error = errorMessage(cause);
    } finally {
      loading = false;
    }
  }

  function updateLine(index: number, key: 'product_id' | 'quantity' | 'unit_price_cents', event: Event): void {
    const target = event.currentTarget as HTMLInputElement | HTMLSelectElement;
    const value = target.value;
    if (key === 'product_id') {
      const product = products.find((item) => item.id === value);
      lines = lines.map((line, position) => position === index ? { ...line, product_id: value, unit_price_cents: product?.price_cents ?? line.unit_price_cents } : line);
    } else if (key === 'quantity') {
      lines = lines.map((line, position) => position === index ? { ...line, quantity: Number(value) } : line);
    } else {
      lines = lines.map((line, position) => position === index ? { ...line, unit_price_cents: Number(value) } : line);
    }
  }

  function addLine(): void {
    lines = [...lines, newLine()];
  }

  function removeLine(index: number): void {
    lines = lines.length === 1 ? [newLine()] : lines.filter((_, position) => position !== index);
  }

  function validLines(): boolean {
    const quantities = new Map<string, number>();
    for (const line of lines) {
      const quantity = Number(line.quantity);
      const price = Number(line.unit_price_cents);
      if (!line.product_id.trim() || !Number.isSafeInteger(quantity) || quantity <= 0 ||
        !Number.isSafeInteger(price) || price < 0 || !Number.isSafeInteger(quantity * price)) {
        return false;
      }
      const aggregate = (quantities.get(line.product_id) || 0) + quantity;
      if (!Number.isSafeInteger(aggregate)) return false;
      quantities.set(line.product_id, aggregate);
    }
    return Number.isSafeInteger(totalCents);
  }

  async function submitSale(): Promise<void> {
    error = '';
    success = '';
    if (!validLines()) {
      error = 'Completa productos, cantidades enteras y precios dentro del rango permitido.';
      return;
    }
    saving = true;
    try {
      const pendingBefore = pendingOfflineCount();
      await createSale(lines);
      const queuedOffline = pendingOfflineCount() > pendingBefore;
      success = queuedOffline
        ? 'Venta guardada offline; se enviará al recuperar la conexión.'
        : 'Venta registrada y existencias actualizadas.';
      lines = [newLine()];
      await load();
    } catch (cause) {
      error = errorMessage(cause);
    } finally {
      saving = false;
    }
  }

  function productName(id: string): string {
    return products.find((product) => product.id === id)?.name || id;
  }
</script>

<svelte:head><title>Ventas · VXP</title></svelte:head>

<div class="page-header">
  <div><p class="eyebrow">Punto de venta</p><h1>Registrar una venta</h1><p>Añade los productos vendidos. El stock se actualizará automáticamente.</p></div>
  <div class="page-actions"><a class="button button-secondary" href="/reportes"><Icon name="chart" size={18} />Ver reportes</a></div>
</div>

{#if error}<p class="form-error" role="alert">{error}</p>{/if}
{#if success}<p class="form-success" role="status">{success}</p>{/if}

<div class="dashboard-grid">
  <section class="vxp-card">
    <div class="section-header"><div><p class="eyebrow">Nueva operación</p><h2>Detalle de la venta</h2></div><button class="button button-secondary button-small" type="button" on:click={addLine}><Icon name="plus" size={16} />Añadir línea</button></div>
    <form on:submit|preventDefault={submitSale}>
      <div class="vxp-stack" style="gap:1rem">
        {#each lines as line, index (index)}
          <fieldset style="border:1px solid var(--border);border-radius:.75rem;padding:1rem;margin:0">
            <legend class="small" style="padding:0 .4rem">Línea {index + 1}</legend>
            <div class="form-grid">
              <div class="field field-full"><label for={`sale-product-${index}`}>Producto</label><select id={`sale-product-${index}`} value={line.product_id} on:change={(event) => updateLine(index, 'product_id', event)} required><option value="">Selecciona un producto</option>{#each products as product (product.id)}<option value={product.id}>{product.name} · {availableStock(product)} uds. · {formatMoney(product.price_cents)}</option>{/each}</select></div>
              <div class="field"><label for={`sale-quantity-${index}`}>Cantidad</label><input id={`sale-quantity-${index}`} type="number" min="1" step="1" value={line.quantity} on:input={(event) => updateLine(index, 'quantity', event)} required /></div>
              <div class="field"><label for={`sale-price-${index}`}>Precio unitario (centavos)</label><input id={`sale-price-${index}`} type="number" min="0" step="1" value={line.unit_price_cents} on:input={(event) => updateLine(index, 'unit_price_cents', event)} required /></div>
            </div>
            <div class="row-between" style="margin-top:.75rem"><span class="small muted">Subtotal: <strong>{formatMoney((Number(line.quantity) || 0) * (Number(line.unit_price_cents) || 0))}</strong></span>{#if lines.length > 1}<button class="button button-ghost button-small" type="button" on:click={() => removeLine(index)}>Quitar línea</button>{/if}</div>
          </fieldset>
        {/each}
      </div>
      <div class="row-between" style="margin:1.25rem 0"><span class="muted">Total de la venta</span><strong style="font-size:1.5rem">{formatMoney(totalCents)}</strong></div>
      <button class="button button-primary button-full" type="submit" disabled={saving || loading || !products.length}>{#if saving}<span class="spinner"></span>{/if}{saving ? 'Registrando venta…' : 'Confirmar venta'}<Icon name="arrow" size={18} /></button>
      {#if !loading && !products.length}<p class="field-hint" style="margin-top:.75rem">Primero crea un producto en el catálogo.</p>{/if}
    </form>
  </section>

  <section class="vxp-card">
    <div class="section-header"><div><p class="eyebrow">Historial</p><h2>Ventas recientes</h2></div><span class="badge badge-primary">{sales.length}</span></div>
    {#if loading}<span class="skeleton" style="height:180px"></span>{:else if sales.length}
      <div class="vxp-stack" style="gap:.75rem">{#each sales.slice(0, 8) as sale (sale.id)}<article class="vxp-card vxp-card-flat" style="padding:.85rem"><div class="row-between"><div><strong class="sale-id" title={sale.id}>#{sale.id}</strong><p class="small" style="margin:.2rem 0 0">{formatDate(sale.created_at)}</p></div><strong>{formatMoney(sale.total_cents)}</strong></div><p class="small muted" style="margin:.6rem 0 0">{sale.lines.map((line) => `${productName(line.product_id)} × ${line.quantity}`).join(' · ')}</p></article>{/each}</div>
    {:else}<div class="empty-state"><span class="state-icon"><Icon name="cart" /></span><h3>Sin ventas todavía</h3><p>Las operaciones confirmadas aparecerán aquí.</p></div>{/if}
  </section>
</div>
