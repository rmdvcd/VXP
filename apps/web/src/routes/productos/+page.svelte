<script lang="ts">
  import { preventDefault } from 'svelte/legacy';

  import { onMount } from 'svelte';
  import { goto } from '$app/navigation';
  import { adjustStock, createProduct, deleteProduct, listProductsPage, updateProduct } from '#lib/api.ts';
  import { canManageCatalog, canManageInventory } from '#lib/authz.ts';
  import { availableStock, errorMessage, formatMoney, formatQuantity, isLowStock } from '#lib/format.ts';
  import { parseQuantity, quantityForInput } from '#lib/quantity.ts';
  import { user } from '#lib/session.ts';
  import type { Product, ProductInput } from '#lib/types.ts';
  import { onBranchChange } from '#lib/branchEvents.ts';
  import Icon from '#lib/components/Icon.svelte';
  import Modal from '#lib/components/Modal.svelte';
  import TableTools from '#lib/components/TableTools.svelte';
  import { downloadPromotionalCard } from '#lib/promotionalCard.ts';

  interface ProductForm {
    sku: string;
    codigoBarras: string;
    name: string;
    category: string;
    price_cents: number;
    stockOnHand: number | string;
    lowStockThreshold: number | string;
    expected_revision?: number;
  }

  let products: Product[] = $state([]);
  let totalProducts: number | null = $state(null);
  let loading = $state(true);
  let loadingMore = $state(false);
  let error = $state('');
  let search = $state('');
  let searchTimer: ReturnType<typeof setTimeout> | undefined;
  let showForm = $state(false);
  let editing: Product | null = $state(null);
  let saving = $state(false);
  let stockProduct: Product | null = $state(null);
  let productToRemove: Product | null = $state(null);
  let removing = $state(false);
  let stockDelta = $state(1);
  let stockReason = $state('Ajuste manual');
  let form = $state<ProductForm>(emptyForm());

  let sortAscending = $state(true);
  let showInactive = $state(false);
  let filtered = $derived(products
    .filter((product) => showInactive || product.active)
    .filter((product) => {
      const query = search.trim().toLocaleLowerCase();
      return !query || [product.name, product.sku, product.codigo_barras || '', product.category || '']
        .some((value) => value.toLocaleLowerCase().includes(query));
    })
    .sort((a, b) => sortAscending ? a.name.localeCompare(b.name) : b.name.localeCompare(a.name)));
  let hasMore = $derived(totalProducts === null ? products.length >= 50 : products.length < totalProducts);
  let canEdit = $derived(canManageCatalog($user));
  let canAdjust = $derived(canManageInventory($user));

  function emptyForm(): ProductForm {
    return {
      sku: '', codigoBarras: '', name: '', category: '', price_cents: 0,
      stockOnHand: 0, lowStockThreshold: 3
    };
  }

  onMount(() => {
    void load();
    return onBranchChange(() => { void load(); });
  });

  async function load(): Promise<void> {
    loading = true;
    error = '';
    try {
      const page = await listProductsPage(search, { limit: 50, offset: 0 });
      products = page.items;
      totalProducts = page.total;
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

  async function loadMore(): Promise<void> {
    if (loadingMore || !hasMore) return;
    loadingMore = true;
    error = '';
    try {
      const page = await listProductsPage(search, { limit: 50, offset: products.length });
      products = [...products, ...page.items.filter((item) => !products.some((current) => current.id === item.id))];
      totalProducts = page.total;
    } catch (cause) { error = errorMessage(cause); }
    finally { loadingMore = false; }
  }

  function scheduleSearch(): void {
    if (searchTimer) clearTimeout(searchTimer);
    searchTimer = setTimeout(() => { void load(); }, 250);
  }

  function openCreate(): void {
    if (!canEdit) return;
    editing = null;
    form = emptyForm();
    error = '';
    showForm = true;
  }

  function openEdit(product: Product): void {
    if (!canEdit) return;
    editing = product;
    form = {
      sku: product.sku,
      codigoBarras: product.codigo_barras ?? '',
      name: product.name,
      category: product.category || '',
      price_cents: product.price_cents,
      stockOnHand: quantityForInput(product.stock_on_hand_milesimas),
      lowStockThreshold: quantityForInput(product.low_stock_threshold_milesimas),
      expected_revision: product.revision
    };
    error = '';
    showForm = true;
  }

  function closeForm(): void {
    if (saving) return;
    showForm = false;
    editing = null;
    error = '';
  }

  async function submitProduct(): Promise<void> {
    if (!canEdit) return;
    saving = true;
    error = '';
    try {
      const input: ProductInput = {
        sku: form.sku,
        codigo_barras: form.codigoBarras.trim() || null,
        name: form.name,
        category: form.category.trim() || null,
        price_cents: Number(form.price_cents),
        stock_on_hand_milesimas: parseQuantity(form.stockOnHand),
        low_stock_threshold_milesimas: parseQuantity(form.lowStockThreshold),
        expected_revision: form.expected_revision
      };
      if (!input.sku.trim() || !input.name.trim() || !Number.isSafeInteger(input.price_cents) || input.price_cents < 0 ||
        input.stock_on_hand_milesimas < 0 || input.low_stock_threshold_milesimas < 0) {
        throw new Error('Los datos del producto no son válidos.');
      }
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
    if (!stockProduct || !canAdjust) return;
    saving = true;
    error = '';
    try {
      const delta = parseQuantity(stockDelta);
      if (delta === 0) throw new Error('La cantidad del ajuste no puede ser cero.');
      await adjustStock(stockProduct.id, {
        delta_milesimas: delta,
        reason: stockReason,
        expected_revision: stockProduct.revision
      });
      stockProduct = null;
      await load();
    } catch (cause) {
      error = errorMessage(cause);
    } finally {
      saving = false;
    }
  }

  function requestRemove(product: Product): void {
    if (!canEdit) return;
    productToRemove = product;
    error = '';
  }

  function closeRemove(): void {
    if (removing) return;
    productToRemove = null;
    error = '';
  }

  function closeStock(): void {
    if (saving) return;
    stockProduct = null;
    error = '';
  }

  async function remove(): Promise<void> {
    const product = productToRemove;
    if (!product || !canEdit) return;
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

  function toggleSort(): void { sortAscending = !sortAscending; }
  function toggleInactive(): void { showInactive = !showInactive; }

  async function exportCard(product: Product): Promise<void> {
    error = '';
    try {
      await downloadPromotionalCard({
        name: product.name,
        price: formatMoney(product.price_cents),
        category: product.category,
        sku: product.sku
      });
    } catch (cause) { error = errorMessage(cause); }
  }
</script>

<svelte:head><title>Productos · VXP</title></svelte:head>

<div class="page-header">
  <div><h1>Productos</h1></div>
  <div class="page-actions">{#if canEdit}<button class="button button-primary" type="button" data-detail="advanced" onclick={openCreate}><Icon name="plus" size={18} />Nuevo producto</button>{/if}</div>
</div>

{#if error && !showForm && !stockProduct && !productToRemove}<p class="form-error" role="alert">{error}</p>{/if}
<section class="vxp-card">
  <div class="section-header"><div class="search-box"><Icon name="search" size={18} /><input class="input" type="search" bind:value={search} oninput={scheduleSearch} placeholder="Buscar por nombre, SKU, código de barras o categoría" aria-label="Buscar por nombre, SKU, código de barras o categoría" /></div><div class="row"><span class="badge badge-primary">{filtered.length} resultados</span><TableTools title="Productos" headers={['Producto', 'SKU', 'Precio (centavos)', 'Existencias']} rows={filtered.map((product) => [product.name, product.sku, product.price_cents, availableStock(product)])} filename="vxp-productos" onSort={toggleSort} onFilter={toggleInactive} /></div></div>
  {#if loading}
    <div class="vxp-stack">{#each Array(4) as _}<span class="skeleton" style="height:48px"></span>{/each}</div>
  {:else if filtered.length}
    <div class="table-wrap"><table><thead><tr><th>Producto</th><th>Precio</th><th>Existencias</th><th>Estado</th><th data-detail="complete"><span class="sr-only">Acciones</span></th></tr></thead><tbody>
      {#each filtered as product (product.id)}
        <tr>
          <td data-label="Producto"><strong>{product.name}</strong><small data-detail="advanced">{product.sku}{product.codigo_barras ? ` · ${product.codigo_barras}` : ''}{product.category ? ` · ${product.category}` : ''}</small></td>
          <td data-label="Precio"><strong>{formatMoney(product.price_cents)}</strong></td>
          <td data-label="Existencias"><strong>{formatQuantity(availableStock(product))} uds.</strong><small data-detail="advanced">{formatQuantity(product.stock_reserved_milesimas)} reservadas</small></td>
          <td data-label="Estado"><span class="badge {isLowStock(product) ? 'badge-warning' : 'badge-success'}">{isLowStock(product) ? 'Stock bajo' : 'Disponible'}</span></td>
          <td data-label="Acciones" data-detail="complete"><div class="row" style="justify-content:flex-end"><button class="icon-button" type="button" aria-label={`Exportar ${product.name} como imagen`} title="Tarjeta promocional PNG" onclick={() => exportCard(product)}><Icon name="image" size={17} /></button>{#if canEdit}<button class="icon-button" type="button" aria-label={`Editar ${product.name}`} title="Editar" onclick={() => openEdit(product)}><Icon name="edit" size={17} /></button>{/if}{#if canAdjust}<button class="icon-button" type="button" aria-label={`Ajustar stock de ${product.name}`} title="Ajustar stock" onclick={() => { stockProduct = product; stockDelta = 1; }}><Icon name="plus" size={17} /></button>{/if}{#if canEdit}<button class="icon-button" type="button" aria-label={`Desactivar ${product.name}`} title="Desactivar" onclick={() => requestRemove(product)}><Icon name="archive" size={17} /></button>{/if}</div></td>
        </tr>
      {/each}
    </tbody></table></div>
  {:else}
    <div class="empty-state"><h3>{search ? 'Sin coincidencias' : showInactive ? 'Sin productos' : 'Sin productos activos'}</h3>{#if !search && canEdit}<button class="button button-primary" type="button" onclick={openCreate}>Crear producto</button>{/if}</div>
  {/if}
  {#if hasMore && !loading}<button class="button button-secondary button-full" type="button" disabled={loadingMore} onclick={loadMore}>{loadingMore ? 'Cargando…' : 'Cargar más productos'}</button>{/if}
</section>

{#if showForm}
  <Modal labelledBy="product-form-title" onClose={closeForm}>
    <div class="vxp-modal-header"><div><h2 id="product-form-title">{editing ? editing.name : 'Crear producto'}</h2></div><button class="icon-button" type="button" aria-label="Cerrar" disabled={saving} onclick={closeForm}><Icon name="close" /></button></div>
    {#if error}<p class="form-error" role="alert">{error}</p>{/if}
    <form onsubmit={preventDefault(submitProduct)}>
      <div class="form-grid">
        <div class="field"><label for="product-name">Nombre</label><input id="product-name" bind:value={form.name} required placeholder="Ej. Café molido" /></div>
        <div class="field"><label for="product-sku">SKU</label><input id="product-sku" bind:value={form.sku} required placeholder="Ej. CAFE-001" /></div>
        <div class="field"><label for="product-category">Categoría <span class="muted">(opcional)</span></label><input id="product-category" bind:value={form.category} placeholder="Ej. Bebidas" /></div>
        <div class="field"><label for="product-barcode">Código de barras <span class="muted">(opcional)</span></label><input id="product-barcode" bind:value={form.codigoBarras} placeholder="Ej. 7501234567890" /></div>
        <div class="field"><label for="product-price">Precio (centavos)</label><input id="product-price" type="number" min="0" step="1" bind:value={form.price_cents} required /><span class="field-hint">Ej. 1250 = $12.50</span></div>
        <div class="field"><label for="product-stock">Existencias iniciales</label><input id="product-stock" type="number" min="0" step="0.001" bind:value={form.stockOnHand} required disabled={Boolean(editing)} /><span class="field-hint">Admite hasta tres decimales</span></div>
        <div class="field"><label for="product-threshold">Alerta de stock</label><input id="product-threshold" type="number" min="0" step="0.001" bind:value={form.lowStockThreshold} required /></div>
      </div>
      <div class="vxp-modal-actions"><button class="button button-secondary" type="button" disabled={saving} onclick={closeForm}>Cancelar</button><button class="button button-primary" type="submit" disabled={saving}>{saving ? 'Guardando…' : editing ? 'Guardar cambios' : 'Crear producto'}</button></div>
    </form>
  </Modal>
{/if}

{#if stockProduct}
  <Modal compact labelledBy="stock-title" onClose={closeStock}>
    <div class="vxp-modal-header"><div><h2 id="stock-title">Ajustar {stockProduct.name}</h2></div><button class="icon-button" type="button" aria-label="Cerrar" disabled={saving} onclick={closeStock}><Icon name="close" /></button></div>
    {#if error}<p class="form-error" role="alert">{error}</p>{/if}
    <form onsubmit={preventDefault(submitStock)}>
      <p class="small">Existencias actuales: <strong>{formatQuantity(stockProduct.stock_on_hand_milesimas)}</strong>. Usa un número negativo para salidas o positivo para entradas.</p>
      <div class="form-grid"><div class="field"><label for="stock-delta">Cantidad</label><input id="stock-delta" type="number" step="0.001" bind:value={stockDelta} required /></div><div class="field"><label for="stock-reason">Motivo</label><input id="stock-reason" bind:value={stockReason} required /></div></div>
      <div class="vxp-modal-actions"><button class="button button-secondary" type="button" disabled={saving} onclick={closeStock}>Cancelar</button><button class="button button-primary" type="submit" disabled={saving || stockDelta === 0}>{saving ? 'Registrando…' : 'Registrar movimiento'}</button></div>
    </form>
  </Modal>
{/if}

{#if productToRemove}
  <Modal compact labelledBy="remove-title" describedBy="remove-description" onClose={closeRemove}>
    <div class="vxp-modal-header"><div><h2 id="remove-title">Desactivar {productToRemove.name}</h2></div><button class="icon-button" type="button" aria-label="Cerrar" disabled={removing} onclick={closeRemove}><Icon name="close" /></button></div>
    <p id="remove-description" class="small">El producto dejará de estar disponible para nuevas ventas. Las ventas históricas se conservarán.</p>
    {#if error}<p class="form-error" role="alert">{error}</p>{/if}
    <div class="vxp-modal-actions"><button class="button button-secondary" type="button" disabled={removing} onclick={closeRemove}>Cancelar</button><button class="button button-danger" type="button" disabled={removing} onclick={remove}>{removing ? 'Desactivando…' : 'Desactivar producto'}</button></div>
  </Modal>
{/if}
