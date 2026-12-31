<script lang="ts">
  import { formatDate, formatMoney, formatQuantity } from '#lib/format.ts';
  import type { DashboardModel, RankingItem } from '#lib/dashboard.ts';
  import BarChart from './BarChart.svelte';
  import DonutChart from './DonutChart.svelte';
  import SalesChart from './SalesChart.svelte';

  interface Props { model: DashboardModel }
  let { model }: Props = $props();

  function profitText(item: RankingItem): string {
    return item.profit === null ? 'Costo no disponible' : formatMoney(item.profit);
  }

</script>

<div class="business-dashboard">
  <section class="vxp-card dashboard-card" data-detail="basic" aria-labelledby="dashboard-sales-title">
    <div class="section-header"><div><h2 id="dashboard-sales-title">Ventas</h2><span class="small muted">Barras · período seleccionado</span></div><strong class="amount">{formatMoney(model.revenue)}</strong></div>
    <BarChart data={model.salesByDay} label="Ventas por día del período seleccionado" />
  </section>

  {#if model.inventory.length}
    <section class="vxp-card dashboard-card" data-detail="advanced" aria-labelledby="dashboard-inventory-title">
      <div class="section-header"><div><h2 id="dashboard-inventory-title">Inventario</h2><span class="small muted">Dona por categoría · existencias activas</span></div><strong class="amount">{formatMoney(model.inventoryValue)}</strong></div>
      <DonutChart slices={model.inventory} label="Inventario por categoría" valueKind="quantity" centerLabel="Stock" />
    </section>
  {/if}

  {#if model.profitByDay.length && !model.profitEstimated}
    <section class="vxp-card dashboard-card" data-detail="advanced" aria-labelledby="dashboard-profit-title">
      <div class="section-header"><div><h2 id="dashboard-profit-title">Ganancia</h2><span class="small muted">Área · {model.profitEstimated ? 'estimada con costo estándar' : 'calculada con costo estándar'}</span></div><strong class="amount">{formatMoney(model.profit)}</strong></div>
      <SalesChart days={model.profitByDay.map((point) => ({ label: point.label, total: point.value }))} chartId="dashboard-profit" label="Ganancia diaria estimada" emptyLabel="Sin ganancia en este período" />
    </section>
  {/if}

  {#if model.payments.length}
    <section class="vxp-card dashboard-card" data-detail="advanced" aria-labelledby="dashboard-payment-title">
      <div class="section-header"><div><h2 id="dashboard-payment-title">Método de pago</h2><span class="small muted">Dona por importe cobrado</span></div></div>
      <DonutChart slices={model.payments} label="Métodos de pago del período" centerLabel="Cobros" />
    </section>
  {/if}

  {#if model.recent.length}
    <section class="vxp-card dashboard-card dashboard-wide" data-detail="complete" aria-labelledby="dashboard-recent-title">
      <div class="section-header"><div><h2 id="dashboard-recent-title">Actividad reciente</h2><span class="small muted">Últimas 10 operaciones</span></div></div>
      <div class="table-wrap"><table>
        <thead><tr><th>Operación</th><th>Fecha</th><th>Cliente / vendedor</th><th>Pago</th><th>Importe</th></tr></thead>
        <tbody>{#each model.recent as operation (operation.id)}<tr>
          <td data-label="Operación"><strong>#{operation.id}</strong></td>
          <td data-label="Fecha">{formatDate(operation.date)}</td>
          <td data-label="Cliente / vendedor">{[operation.customer, operation.seller].filter(Boolean).join(' · ') || '—'}</td>
          <td data-label="Pago">{operation.paymentMethod || '—'}</td>
          <td data-label="Importe"><strong class="amount">{formatMoney(operation.total)}</strong></td>
        </tr>{/each}</tbody>
      </table></div>
    </section>
  {/if}

  {#if model.mostSold.length || model.mostProfitable.length}
    <section class="vxp-card dashboard-card dashboard-wide" data-detail="complete" aria-labelledby="dashboard-products-title">
      <div class="section-header"><div><h2 id="dashboard-products-title">Productos y servicios</h2><span class="small muted">{model.reportRanking ? 'Reporte agregado · ordenado por ingresos' : 'Más y menos vendidos / rentables'}</span></div></div>
      <div class="ranking-grid">
        {#each [
          { title: model.reportRanking ? 'Productos con más ingresos' : 'Más vendidos', items: model.mostSold },
          { title: 'Menos vendidos', items: model.leastSold },
          { title: 'Más rentables', items: model.mostProfitable },
          { title: 'Menos rentables', items: model.leastProfitable }
        ] as group}
          {#if group.items.length}
            <div><h3>{group.title}</h3><ol>{#each group.items as item (item.id)}<li><span>{item.name}</span><strong>{formatQuantity(item.quantity * 1000)} uds. · <b>{model.reportRanking ? formatMoney(item.revenue) : profitText(item)}</b></strong></li>{/each}</ol></div>
          {/if}
        {/each}
      </div>
    </section>
  {/if}

  {#if model.customers.length || model.employees.length}
    <section class="vxp-card dashboard-card dashboard-wide" data-detail="complete" aria-labelledby="dashboard-people-title">
      <div class="section-header"><div><h2 id="dashboard-people-title">Clientes y empleados</h2><span class="small muted">Mayor importe de ventas</span></div></div>
      <div class="ranking-grid">
        {#if model.customers.length}<div><h3>Clientes con más ventas</h3><ol>{#each model.customers as customer (customer.id)}<li><span>{customer.name}</span><strong class="amount">{formatMoney(customer.revenue)}</strong></li>{/each}</ol></div>{/if}
        {#if model.employees.length}<div><h3>Empleados con más ventas</h3><ol>{#each model.employees as employee (employee.id)}<li><span>{employee.name}</span><strong class="amount">{formatMoney(employee.revenue)}</strong></li>{/each}</ol></div>{/if}
      </div>
    </section>
  {/if}
</div>

<style>
  .business-dashboard { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 1rem; }
  .dashboard-card { min-width: 0; }
  .dashboard-wide { grid-column: 1 / -1; }
  .amount { color: var(--text); font-weight: 750; font-variant-numeric: tabular-nums; white-space: nowrap; }
  .ranking-grid { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 1rem; }
  .ranking-grid h3 { margin-bottom: .5rem; }
  .ranking-grid ol { display: grid; gap: .45rem; margin: 0; padding-left: 1.25rem; }
  .ranking-grid li { display: flex; justify-content: space-between; gap: .75rem; color: var(--muted); font-size: .8rem; }
  .ranking-grid li span { min-width: 0; overflow-wrap: anywhere; }
  .ranking-grid li strong { color: var(--text); text-align: right; white-space: nowrap; }
  .ranking-grid li b { font-weight: 750; }
  @media (max-width: 1000px) { .business-dashboard { grid-template-columns: 1fr; } .dashboard-wide { grid-column: auto; } }
  @media (max-width: 560px) { .ranking-grid { grid-template-columns: 1fr; } .ranking-grid li { align-items: flex-start; } .ranking-grid li strong { white-space: normal; } }
</style>
