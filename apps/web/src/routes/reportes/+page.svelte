<script lang="ts">
  import { onMount } from 'svelte';
  import { goto } from '$app/navigation';
  import { downloadCsv, downloadJson, getLowStock, getSummary, listSales } from '$lib/api';
  import { availableStock, errorMessage, formatMoney } from '$lib/format';
  import type { Product, Sale, Summary } from '$lib/types';
  import Icon from '$lib/components/Icon.svelte';

  let summary: Summary | null = null;
  let lowStock: Product[] = [];
  let sales: Sale[] = [];
  let loading = true;
  let error = '';
  let exporting = '';

  $: days = lastSevenDays(sales);
  $: maxRevenue = Math.max(...days.map((day) => day.total), 1);
  $: chartLabel = days.map((day) => `${day.label}: ${formatMoney(day.total)}`).join(', ');

  onMount(() => { void load(); });

  async function load(): Promise<void> {
    loading = true;
    error = '';
    try {
      [summary, lowStock, sales] = await Promise.all([getSummary(), getLowStock(), listSales()]);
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

  function lastSevenDays(salesToGroup: Sale[]): { label: string; total: number }[] {
    return Array.from({ length: 7 }, (_, index) => {
      const date = new Date();
      date.setUTCHours(0, 0, 0, 0);
      date.setUTCDate(date.getUTCDate() - (6 - index));
      const next = new Date(date);
      next.setUTCDate(next.getUTCDate() + 1);
      const total = salesToGroup.filter((sale) => {
        const created = new Date(sale.created_at);
        return created >= date && created < next;
      }).reduce((sum, sale) => sum + sale.total_cents, 0);
      return { label: date.toLocaleDateString('es', { weekday: 'short', timeZone: 'UTC' }), total };
    });
  }

  async function exportFile(kind: 'products' | 'sales', format: 'csv' | 'json'): Promise<void> {
    exporting = `${kind}-${format}`;
    error = '';
    try {
      if (format === 'csv') await downloadCsv(kind);
      else await downloadJson(kind);
    } catch (cause) {
      error = errorMessage(cause);
    } finally {
      exporting = '';
    }
  }
</script>

<svelte:head><title>Reportes · VXP</title></svelte:head>

<div class="page-header">
  <div><p class="eyebrow">Análisis</p><h1>Reportes del negocio</h1><p>Visualiza ingresos, inventario y productos que necesitan reposición.</p></div>
  <div class="page-actions" aria-label="Exportar datos">
    <button class="button button-secondary" type="button" disabled={Boolean(exporting)} on:click={() => exportFile('products', 'csv')}><Icon name="download" size={18} />{exporting === 'products-csv' ? 'Generando…' : 'Productos CSV'}</button>
    <button class="button button-secondary" type="button" disabled={Boolean(exporting)} on:click={() => exportFile('products', 'json')}><Icon name="download" size={18} />{exporting === 'products-json' ? 'Generando…' : 'Productos JSON'}</button>
    <button class="button button-secondary" type="button" disabled={Boolean(exporting)} on:click={() => exportFile('sales', 'csv')}><Icon name="download" size={18} />{exporting === 'sales-csv' ? 'Generando…' : 'Ventas CSV'}</button>
    <button class="button button-primary" type="button" disabled={Boolean(exporting)} on:click={() => exportFile('sales', 'json')}><Icon name="download" size={18} />{exporting === 'sales-json' ? 'Generando…' : 'Ventas JSON'}</button>
  </div>
</div>

{#if error}<p class="form-error" role="alert">{error}</p>{/if}
{#if loading}<div class="stats-grid">{#each Array(4) as _}<span class="skeleton" style="height:120px"></span>{/each}</div>{:else if summary}
  <section class="stats-grid" aria-label="Resumen de reportes">
    <article class="vxp-card stat-card"><span class="stat-label">Ingresos de hoy</span><strong class="stat-value">{formatMoney(summary.revenue_today_cents)}</strong><span class="stat-note">{summary.sales_today} ventas registradas</span></article>
    <article class="vxp-card stat-card"><span class="stat-label">Valor de inventario</span><strong class="stat-value">{formatMoney(summary.inventory_value_cents)}</strong><span class="stat-note">{summary.products} productos activos</span></article>
    <article class="vxp-card stat-card"><span class="stat-label">Alertas activas</span><strong class="stat-value">{summary.low_stock}</strong><span class="stat-note">Productos con stock bajo</span></article>
    <article class="vxp-card stat-card"><span class="stat-label">Operaciones</span><strong class="stat-value">{sales.length}</strong><span class="stat-note">Ventas en el historial</span></article>
  </section>

  <div class="dashboard-grid">
    <section class="vxp-card"><div class="section-header"><div><p class="eyebrow">Últimos 7 días</p><h2>Ingresos por día</h2></div></div><div class="chart" role="img" aria-label={`Ingresos de los últimos siete días: ${chartLabel}`}>{#each days as day}<div class="chart-bar-wrap"><div class="chart-bar" style={`height:${Math.max(4, (day.total / maxRevenue) * 140)}px`} title={formatMoney(day.total)}></div><span class="chart-label">{day.label}<br />{formatMoney(day.total)}</span></div>{/each}</div><p class="field-hint">Cada barra incluye su total en la etiqueta accesible; los importes se muestran en dólares.</p></section>
    <section class="vxp-card"><div class="section-header"><div><p class="eyebrow">Reposición</p><h2>Stock bajo</h2></div><span class="badge badge-warning">{lowStock.length}</span></div>{#if lowStock.length}<div class="table-wrap"><table><tbody>{#each lowStock as product (product.id)}<tr><td data-label="Producto"><strong>{product.name}</strong><small>{product.sku}</small></td><td data-label="Disponible"><span class="badge badge-warning">{availableStock(product)} uds.</span></td></tr>{/each}</tbody></table></div>{:else}<div class="empty-state"><span class="state-icon"><Icon name="box" /></span><h3>Todo en orden</h3><p>No hay productos por debajo del umbral configurado.</p></div>{/if}</section>
  </div>
{/if}
