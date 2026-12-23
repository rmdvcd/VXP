<script lang="ts">
  import { onMount } from 'svelte';
  import { goto } from '$app/navigation';
  import { getSummary, listProducts, listSales } from '$lib/api';
  import { canManageSales } from '$lib/authz';
  import { availableStock, errorMessage, formatDate, formatMoney, isLowStock } from '$lib/format';
  import type { Product, Sale, Summary } from '$lib/types';
  import { user } from '$lib/session';
  import Icon from '$lib/components/Icon.svelte';

  let summary: Summary | null = null;
  let products: Product[] = [];
  let sales: Sale[] = [];
  let loading = true;
  let error = '';

  $: recentSales = sales.slice(0, 5);
  $: lowStock = products.filter(isLowStock).slice(0, 5);
  $: canWrite = canManageSales($user?.role);

  onMount(() => { void load(); });

  async function load(): Promise<void> {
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
</script>

<svelte:head><title>Resumen · VXP</title></svelte:head>

<div class="page-header">
  <div><p class="eyebrow">Vista general</p><h1>Buenos días, tu negocio está al día</h1><p>Consulta el pulso de ventas e existencias sin salir de tu espacio local.</p></div>
  <div class="page-actions"><a class="button button-secondary" href="/reportes"><Icon name="chart" size={18} />Ver reportes</a>{#if canWrite}<a class="button button-primary" href="/ventas"><Icon name="plus" size={18} />Nueva venta</a>{/if}</div>
</div>

{#if error}
  <div class="state-card vxp-card"><span class="state-icon">!</span><h2>No pudimos cargar el resumen</h2><p>{error}</p><button class="button button-primary" type="button" on:click={load}>Reintentar</button></div>
{:else if loading}
  <div class="stats-grid">{#each Array(4) as _}<div class="vxp-card stat-card"><span class="skeleton"></span><span class="skeleton" style="width:60%;margin-top:1rem"></span></div>{/each}</div>
{:else if summary}
  <section class="stats-grid" aria-label="Indicadores principales">
    <article class="vxp-card stat-card"><span class="stat-label"><Icon name="box" size={17} />Productos activos</span><strong class="stat-value">{summary.products}</strong><span class="stat-note">Catálogo disponible</span></article>
    <article class="vxp-card stat-card"><span class="stat-label"><Icon name="cart" size={17} />Ventas de hoy</span><strong class="stat-value">{summary.sales_today}</strong><span class="stat-note">Operaciones registradas</span></article>
    <article class="vxp-card stat-card"><span class="stat-label"><Icon name="chart" size={17} />Ingresos de hoy</span><strong class="stat-value">{formatMoney(summary.revenue_today_cents)}</strong><span class="stat-note">Total de ventas</span></article>
    <article class="vxp-card stat-card"><span class="stat-label"><Icon name="box" size={17} />Alertas de stock</span><strong class="stat-value">{summary.low_stock}</strong><span class="stat-note">{summary.low_stock ? 'Requieren atención' : 'Todo bajo control'}</span></article>
  </section>

  <div class="dashboard-grid">
    <section class="vxp-card">
      <div class="section-header"><div><p class="eyebrow">Actividad</p><h2>Ventas recientes</h2></div><a href="/ventas">Ver todas <Icon name="arrow" size={15} /></a></div>
      {#if recentSales.length}
        <div class="table-wrap"><table><thead><tr><th>Venta</th><th>Fecha</th><th>Líneas</th><th>Total</th></tr></thead><tbody>
          {#each recentSales as sale (sale.id)}<tr><td data-label="Venta"><strong class="sale-id" title={sale.id}>#{sale.id}</strong></td><td data-label="Fecha">{formatDate(sale.created_at)}</td><td data-label="Líneas">{sale.lines.length}</td><td data-label="Total"><strong>{formatMoney(sale.total_cents)}</strong></td></tr>{/each}
        </tbody></table></div>
      {:else}
        <div class="empty-state"><span class="state-icon"><Icon name="cart" /></span><h3>Aún no hay ventas</h3><p>{canWrite ? 'Registra la primera venta para ver aquí el movimiento de tu negocio.' : 'Todavía no hay ventas registradas.'}</p>{#if canWrite}<a class="button button-primary" href="/ventas">Registrar venta</a>{/if}</div>
      {/if}
    </section>

    <div class="vxp-stack">
      <section class="vxp-card">
        <div class="section-header"><div><p class="eyebrow">Inventario</p><h2>Stock que necesita atención</h2></div><a href="/productos">Ver productos</a></div>
        {#if lowStock.length}
          <div class="vxp-stack" style="gap:.75rem">{#each lowStock as product (product.id)}<a class="row-between" href="/productos" style="color:inherit"><span class="product-line"><strong>{product.name}</strong><small class="muted">{product.sku}</small></span><span class="badge badge-warning">{availableStock(product)} uds.</span></a>{/each}</div>
        {:else}
          <div class="empty-state" style="padding:1rem 0"><span class="state-icon" style="margin-bottom:.5rem"><Icon name="box" /></span><h3>Sin alertas</h3><p class="small">Todos los productos tienen existencias suficientes.</p></div>
        {/if}
      </section>
      <section class="vxp-card vxp-card-flat" style="background:var(--primary-soft)"><p class="eyebrow">Valor del inventario</p><strong style="font-size:1.65rem">{formatMoney(summary.inventory_value_cents)}</strong><p class="small" style="margin:.4rem 0 0">Calculado con precio y existencias actuales.</p></section>
    </div>
  </div>
{/if}
