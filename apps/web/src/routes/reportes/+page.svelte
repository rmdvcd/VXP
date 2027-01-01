<script lang="ts">
  import { preventDefault } from 'svelte/legacy';

  import { onMount } from 'svelte';
  import { goto } from '$app/navigation';
  import { downloadCsv, downloadJson, getAdvancedReport, getLowStock, getSummary, listSales } from '#lib/api.ts';
  import { hasCapability } from '#lib/authz.ts';
  import { availableStock, errorMessage, formatDate, formatDay, formatMoney, formatQuantity } from '#lib/format.ts';
  import { user } from '#lib/session.ts';
  import { isSaleCancelled } from '#lib/offline.ts';
  import type { AdvancedReport, Product, Sale, Summary } from '#lib/types.ts';
  import { onBranchChange } from '#lib/branchEvents.ts';
  import Feedback from '#lib/components/Feedback.svelte';
  import PageHeader from '#lib/components/PageHeader.svelte';
  import TableTools from '#lib/components/TableTools.svelte';

  let summary: Summary | null = $state(null);
  let lowStock: Product[] = $state([]);
  let sales: Sale[] = $state([]);
  let advanced: AdvancedReport | null = $state(null);
  let loading = $state(true);
  let error = $state('');
  let canExportProducts = $derived(hasCapability($user, 'inventory_read'));
  let canExportSales = $derived(hasCapability($user, 'movements_read'));
  let sortNewest = $state(true);
  let hideEmptySales = $state(true);
  let from = $state(isoDay(new Date(Date.now() - 29 * 86_400_000)));
  let to = $state(isoDay(new Date()));


  function isoDay(date: Date): string { return date.toISOString().slice(0, 10); }

  onMount(() => {
    void load();
    return onBranchChange(() => { void load(); });
  });

  function selectedRange(): { start: number; end: number } | null {
    const start = Date.parse(`${from}T00:00:00Z`);
    const end = Date.parse(`${to}T00:00:00Z`) + 86_400_000;
    if (!Number.isFinite(start) || !Number.isFinite(end) || start >= end) return null;
    return { start, end };
  }

  async function load(): Promise<void> {
    loading = true;
    error = '';
    try {
      // El reporte agregado usa exactamente el mismo rango visible en el form.
      const range = selectedRange();
      const advancedRequest = range
        ? getAdvancedReport(range.start, range.end).catch(() => null)
        : Promise.resolve(null);
      [summary, lowStock, sales, advanced] = await Promise.all([getSummary(), getLowStock(), listSales(), advancedRequest]);
    } catch (cause) {
      if (cause instanceof Error && 'status' in cause && cause.status === 401) await goto('/acceso');
      else error = errorMessage(cause);
    } finally { loading = false; }
  }

  function daysForSelectedRange(salesToGroup: Sale[]): { label: string; total: number }[] {
    const range = selectedRange();
    if (!range) return [];
    const totals = new Map<string, number>();
    for (const sale of salesToGroup) {
      if (isSaleCancelled(sale.id)) continue;
      const created = Date.parse(sale.created_at);
      if (!Number.isFinite(created) || created < range.start || created >= range.end) continue;
      const day = new Date(created).toISOString().slice(0, 10);
      totals.set(day, (totals.get(day) || 0) + sale.total_cents);
    }
    return [...totals.entries()]
      .sort(([left], [right]) => left.localeCompare(right))
      .map(([day, total]) => ({ label: formatDay(day), total }));
  }

  async function applyRange(): Promise<void> {
    const range = selectedRange();
    if (!range) { error = 'Selecciona un rango de fechas válido.'; return; }
    error = '';
    try { advanced = await getAdvancedReport(range.start, range.end); }
    catch (cause) { error = errorMessage(cause); }
  }

  async function exportData(kind: 'products' | 'sales', format: 'csv' | 'json'): Promise<void> {
    error = '';
    try {
      if (format === 'csv') await downloadCsv(kind);
      else await downloadJson(kind);
    } catch (cause) {
      if (cause instanceof Error && 'status' in cause && cause.status === 401) await goto('/acceso');
      else error = errorMessage(cause);
    }
  }

  function toggleSort(): void { sortNewest = !sortNewest; }
  function toggleEmptySales(): void { hideEmptySales = !hideEmptySales; }
  function chartDays(report: AdvancedReport | null, fallback: { label: string; total: number }[]): { label: string; total: number }[] {
    if (report && report.days.length > 0) {
      return report.days.map((day) => ({ label: formatDay(day.day), total: day.total_cents }));
    }
    return fallback;
  }

  let visibleSales = $derived(sales
    .filter((sale) => !hideEmptySales || sale.lines.length > 0)
    .sort((a, b) => sortNewest ? b.created_at.localeCompare(a.created_at) : a.created_at.localeCompare(b.created_at)));
  let fallbackDays = $derived(daysForSelectedRange(sales));
  let days = $derived(chartDays(advanced, fallbackDays));
  let maxRevenue = $derived(Math.max(...days.map((day) => day.total), 1));
  let chartLabel = $derived(days.map((day) => `${day.label}: ${formatMoney(day.total)}`).join(', '));
</script>

<svelte:head><title>Reportes · VXP</title></svelte:head>

<PageHeader title="Reportes">
  <TableTools title="Reporte de ventas" headers={['Venta', 'Fecha', 'Líneas', 'Total']} rows={visibleSales.map((sale) => [sale.id, sale.created_at, sale.lines.length, sale.total_cents])} filename="vxp-reporte-ventas" onSort={toggleSort} onFilter={toggleEmptySales} />
</PageHeader>
<div class="page-actions" aria-label="Exportar productos y ventas">
  {#if canExportProducts}
    <button class="button button-secondary" type="button" onclick={() => void exportData('products', 'csv')}>Productos CSV</button>
    <button class="button button-secondary" type="button" onclick={() => void exportData('products', 'json')}>Productos JSON</button>
  {/if}
  {#if canExportSales}
    <button class="button button-secondary" type="button" onclick={() => void exportData('sales', 'csv')}>Ventas CSV</button>
    <button class="button button-secondary" type="button" onclick={() => void exportData('sales', 'json')}>Ventas JSON</button>
  {/if}
</div>
<Feedback {error} />

{#if loading}<div class="stats-grid">{#each Array(4) as _}<span class="skeleton" style="height:120px"></span>{/each}</div>{:else if summary}
  <section class="stats-grid" aria-label="Resumen de reportes">
    <article class="vxp-card stat-card"><span class="stat-label">Ingresos de hoy</span><strong class="stat-value">{formatMoney(summary.revenue_today_cents)}</strong><span class="stat-note">{summary.sales_today} ventas registradas</span></article>
    <article class="vxp-card stat-card"><span class="stat-label">Valor de inventario</span><strong class="stat-value">{formatMoney(summary.inventory_value_cents)}</strong><span class="stat-note">{summary.products} productos activos</span></article>
    <article class="vxp-card stat-card"><span class="stat-label">Alertas activas</span><strong class="stat-value">{summary.low_stock}</strong><span class="stat-note">Productos con stock bajo</span></article>
    <article class="vxp-card stat-card"><span class="stat-label">Operaciones</span><strong class="stat-value">{sales.length}</strong><span class="stat-note">Ventas en el historial</span></article>
  </section>

  <section class="vxp-card" data-detail="advanced" style="margin-bottom:1.25rem"><div class="section-header"><div><h2>Rango de ventas</h2></div>{#if advanced}<span class="badge badge-primary">{advanced.sales_count} ventas</span>{/if}</div>
    <form class="row" onsubmit={preventDefault(applyRange)}><div class="field"><label for="report-from">Desde</label><input id="report-from" type="date" bind:value={from} required /></div><div class="field"><label for="report-to">Hasta</label><input id="report-to" type="date" bind:value={to} required /></div><button class="button button-secondary" type="submit">Aplicar rango</button></form>
    {#if advanced}<div class="stats-grid" style="margin:1rem 0 0"><article class="vxp-card stat-card"><span class="stat-label">Total del rango</span><strong class="stat-value">{formatMoney(advanced.total_cents)}</strong></article><article class="vxp-card stat-card"><span class="stat-label">Ticket medio</span><strong class="stat-value">{formatMoney(advanced.average_ticket_cents)}</strong></article></div>{/if}
  </section>

  <div class="dashboard-grid">
    <section class="vxp-card" data-detail="advanced"><div class="section-header"><div><h2>Ingresos por día</h2></div></div><div class="chart" role="img" aria-label={`Ingresos del rango seleccionado: ${chartLabel || 'sin datos'}`}>{#if days.length}{#each days as day}<div class="chart-bar-wrap"><div class="chart-bar" style={`height:${Math.max(4, (day.total / maxRevenue) * 140)}px`} title={formatMoney(day.total)}></div><span class="chart-label">{day.label}<br />{formatMoney(day.total)}</span></div>{/each}{:else}<p class="small">Sin ventas en el rango seleccionado.</p>{/if}</div></section>
    {#if lowStock.length}<section class="vxp-card" data-detail="advanced"><div class="section-header"><div><h2>Stock bajo</h2></div><span class="badge badge-warning">{lowStock.length}</span></div><div class="table-wrap"><table><tbody>{#each lowStock as product (product.id)}<tr><td data-label="Producto"><strong>{product.name}</strong><small>{product.sku}</small></td><td data-label="Disponible"><span class="badge badge-warning">{formatQuantity(availableStock(product))} uds.</span></td></tr>{/each}</tbody></table></div></section>{/if}
  </div>

  {#if advanced?.top_products.length}<section class="vxp-card" data-detail="complete" style="margin-top:1.25rem"><div class="section-header"><div><h2>Productos más vendidos</h2></div></div><div class="table-wrap"><table><thead><tr><th>Producto</th><th>Cantidad</th><th>Total</th></tr></thead><tbody>{#each advanced.top_products as product (product.product_id)}<tr><td data-label="Producto"><strong>{product.product_name}</strong></td><td data-label="Cantidad">{formatQuantity(product.quantity_milesimas)}</td><td data-label="Total"><strong>{formatMoney(product.total_cents)}</strong></td></tr>{/each}</tbody></table></div></section>{/if}
{/if}
