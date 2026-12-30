<script lang="ts">
  import { onMount } from 'svelte';
  import { goto } from '$app/navigation';
  import { page } from '$app/state';
  import { getSummary, listProducts, listSales } from '#lib/api.ts';
  import { canManageCatalog, canManageSales, canManageUsers, canMonitor } from '#lib/authz.ts';
  import { appMode, resolveAppMode } from '#lib/appMode.ts';
  import { availableStock, errorMessage, formatDate, formatDay, formatMoney, formatQuantity, isLowStock } from '#lib/format.ts';
  import type { Product, Sale, Summary } from '#lib/types.ts';
  import { user } from '#lib/session.ts';
  import { isSaleCancelled } from '#lib/offline.ts';
  import { onBranchChange } from '#lib/branchEvents.ts';
  import Icon from '#lib/components/Icon.svelte';
  import SalesChart from '#lib/components/SalesChart.svelte';
  import ManagementDashboard from '#lib/components/ManagementDashboard.svelte';

  let desktop = $derived(resolveAppMode(page.url.search, $appMode) === 'desktop');
  let summary: Summary | null = $state(null);
  let products: Product[] = $state([]);
  let sales: Sale[] = $state([]);
  let loading = $state(true);
  let error = $state('');


  onMount(() => {
    if (!desktop && canViewCommercial) void load();
    else loading = false;
    return onBranchChange(() => { if (!desktop && canViewCommercial) void load(); });
  });

  function lastSevenDays(salesToGroup: Sale[]): { label: string; total: number }[] {
    return Array.from({ length: 7 }, (_, index) => {
      const date = new Date();
      date.setUTCHours(0, 0, 0, 0);
      date.setUTCDate(date.getUTCDate() - (6 - index));
      const next = new Date(date);
      next.setUTCDate(next.getUTCDate() + 1);
      const total = salesToGroup.filter((sale) => {
        if (isSaleCancelled(sale.id)) return false;
        const created = new Date(sale.created_at);
        return created >= date && created < next;
      }).reduce((sum, sale) => sum + sale.total_cents, 0);
      return { label: formatDay(date.toISOString().slice(0, 10)), total };
    });
  }

  async function load(): Promise<void> {
    if (desktop || !canViewCommercial) { loading = false; return; }
    loading = true;
    error = '';
    try {
      [summary, products, sales] = await Promise.all([getSummary(), listProducts(), listSales()]);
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
  // El panel muestra todas las filas cargadas; no recorta datos sin aviso.
  let recentSales = $derived(sales);
  let lowStock = $derived(products.filter(isLowStock));
  let canWrite = $derived(canManageSales($user));
  let canViewReports = $derived(canMonitor($user));
  let canViewCommercial = $derived(canManageCatalog($user) || canWrite || canViewReports);
  let canViewSales = $derived(canWrite || canViewReports);
  let chartDays = $derived(lastSevenDays(sales));
</script>

<svelte:head><title>{desktop ? 'Gestión · VXP Desktop' : 'Panel · VXP'}</title></svelte:head>

{#if desktop}
  <ManagementDashboard />
{:else}
<div class="page-header">
  <div><h1>Panel</h1></div>
  <div class="page-actions">
    {#if canViewReports}<a class="button button-secondary" href="/reportes"><Icon name="chart" size={18} />Ver reportes</a>{/if}
    {#if canWrite}<a class="button button-primary" href="/ventas"><Icon name="plus" size={18} />Nueva venta</a>{/if}
  </div>
</div>

{#if canManageUsers($user)}
  <section class="vxp-card" aria-labelledby="admin-panel-title">
    <div class="section-header"><div><h2 id="admin-panel-title">Administración</h2><span class="small muted">Usuarios, sucursales y configuración</span></div></div>
    <div class="row">
      <a class="button button-secondary" href="/usuarios">Usuarios y permisos</a>
      <a class="button button-secondary" href="/ajustes">Ajustes y respaldos</a>
    </div>
  </section>
{/if}

{#if error}
  <div class="state-card vxp-card"><h2>Error</h2><p>{error}</p><button class="button button-primary" type="button" onclick={load}>Reintentar</button></div>
{:else if loading}
  <div class="stats-grid">{#each Array(4) as _}<div class="vxp-card stat-card"><span class="skeleton"></span></div>{/each}</div>
{:else if summary}
  <section class="stats-grid" aria-label="Indicadores">
    <article class="vxp-card stat-card stat-card-featured"><span class="stat-label">Productos</span><strong class="stat-value">{summary.products}</strong></article>
    <article class="vxp-card stat-card"><span class="stat-label">Ventas de hoy</span><strong class="stat-value">{summary.sales_today}</strong></article>
    <article class="vxp-card stat-card"><span class="stat-label">Ingresos de hoy</span><strong class="stat-value">{formatMoney(summary.revenue_today_cents)}</strong></article>
    <article class="vxp-card stat-card stat-card-featured"><span class="stat-label">Stock bajo</span><strong class="stat-value">{summary.low_stock}</strong></article>
  </section>

  {#if canViewReports}
    <section class="vxp-card dashboard-chart-card">
      <div class="section-header">
        <div><h2>Resumen de ventas</h2><span class="small muted">Últimos 7 días</span></div>
        <a href="/reportes">Ver reportes</a>
      </div>
      <SalesChart days={chartDays} chartId="dashboard-revenue" />
    </section>
  {/if}

  <div class="dashboard-grid">
    {#if canViewSales}
    <section class="vxp-card">
      <div class="section-header"><h2>Ventas</h2><a href="/ventas">Ver todas</a></div>
      {#if recentSales.length}
        <div class="table-wrap"><table><thead><tr><th>Venta</th><th>Fecha</th><th>Líneas</th><th>Total</th></tr></thead><tbody>
          {#each recentSales as sale (sale.id)}<tr><td data-label="Venta"><strong class="sale-id" title={sale.id}>#{sale.id}</strong></td><td data-label="Fecha">{formatDate(sale.created_at)}</td><td data-label="Líneas">{sale.lines.length}</td><td data-label="Total"><strong>{formatMoney(sale.total_cents)}</strong></td></tr>{/each}
        </tbody></table></div>
      {:else}
        <div class="empty-state"><h3>Sin ventas</h3>{#if canWrite}<a class="button button-primary" href="/ventas">Registrar venta</a>{/if}</div>
      {/if}
    </section>
    {/if}

    <div class="vxp-stack">
      <section class="vxp-card">
        <div class="section-header"><h2>Stock bajo</h2><a href="/productos">Ver productos</a></div>
        {#if lowStock.length}
          <div class="vxp-stack">{#each lowStock as product (product.id)}<a class="row-between" href="/productos" style="color:inherit"><span class="product-line"><strong>{product.name}</strong><small class="muted">{product.sku}</small></span><span class="badge badge-warning">{formatQuantity(availableStock(product))} uds.</span></a>{/each}</div>
        {:else}<p>Sin alertas</p>{/if}
      </section>
      <section class="vxp-card vxp-card-flat"><span class="stat-label">Valor del inventario</span><strong class="stat-value">{formatMoney(summary.inventory_value_cents)}</strong></section>
    </div>
  </div>
{/if}
{/if}
