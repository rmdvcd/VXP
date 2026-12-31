import { cleanup, render, screen } from '@testing-library/svelte';
import { afterEach, describe, expect, it } from 'vitest';
import type { DashboardModel, RankingItem } from '#lib/dashboard.ts';
import BarChart from './BarChart.svelte';
import BusinessDashboard from './BusinessDashboard.svelte';
import DonutChart from './DonutChart.svelte';

function model(overrides: Partial<DashboardModel> = {}): DashboardModel {
  return {
    salesCount: 0, revenue: 0, profit: 0, inventoryValue: 0,
    salesByDay: [], profitByDay: [], inventory: [], payments: [], recent: [],
    mostSold: [], leastSold: [], mostProfitable: [], leastProfitable: [],
    customers: [], employees: [], profitEstimated: false, reportRanking: false,
    ...overrides
  };
}

function ranking(overrides: Partial<RankingItem> = {}): RankingItem {
  return { id: 'p1', name: 'Café', quantity: 2, revenue: 500, profit: 100, ...overrides };
}

afterEach(() => cleanup());

describe('gráficos del dashboard', () => {
  it('representa barras positivas y cero, o su estado vacío', () => {
    const empty = render(BarChart, { data: [], label: 'Ventas vacías' });
    expect(empty.getByText('Sin ventas en este período')).toBeInTheDocument();
    empty.unmount();

    const chart = render(BarChart, {
      data: [{ label: 'Lun', value: 100 }, { label: 'Mar', value: 0 }],
      label: 'Ventas por día'
    });
    expect(chart.getByRole('img', { name: 'Ventas por día' })).toBeInTheDocument();
    expect(chart.container.querySelectorAll('rect')).toHaveLength(2);
    expect(chart.container.querySelectorAll('rect')[0]).toHaveAttribute('height', '145');
    expect(chart.container.querySelectorAll('rect')[1]).toHaveAttribute('height', '0');
    expect(chart.container.querySelector('title')).toHaveTextContent('Lun:');
  });

  it('formatea dona de moneda y cantidad con etiqueta central opcional', () => {
    const money = render(DonutChart, {
      slices: [{ label: 'Efectivo', value: 75, percent: 0.75 }, { label: 'Tarjeta', value: 25, percent: 0.25 }],
      label: 'Pagos'
    });
    expect(money.getByRole('img', { name: 'Pagos' })).toBeInTheDocument();
    expect(money.container.querySelectorAll('circle')).toHaveLength(3);
    const strokes = Array.from(money.container.querySelectorAll('circle'), (circle) => circle.getAttribute('stroke'));
    expect(new Set(strokes.slice(1)).size).toBe(2);
    expect(money.getByText('Efectivo')).toBeInTheDocument();
    expect(money.container.querySelector('.donut-center')).not.toBeInTheDocument();
    money.unmount();

    const quantity = render(DonutChart, {
      slices: [{ label: 'Bebidas', value: 2, percent: 1 }],
      label: 'Inventario', valueKind: 'quantity', centerLabel: 'Stock'
    });
    expect(quantity.container.querySelector('.donut-center')).toHaveTextContent('Stock');
    expect(quantity.getByText('Bebidas')).toBeInTheDocument();
  });
});

describe('dashboard comercial', () => {
  it('renderiza solo ventas cuando no hay datos complementarios', () => {
    const view = render(BusinessDashboard, { model: model({ revenue: 1250 }) });
    expect(screen.getByRole('heading', { name: 'Ventas' })).toBeInTheDocument();
    expect(screen.queryByRole('heading', { name: 'Inventario' })).not.toBeInTheDocument();
    expect(screen.queryByRole('heading', { name: 'Ganancia' })).not.toBeInTheDocument();
    expect(view.container.querySelectorAll('.dashboard-card')).toHaveLength(1);
  });

  it('muestra inventario, ganancias, pagos, actividad y rankings', () => {
    const view = render(BusinessDashboard, {
      model: model({
        revenue: 1000, profit: 200, inventoryValue: 300,
        salesByDay: [{ label: 'Lun', value: 1000 }],
        profitByDay: [{ label: 'Lun', value: 200 }],
        inventory: [{ label: 'Bebidas', value: 2, percent: 1 }],
        payments: [{ label: 'Efectivo', value: 1000, percent: 1 }],
        recent: [{ id: 's1', date: '2026-01-02T12:00:00Z', total: 1000, paymentMethod: '', customer: '', seller: '' }],
        mostSold: [ranking()], leastSold: [ranking({ id: 'p2', name: 'Té', profit: null })],
        mostProfitable: [ranking()], leastProfitable: [ranking({ id: 'p3', name: 'Pan' })],
        customers: [ranking({ id: 'c1', name: 'Ana' })], employees: [ranking({ id: 'e1', name: 'Luis' })]
      })
    });

    for (const title of ['Inventario', 'Ganancia', 'Método de pago', 'Actividad reciente', 'Productos y servicios', 'Clientes y empleados']) {
      expect(screen.getByRole('heading', { name: title })).toBeInTheDocument();
    }
    expect(screen.getByText('Costo no disponible')).toBeInTheDocument();
    expect(screen.getAllByText('—')).toHaveLength(2);
    expect(view.container.querySelectorAll('.dashboard-card')).toHaveLength(7);
  });

  it('omite ganancia estimada cuando no aplica y usa ranking por ingresos', () => {
    render(BusinessDashboard, {
      model: model({
        profitByDay: [{ label: 'Lun', value: 100 }], profitEstimated: true, reportRanking: true,
        mostSold: [ranking()]
      })
    });
    expect(screen.queryByRole('heading', { name: 'Ganancia' })).not.toBeInTheDocument();
    expect(screen.getByRole('heading', { name: 'Productos con más ingresos' })).toBeInTheDocument();
  });
});
