<script lang="ts">
  import { onMount } from 'svelte';
  import { goto } from '$app/navigation';
  import { adjustStock, createProduct, deleteProduct, listProducts, updateProduct } from '$lib/api';
  import { availableStock, errorMessage, formatMoney, isLowStock } from '$lib/format';
  import type { Product, ProductInput } from '$lib/types';
  import Icon from '$lib/components/Icon.svelte';
  import Modal from '$lib/components/Modal.svelte';

  let products: Product[] = [];
  let loading = true;
  let error = '';
  let search = '';
  let showForm = false;
  let editing: Product | null = null;
  let saving = false;
  let stockProduct: Product | null = null;
  let productToRemove: Product | null = null;
  let removing = false;
  let stockDelta = 1;
  let stockReason = 'Ajuste manual';
  let form = emptyForm();

  $: filtered = products.filter((product) => `${product.name} ${product.sku} ${product.category || ''}`.toLowerCase().includes(search.toLowerCase()));

  function emptyForm(): ProductInput {
    return { sku: '', name: '', category: '', price_cents: 0, stock_on_hand: 0, low_stock_threshold: 3 };
  }

  onMount(() => { void load(); });

  async function load(): Promise<void> {
    loading = true;
    error = '';
    try {
      products = await listProducts();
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

  function openCreate(): void {
    editing = null;
    form = emptyForm();
    showForm = true;
  }

  function openEdit(product: Product): void {
    editing = product;
    form = { sku: product.sku, name: product.name, category: product.category || '', price_cents: product.price_cents, stock_on_hand: product.stock_on_hand, low_stock_threshold: product.low_stock_threshold, expected_revision: product.revision };
    showForm = true;
  }

  async function submitProduct(): Promise<void> {
    saving = true;
    error = '';
    try {
      const input: ProductInput = { ...form, price_cents: Number(form.price_cents), stock_on_hand: Number(form.stock_on_hand), low_stock_threshold: Number(form.low_stock_threshold) };
      if (editing) await updateProduct(editing.id, input);
      else await createProduct(input);
      showForm = false;
      await load();
    } catch (cause) {
      error = errorMessage(cause);
    } finally {
      saving = false;
    }
  }

  async function submitStock(): Promise<void> {
    if (!stockProduct) return;
    saving = true;
    error = '';
    try {
      await adjustStock(stockProduct.id, { delta: Number(stockDelta), reason: stockReason, expected_revision: stockProduct.revision });
      stockProduct = null;
      await load();
    } catch (cause) {
      error = errorMessage(cause);
    } finally {
      saving = false;
    }
  }

  function requestRemove(product: Product): void {
    productToRemove = product;
    error = '';
  }

  function closeRemove(): void {
    if (!removing) productToRemove = null;
  }

  async function remove(): Promise<void> {
    const product = productToRemove;
    if (!product) return;
    removing = true;
    error = '';
    try {
      await deleteProduct(product.id, product.revision);
      productToRemove = null;
      await load();
    } catch (cause) {
      error = errorMessage(cause);
    } finally {
      removing = false;
    }
  }
</script>

<svelte:head><title>Productos · VXP</title></svelte:head>

<div class="page-header">
  <div><p class="eyebrow">Catálogo</p><h1>Productos e existencias</h1><p>Gestiona tu catálogo, precios y movimientos de inventario desde un solo lugar.</p></div>
  <div class="page-actions"><button class="button button-primary" type="button" on:click={openCreate}><Icon name="plus" size={18} />Nuevo producto</button></div>
</div>

{#if error && !showForm && !stockProduct && !productToRemove}<p class="form-error" role="alert">{error}</p>{/if}
<section class="vxp-card">
  <div class="section-header"><div class="search-box"><Icon name="search" size={18} /><input class="input" type="search" bind:value={search} placeholder="Buscar productos" aria-label="Buscar por nombre, SKU o categoría" /></div><span class="badge badge-primary">{filtered.length} resultados</span></div>
  {#if loading}
    <div class="vxp-stack">{#each Array(4) as _}<span class="skeleton" style="height:48px"></span>{/each}</div>
  {:else if filtered.length}
    <div class="table-wrap"><table><thead><tr><th>Producto</th><th>Precio</th><th>Existencias</th><th>Estado</th><th><span class="sr-only">Acciones</span></th></tr></thead><tbody>
      {#each filtered as product (product.id)}
        <tr>
          <td data-label="Producto"><strong>{product.name}</strong><small>{product.sku}{product.category ? ` · ${product.category}` : ''}</small></td>
          <td data-label="Precio">{formatMoney(product.price_cents)}</td>
          <td data-label="Existencias"><strong>{availableStock(product)} uds.</strong><small>{product.stock_reserved} reservadas</small></td>
          <td data-label="Estado"><span class="badge {isLowStock(product) ? 'badge-warning' : 'badge-success'}">{isLowStock(product) ? 'Stock bajo' : 'Disponible'}</span></td>
          <td data-label="Acciones"><div class="row" style="justify-content:flex-end"><button class="icon-button" type="button" aria-label={`Editar ${product.name}`} title="Editar" on:click={() => openEdit(product)}><Icon name="edit" size={17} /></button><button class="icon-button" type="button" aria-label={`Ajustar stock de ${product.name}`} title="Ajustar stock" on:click={() => { stockProduct = product; stockDelta = 1; }}><Icon name="plus" size={17} /></button><button class="icon-button" type="button" aria-label={`Desactivar ${product.name}`} title="Desactivar" on:click={() => requestRemove(product)}><Icon name="trash" size={17} /></button></div></td>
        </tr>
      {/each}
    </tbody></table></div>
  {:else}
    <div class="empty-state"><span class="state-icon"><Icon name="box" /></span><h3>{search ? 'No hay coincidencias' : 'Tu catálogo está listo para empezar'}</h3><p>{search ? 'Prueba con otro nombre o SKU.' : 'Crea tu primer producto para controlar precios y existencias.'}</p>{#if !search}<button class="button button-primary" type="button" on:click={openCreate}>Crear producto</button>{/if}</div>
  {/if}
</section>

{#if showForm}
  <Modal labelledBy="product-form-title" on:close={() => (showForm = false)}>
    <div class="vxp-modal-header"><div><p class="eyebrow">{editing ? 'Editar registro' : 'Nuevo registro'}</p><h2 id="product-form-title">{editing ? editing.name : 'Crear producto'}</h2></div><button class="icon-button" type="button" aria-label="Cerrar" on:click={() => (showForm = false)}><Icon name="close" /></button></div>
    {#if error}<p class="form-error" role="alert">{error}</p>{/if}
    <form on:submit|preventDefault={submitProduct}>
      <div class="form-grid">
        <div class="field"><label for="product-name">Nombre</label><input id="product-name" bind:value={form.name} required placeholder="Ej. Café molido" /></div>
        <div class="field"><label for="product-sku">SKU</label><input id="product-sku" bind:value={form.sku} required placeholder="Ej. CAFE-001" /></div>
        <div class="field field-full"><label for="product-category">Categoría <span class="muted">(opcional)</span></label><input id="product-category" bind:value={form.category} placeholder="Ej. Bebidas" /></div>
        <div class="field"><label for="product-price">Precio (centavos)</label><input id="product-price" type="number" min="0" step="1" bind:value={form.price_cents} required /><span class="field-hint">Ej. 1250 = $12.50</span></div>
        <div class="field"><label for="product-stock">Existencias iniciales</label><input id="product-stock" type="number" min="0" step="1" bind:value={form.stock_on_hand} required disabled={Boolean(editing)} /></div>
        <div class="field"><label for="product-threshold">Alerta de stock</label><input id="product-threshold" type="number" min="0" step="1" bind:value={form.low_stock_threshold} required /></div>
      </div>
      <div class="vxp-modal-actions"><button class="button button-secondary" type="button" on:click={() => (showForm = false)}>Cancelar</button><button class="button button-primary" type="submit" disabled={saving}>{saving ? 'Guardando…' : editing ? 'Guardar cambios' : 'Crear producto'}</button></div>
    </form>
  </Modal>
{/if}

{#if stockProduct}
  <Modal compact labelledBy="stock-title" on:close={() => (stockProduct = null)}>
    <div class="vxp-modal-header"><div><p class="eyebrow">Movimiento de inventario</p><h2 id="stock-title">Ajustar {stockProduct.name}</h2></div><button class="icon-button" type="button" aria-label="Cerrar" on:click={() => (stockProduct = null)}><Icon name="close" /></button></div>
    {#if error}<p class="form-error" role="alert">{error}</p>{/if}
    <form on:submit|preventDefault={submitStock}>
      <p class="small">Existencias actuales: <strong>{stockProduct.stock_on_hand}</strong>. Usa un número negativo para salidas o positivo para entradas.</p>
      <div class="form-grid"><div class="field"><label for="stock-delta">Cantidad</label><input id="stock-delta" type="number" step="1" bind:value={stockDelta} required /></div><div class="field"><label for="stock-reason">Motivo</label><input id="stock-reason" bind:value={stockReason} required /></div></div>
      <div class="vxp-modal-actions"><button class="button button-secondary" type="button" on:click={() => (stockProduct = null)}>Cancelar</button><button class="button button-primary" type="submit" disabled={saving || stockDelta === 0}>{saving ? 'Registrando…' : 'Registrar movimiento'}</button></div>
    </form>
  </Modal>
{/if}

{#if productToRemove}
  <Modal compact labelledBy="remove-title" describedBy="remove-description" on:close={closeRemove}>
    <div class="vxp-modal-header"><div><p class="eyebrow">Cambiar estado del catálogo</p><h2 id="remove-title">Desactivar {productToRemove.name}</h2></div><button class="icon-button" type="button" aria-label="Cerrar" disabled={removing} on:click={closeRemove}><Icon name="close" /></button></div>
    <p id="remove-description" class="small">El producto dejará de estar disponible para nuevas ventas. Las ventas históricas se conservarán.</p>
    {#if error}<p class="form-error" role="alert">{error}</p>{/if}
    <div class="vxp-modal-actions"><button class="button button-secondary" type="button" disabled={removing} on:click={closeRemove}>Cancelar</button><button class="button button-danger" type="button" disabled={removing} on:click={remove}>{removing ? 'Desactivando…' : 'Desactivar producto'}</button></div>
  </Modal>
{/if}
