<script lang="ts">
  import { onMount } from 'svelte';
  import { goto } from '$app/navigation';
  import { downloadCsv, downloadJson, getAdvancedReport, getLowStock, getSummary, listSales } from '$lib/api';
  import { availableStock, errorMessage, formatDate, formatDay, formatMoney } from '$lib/format';
  import { isSaleCancelled } from '$lib/offline';
  import type { AdvancedReport, Product, Sale, Summary } from '$lib/types';
  import Icon from '$lib/components/Icon.svelte';
  import Feedback from '$lib/components/Feedback.svelte';
  import PageHeader from '$lib/components/PageHeader.svelte';

  let summary: Summary | null = null;
  let lowStock: Product[] = [];
  let sales: Sale[] = [];
  let advanced: AdvancedReport | null = null;
  let loading = true;
  let error = '';
  let exporting = '';
  let from = isoDay(new Date(Date.now() - 29 * 86_400_000));
  let to = isoDay(new Date());

  $: fallbackDays = lastSevenDays(sales);
  $: days = advanced?.days.length ? advanced.days.map((day) => ({ label: formatDay(day.day), total: day.total_cents })) : fallbackDays;
  $: maxRevenue = Math.max(...days.map((day) => day.total), 1);
  $: chartLabel = days.map((day) => `${day.label}: ${formatMoney(day.total)}`).join(', ');

  function isoDay(date: Date): string { return date.toISOString().slice(0, 10); }

  onMount(() => { void load(); });

  async function load(): Promise<void> {
    loading = true;
    error = '';
    try {
      // Si el reporte avanzado no está disponible, el resumen sigue usable.
      const advancedRequest = getAdvancedReport().catch(() => null);
      [summary, lowStock, sales, advanced] = await Promise.all([getSummary(), getLowStock(), listSales(), advancedRequest]);
    } catch (cause) {
      if (cause instanceof Error && 'status' in cause && cause.status === 401) await goto('/acceso');
      else error = errorMessage(cause);
    } finally { loading = false; }
  }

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

  async function applyRange(): Promise<void> {
    const start = Date.parse(`${from}T00:00:00Z`);
    const end = Date.parse(`${to}T00:00:00Z`) + 86_400_000;
    if (!Number.isFinite(start) || !Number.isFinite(end) || start >= end) { error = 'Selecciona un rango de fechas válido.'; return; }
    error = '';
    try { advanced = await getAdvancedReport(start, end); }
    catch (cause) { error = errorMessage(cause); }
  }

  async function exportFile(kind: 'products' | 'sales', format: 'csv' | 'json'): Promise<void> {
    exporting = `${kind}-${format}`;
    error = '';
    try { if (format === 'csv') await downloadCsv(kind); else await downloadJson(kind); }
    catch (cause) { error = errorMessage(cause); }
    finally { exporting = ''; }
  }
</script>

<svelte:head><title>Reportes · VXP</title></svelte:head>

<PageHeader eyebrow="Análisis" title="Reportes del negocio" description="Visualiza ingresos, inventario, tendencias y productos que necesitan reposición.">
  <div class="page-actions" aria-label="Exportar datos">
    <button class="button button-secondary" type="button" disabled={Boolean(exporting)} on:click={() => exportFile('products', 'csv')}><Icon name="download" size={18} />{exporting === 'products-csv' ? 'Generando…' : 'Productos CSV'}</button>
    <button class="button button-secondary" type="button" disabled={Boolean(exporting)} on:click={() => exportFile('products', 'json')}><Icon name="download" size={18} />{exporting === 'products-json' ? 'Generando…' : 'Productos JSON'}</button>
    <button class="button button-secondary" type="button" disabled={Boolean(exporting)} on:click={() => exportFile('sales', 'csv')}><Icon name="download" size={18} />{exporting === 'sales-csv' ? 'Generando…' : 'Ventas CSV'}</button>
    <button class="button button-primary" type="button" disabled={Boolean(exporting)} on:click={() => exportFile('sales', 'json')}><Icon name="download" size={18} />{exporting === 'sales-json' ? 'Generando…' : 'Ventas JSON'}</button>
  </div>
</PageHeader>
<Feedback {error} />

{#if loading}<div class="stats-grid">{#each Array(4) as _}<span class="skeleton" style="height:120px"></span>{/each}</div>{:else if summary}
  <section class="stats-grid" aria-label="Resumen de reportes">
    <article class="vxp-card stat-card"><span class="stat-label">Ingresos de hoy</span><strong class="stat-value">{formatMoney(summary.revenue_today_cents)}</strong><span class="stat-note">{summary.sales_today} ventas registradas</span></article>
    <article class="vxp-card stat-card"><span class="stat-label">Valor de inventario</span><strong class="stat-value">{formatMoney(summary.inventory_value_cents)}</strong><span class="stat-note">{summary.products} productos activos</span></article>
    <article class="vxp-card stat-card"><span class="stat-label">Alertas activas</span><strong class="stat-value">{summary.low_stock}</strong><span class="stat-note">Productos con stock bajo</span></article>
    <article class="vxp-card stat-card"><span class="stat-label">Operaciones</span><strong class="stat-value">{sales.length}</strong><span class="stat-note">Ventas en el historial</span></article>
  </section>

  <section class="vxp-card" style="margin-bottom:1.25rem"><div class="section-header"><div><p class="eyebrow">Análisis avanzado</p><h2>Rango de ventas</h2></div>{#if advanced}<span class="badge badge-primary">{advanced.sales_count} ventas</span>{/if}</div>
    <form class="row" on:submit|preventDefault={applyRange}><div class="field"><label for="report-from">Desde</label><input id="report-from" type="date" bind:value={from} required /></div><div class="field"><label for="report-to">Hasta</label><input id="report-to" type="date" bind:value={to} required /></div><button class="button button-secondary" type="submit">Aplicar rango</button></form>
    {#if advanced}<div class="stats-grid" style="margin:1rem 0 0"><article class="vxp-card stat-card"><span class="stat-label">Total del rango</span><strong class="stat-value">{formatMoney(advanced.total_cents)}</strong></article><article class="vxp-card stat-card"><span class="stat-label">Ticket medio</span><strong class="stat-value">{formatMoney(advanced.average_ticket_cents)}</strong></article></div>{/if}
  </section>

  <div class="dashboard-grid">
    <section class="vxp-card"><div class="section-header"><div><p class="eyebrow">Tendencia</p><h2>Ingresos por día</h2></div></div><div class="chart" role="img" aria-label={`Ingresos de los últimos días: ${chartLabel}`}>{#each days as day}<div class="chart-bar-wrap"><div class="chart-bar" style={`height:${Math.max(4, (day.total / maxRevenue) * 140)}px`} title={formatMoney(day.total)}></div><span class="chart-label">{day.label}<br />{formatMoney(day.total)}</span></div>{/each}</div><p class="field-hint">Los importes se formatean con la moneda y zona horaria configuradas.</p></section>
    <section class="vxp-card"><div class="section-header"><div><p class="eyebrow">Reposición</p><h2>Stock bajo</h2></div><span class="badge badge-warning">{lowStock.length}</span></div>{#if lowStock.length}<div class="table-wrap"><table><tbody>{#each lowStock as product (product.id)}<tr><td data-label="Producto"><strong>{product.name}</strong><small>{product.sku}</small></td><td data-label="Disponible"><span class="badge badge-warning">{availableStock(product)} uds.</span></td></tr>{/each}</tbody></table></div>{:else}<div class="empty-state"><span class="state-icon"><Icon name="box" /></span><h3>Todo en orden</h3><p>No hay productos por debajo del umbral configurado.</p></div>{/if}</section>
  </div>

  {#if advanced?.top_products.length}<section class="vxp-card" style="margin-top:1.25rem"><div class="section-header"><div><p class="eyebrow">Ranking</p><h2>Productos más vendidos</h2></div></div><div class="table-wrap"><table><thead><tr><th>Producto</th><th>Cantidad</th><th>Total</th></tr></thead><tbody>{#each advanced.top_products as product (product.product_id)}<tr><td data-label="Producto"><strong>{product.product_name}</strong></td><td data-label="Cantidad">{product.quantity}</td><td data-label="Total">{formatMoney(product.total_cents)}</td></tr>{/each}</tbody></table></div></section>{/if}
{/if}
