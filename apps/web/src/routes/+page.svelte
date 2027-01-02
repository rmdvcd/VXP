<script lang="ts">
  import { onMount } from 'svelte';
  import { goto } from '$app/navigation';
  import { getAdvancedReport, getSaleDetail, getSummary, listProducts, listSales } from '#lib/api.ts';
  import { canManageSales, canManageUsers, canMonitor, canReadCommercial } from '#lib/authz.ts';
  import { buildDashboardModel, type DashboardSale } from '#lib/dashboard.ts';
  import { errorMessage, formatMoney, isLowStock } from '#lib/format.ts';
  import { onBranchChange } from '#lib/branchEvents.ts';
  import { user } from '#lib/session.ts';
  import type { AdvancedReport, Product, Sale, Summary } from '#lib/types.ts';
  import BusinessDashboard from '#lib/components/BusinessDashboard.svelte';
  import Icon from '#lib/components/Icon.svelte';
  import PageHeader from '#lib/components/PageHeader.svelte';

  let summary = $state<Summary | null>(null);
  let products: Product[] = $state([]);
  let sales: DashboardSale[] = $state([]);
  let advanced: AdvancedReport | null = $state(null);
  let loading = $state(true);
  let error = $state('');
  let periodDays = $state(30);
  let referenceTime = $state(Date.now());

  let canWrite = $derived(canManageSales($user));
  let canViewReports = $derived(canMonitor($user));
  let canViewCatalog = $derived(canReadCommercial($user));
  let canViewCommercial = $derived(canReadCommercial($user));
  let canViewAdmin = $derived(canManageUsers($user));
  let lowStock = $derived(products.filter((product) => product.active && isLowStock(product)));
  let model = $derived(buildDashboardModel(sales, products, periodDays, referenceTime, advanced));
  let todayRevenue = $derived(summary?.revenue_today_cents ?? 0);

  function unauthorized(cause: unknown): boolean {
    return cause instanceof Error && 'status' in cause && cause.status === 401;
  }

  function periodRange(end = Date.now()): { from: number; to: number } {
    // La API usa `from <= fecha < to`; el modelo usa el mismo extremo.
    return { from: end - periodDays * 86_400_000, to: end + 1 };
  }

  async function loadAdvanced(): Promise<void> {
    referenceTime = Date.now();
    const range = periodRange(referenceTime);
    advanced = await getAdvancedReport(range.from, range.to).catch(() => null);
  }

  async function load(): Promise<void> {
    if (!canViewCommercial) { loading = false; return; }
    loading = true;
    error = '';
    referenceTime = Date.now();
    const range = periodRange(referenceTime);
    try {
      const [summaryResult, productsResult, salesResult, advancedResult] = await Promise.allSettled([
        getSummary(),
        listProducts(),
        canReadCommercial($user) ? listSales() : Promise.resolve([] as Sale[]),
        getAdvancedReport(range.from, range.to).catch(() => null)
      ]);
      if ([summaryResult, productsResult, salesResult].some((result) => result.status === 'rejected' && unauthorized(result.reason))) {
        await goto('/acceso');
        return;
      }
      summary = summaryResult.status === 'fulfilled' ? summaryResult.value : null;
      products = productsResult.status === 'fulfilled' ? productsResult.value : [];
      advanced = advancedResult.status === 'fulfilled' ? advancedResult.value : null;
      const saleItems = (salesResult.status === 'fulfilled' ? salesResult.value : []).filter((sale) => {
        const createdAt = Date.parse(sale.created_at);
        return Number.isFinite(createdAt) && createdAt >= range.from && createdAt <= range.to;
      });
      const details = await Promise.all(saleItems.map(async (sale): Promise<DashboardSale | null> => {
        try { return await getSaleDetail(sale.id) as DashboardSale; }
        catch { return null; }
      }));
      const incompleteDetails = details.some((detail) => detail === null);
      // No convertimos una venta sin metadatos en una operación completada.
      // Si falta algún detalle, el agregado del mismo rango es la fuente válida.
      sales = incompleteDetails ? [] : details as DashboardSale[];
      if (incompleteDetails && !advanced) {
        error = 'No se pudieron cargar todos los detalles de ventas. Inténtalo de nuevo.';
      } else if ([summaryResult, productsResult, salesResult].every((result) => result.status === 'rejected')) {
        error = 'No se pudieron cargar los datos del panel. Inténtalo de nuevo.';
      }
    } catch (cause) {
      error = errorMessage(cause);
    } finally { loading = false; }
  }

  onMount(() => {
    void load();
    return onBranchChange(() => { void load(); });
  });
</script>

<svelte:head><title>Panel · VXP</title></svelte:head>

<PageHeader title="Panel" />

{#if canViewAdmin}
  <section class="vxp-card admin-panel" data-detail="complete" aria-labelledby="admin-panel-title">
    <div class="section-header"><div><h2 id="admin-panel-title">Administración</h2><span class="small muted">Usuarios, sucursales y configuración</span></div></div>
    <div class="row"><a class="button button-secondary" href="/usuarios">Usuarios y permisos</a><a class="button button-secondary" href="/ajustes">Ajustes y respaldos</a></div>
  </section>
{/if}

{#if error}<div class="state-card vxp-card" role="alert"><h2>No se pudo cargar</h2><p>{error}</p><button class="button button-primary" type="button" onclick={load}>Reintentar</button></div>
{:else if loading}<div class="stats-grid" aria-busy="true">{#each Array(4) as _}<div class="vxp-card stat-card"><span class="skeleton"></span></div>{/each}</div>
{:else if canViewCommercial}
  <section class="vxp-card quick-actions" aria-labelledby="quick-actions-title">
    <div class="section-header"><div><h2 id="quick-actions-title">Acciones rápidas</h2><span class="small muted">Accesos a las operaciones frecuentes</span></div></div>
    <div class="row">
      {#if canWrite}<a class="button button-primary" href="/ventas"><Icon name="cart" size={18} />Registrar venta</a>{/if}
      {#if canViewCatalog}<a class="button button-secondary" href="/inventario"><Icon name="inventory" size={18} />Inventario</a>{/if}
      {#if canViewReports}<a class="button button-secondary" href="/reportes"><Icon name="chart" size={18} />Reportes</a>{/if}
    </div>
  </section>

  <div class="period-bar">
    <label for="dashboard-period">Período del dashboard</label>
    <select id="dashboard-period" bind:value={periodDays} onchange={loadAdvanced}>
      <option value={7}>7 días</option><option value={30}>30 días</option><option value={90}>90 días</option><option value={365}>365 días</option>
    </select>
    <span class="small muted">Los importes se actualizan con la moneda seleccionada.</span>
  </div>

  <section class="stats-grid" aria-label="Resumen del período">
    {#if model.salesCount > 0 || model.salesByDay.length}
      <article class="vxp-card stat-card"><span class="stat-label">Ventas del período</span><strong class="stat-value">{model.salesCount}</strong><span class="stat-note">Operaciones no canceladas</span></article>
      <article class="vxp-card stat-card stat-card-featured"><span class="stat-label">Ingresos del período</span><strong class="stat-value">{formatMoney(model.revenue)}</strong><span class="stat-note">Período seleccionado</span></article>
    {/if}
    {#if summary && (model.salesCount === 0 && !model.salesByDay.length)}<article class="vxp-card stat-card"><span class="stat-label">Resumen de hoy</span><strong class="stat-value">{summary.sales_today} ventas</strong><span class="stat-note">{formatMoney(todayRevenue)} · no se mezcla con el período</span></article>{/if}
    {#if model.profitByDay.length && !model.profitEstimated}<article class="vxp-card stat-card"><span class="stat-label">Ganancia estimada</span><strong class="stat-value">{formatMoney(model.profit)}</strong><span class="stat-note">Venta menos costo estándar</span></article>{/if}
    {#if model.inventoryValue > 0}<article class="vxp-card stat-card"><span class="stat-label">Valor de inventario</span><strong class="stat-value">{formatMoney(model.inventoryValue)}</strong><span class="stat-note">Productos activos con existencias</span></article>{/if}
  </section>

  {#if model.salesCount || model.salesByDay.length || model.inventory.length || model.inventoryValue > 0 || model.payments.length || model.profitByDay.length || model.recent.length || model.mostSold.length || model.customers.length || model.employees.length}
    <BusinessDashboard {model} />
  {:else}
    <div class="empty-state vxp-card"><Icon name="chart" size={28} /><h2>Todavía no hay datos para este período</h2><p>Cuando registres operaciones, aquí aparecerán el resumen y las gráficas.</p>{#if canWrite}<a class="button button-primary" href="/ventas">Registrar la primera venta</a>{/if}</div>
  {/if}

  {#if lowStock.length}
    <section class="vxp-card low-stock" data-detail="advanced" aria-labelledby="low-stock-title">
      <div class="section-header"><div><h2 id="low-stock-title">Stock bajo</h2><span class="small muted">Solo productos activos con alertas</span></div><a href="/inventario">Ver inventario</a></div>
      <div class="row">{#each lowStock as product (product.id)}<span class="badge badge-warning">{product.name}: {product.stock_on_hand_milesimas - product.stock_reserved_milesimas} uds.</span>{/each}</div>
    </section>
  {/if}
{/if}

<style>
  .admin-panel, .quick-actions { margin-bottom: 1rem; }
  .period-bar { display: flex; align-items: center; flex-wrap: wrap; gap: .5rem; margin: 0 0 1rem; }
  .period-bar label { font-size: .82rem; font-weight: 600; }
  .period-bar select { min-height: 40px; padding: .35rem .55rem; color: var(--text); background: var(--surface); border: 1px solid var(--border); border-radius: .5rem; }
  .low-stock { margin-top: 1rem; }
</style>
