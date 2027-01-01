import type { AdvancedReport, Contact, Product, SaleDetail } from './types';
import { subtotalCents as calculateSubtotalCents } from './quantity';

export interface DashboardSale extends SaleDetail {
  /** Campos opcionales para integraciones que ya conservan al vendedor. */
  seller_name?: string | null;
  employee_name?: string | null;
}

export interface DashboardPoint { label: string; value: number }
export interface DashboardSlice { label: string; value: number; percent: number }
export interface RankingItem {
  id: string;
  name: string;
  quantity: number;
  revenue: number;
  /** Null cuando el costo estándar no está disponible; nunca se inventa cero. */
  profit: number | null;
}
export interface RecentOperation {
  id: string;
  date: string;
  total: number;
  paymentMethod: string;
  customer: string;
  seller: string;
}

export interface DashboardModel {
  salesCount: number;
  revenue: number;
  profit: number;
  inventoryValue: number;
  salesByDay: DashboardPoint[];
  profitByDay: DashboardPoint[];
  inventory: DashboardSlice[];
  payments: DashboardSlice[];
  recent: RecentOperation[];
  mostSold: RankingItem[];
  leastSold: RankingItem[];
  mostProfitable: RankingItem[];
  leastProfitable: RankingItem[];
  customers: RankingItem[];
  employees: RankingItem[];
  profitEstimated: boolean;
  /** El reporte sólo ordena top_products por ingreso, no por cantidad o ganancia. */
  reportRanking: boolean;
}

const DAY_MS = 86_400_000;

function dayLabel(date: Date): string {
  return date.toISOString().slice(5, 10).split('-').reverse().join('/');
}

function reportDayLabel(day: string): string {
  const parts = day.slice(5).split('-').reverse();
  return parts.length === 3 ? parts.join('/') : day;
}

function saleTime(sale: DashboardSale): number {
  const parsed = Date.parse(sale.sale.created_at);
  return Number.isFinite(parsed) ? parsed : 0;
}

function isCancelled(sale: DashboardSale): boolean {
  return sale.metadata.status === 'cancelled' || Boolean(sale.metadata.cancelled_at);
}

function quantity(line: { quantity_milesimas: number }): number {
  return line.quantity_milesimas / 1000;
}

function exactLineValue(unitPriceCents: number, quantityMilesimas: number): number | null {
  try {
    return calculateSubtotalCents(unitPriceCents, quantityMilesimas);
  } catch {
    return null;
  }
}

function lineRevenue(line: { line_total_cents: number; unit_price_cents: number; quantity_milesimas: number }): number {
  if (Number.isFinite(line.line_total_cents)) return line.line_total_cents;
  // El fallback de compatibilidad debe usar el mismo redondeo entero del servidor.
  return exactLineValue(line.unit_price_cents, line.quantity_milesimas) ?? 0;
}

function costForLine(
  line: { product_id: string; quantity_milesimas: number },
  products: Map<string, Product>
): number | null {
  const cost = products.get(line.product_id)?.standard_cost_cents;
  if (typeof cost !== 'number' || !Number.isFinite(cost) || cost < 0) return null;
  return exactLineValue(cost, line.quantity_milesimas);
}

function slices(values: Map<string, number>): DashboardSlice[] {
  const total = [...values.values()].reduce((sum, value) => sum + value, 0);
  return [...values.entries()]
    .filter(([, value]) => value > 0)
    .map(([label, value]) => ({ label, value, percent: total > 0 ? value / total : 0 }))
    .sort((a, b) => b.value - a.value);
}

function emptyModel(): DashboardModel {
  return {
    salesCount: 0, revenue: 0, profit: 0, inventoryValue: 0,
    salesByDay: [], profitByDay: [], inventory: [], payments: [], recent: [],
    mostSold: [], leastSold: [], mostProfitable: [], leastProfitable: [],
    customers: [], employees: [], profitEstimated: false, reportRanking: false
  };
}

function inventorySnapshot(products: Product[]): { value: number; slices: DashboardSlice[] } {
  const categories = new Map<string, number>();
  let value = 0;
  for (const product of products.filter((item) => item.active)) {
    const onHand = product.stock_on_hand_milesimas;
    const reserved = product.stock_reserved_milesimas;
    const availableMilesimas = onHand - reserved;
    if (!Number.isSafeInteger(onHand) || !Number.isSafeInteger(reserved) || !Number.isSafeInteger(availableMilesimas)) {
      // No presentar una suma parcial como si el inventario fuera completo.
      return { value: 0, slices: [] };
    }
    const available = Math.max(0, availableMilesimas);
    if (available <= 0) continue;
    const lineValue = exactLineValue(product.price_cents, available);
    if (lineValue === null || !Number.isSafeInteger(value + lineValue)) {
      return { value: 0, slices: [] };
    }
    value += lineValue;
    const category = product.category?.trim();
    if (category) categories.set(category, (categories.get(category) || 0) + available / 1000);
  }
  return { value, slices: slices(categories) };
}

/**
 * Construye las visualizaciones desde operaciones reales. El reporte agregado
 * puede suplir ventas e ingresos, pero no contiene costos ni metadatos
 * suficientes para inventar ganancias, clientes, empleados o rankings complementarios.
 */
export function buildDashboardModel(
  input: DashboardSale[],
  products: Product[],
  periodDays = 30,
  now = Date.now(),
  advanced: AdvancedReport | null = null
): DashboardModel {
  const productMap = new Map(products.map((product) => [product.id, product]));
  const start = now - Math.max(1, periodDays) * DAY_MS;
  const sales = input
    .filter((sale) => !isCancelled(sale) && saleTime(sale) >= start && saleTime(sale) <= now)
    .sort((a, b) => saleTime(b) - saleTime(a));
  const inventory = inventorySnapshot(products);
  const model = emptyModel();
  model.inventoryValue = inventory.value;
  model.inventory = inventory.slices;

  const hasAggregate = advanced && (
    advanced.days.length > 0 || advanced.sales_count > 0 || advanced.total_cents !== 0 || advanced.top_products.length > 0
  );
  if (!sales.length && hasAggregate && advanced) {
    model.salesCount = advanced.sales_count;
    model.revenue = advanced.total_cents;
    model.salesByDay = advanced.days.map((day) => ({
      label: reportDayLabel(day.day), value: day.total_cents
    }));
    // No hay costo estándar en AdvancedReport: no se muestra una ganancia.
    model.profitByDay = [];
    model.mostSold = advanced.top_products.map((product) => ({
      id: product.product_id,
      name: product.product_name,
      quantity: product.quantity_milesimas / 1000,
      revenue: product.total_cents,
      profit: null
    }));
    model.reportRanking = model.mostSold.length > 0;
    // top_products está ordenado por ingreso y está truncado: no se deriva de
    // ahí un ranking de menos vendidos ni de menos rentables.
    return model;
  }

  model.salesCount = sales.length;
  model.revenue = sales.reduce((sum, sale) => sum + sale.sale.total_cents, 0);

  const dailySales = new Map<string, number>();
  const dailyProfit = new Map<string, number>();
  const payments = new Map<string, number>();
  const productTotals = new Map<string, RankingItem>();
  const customerTotals = new Map<string, RankingItem>();
  const employeeTotals = new Map<string, RankingItem>();
  let profitEstimated = false;

  sales.forEach((detail) => {
    const sale = detail.sale;
    const day = new Date(saleTime(detail)).toISOString().slice(0, 10);
    dailySales.set(day, (dailySales.get(day) || 0) + sale.total_cents);
    let saleCost = 0;
    let saleProfitKnown = true;

    sale.lines.forEach((line) => {
      const cost = costForLine(line, productMap);
      if (cost === null) {
        saleProfitKnown = false;
        profitEstimated = true;
      } else {
        saleCost += cost;
      }
      const revenue = lineRevenue(line);
      const id = line.product_id || line.product_sku || line.product_name || line.id;
      const name = line.product_name || productMap.get(line.product_id)?.name || line.product_sku || id;
      const current = productTotals.get(id) || { id, name, quantity: 0, revenue: 0, profit: 0 };
      current.name = name;
      current.quantity += quantity(line);
      current.revenue += revenue;
      if (current.profit !== null) {
        current.profit = cost === null ? null : current.profit + revenue - cost;
      }
      productTotals.set(id, current);
    });

    // Una venta con costo desconocido no aporta una ganancia aparentemente real.
    if (saleProfitKnown) {
      const profit = sale.total_cents - saleCost;
      dailyProfit.set(day, (dailyProfit.get(day) || 0) + profit);
      model.profit += profit;
    }

    const payment = detail.metadata.payment_method?.trim();
    if (payment) payments.set(payment, (payments.get(payment) || 0) + sale.total_cents);
    const customerId = detail.metadata.customer_id;
    const customerName = detail.metadata.customer_name?.trim();
    if (customerId && customerName) {
      const current = customerTotals.get(customerId) || { id: customerId, name: customerName, quantity: 0, revenue: 0, profit: null };
      current.quantity += 1;
      current.revenue += sale.total_cents;
      customerTotals.set(customerId, current);
    }
    const seller = detail.seller_name?.trim() || detail.employee_name?.trim();
    if (seller) {
      const current = employeeTotals.get(seller) || { id: seller, name: seller, quantity: 0, revenue: 0, profit: null };
      current.quantity += 1;
      current.revenue += sale.total_cents;
      employeeTotals.set(seller, current);
    }
  });

  // Las claves ISO ordenan cronológicamente; el formato de presentación se
  // aplica al construir el modelo, no antes de agrupar y ordenar por fecha.
  model.salesByDay = [...dailySales.entries()]
    .sort(([a], [b]) => a.localeCompare(b))
    .map(([day, value]) => ({ label: dayLabel(new Date(`${day}T00:00:00Z`)), value }));
  model.profitByDay = [...dailyProfit.entries()]
    .sort(([a], [b]) => a.localeCompare(b))
    .map(([day, value]) => ({ label: dayLabel(new Date(`${day}T00:00:00Z`)), value }));
  model.payments = slices(payments);
  model.profitEstimated = profitEstimated;
  model.recent = sales.slice(0, 10).map((detail) => ({
    id: detail.sale.id,
    date: detail.sale.created_at,
    total: detail.sale.total_cents,
    paymentMethod: detail.metadata.payment_method || '',
    customer: detail.metadata.customer_name || '',
    seller: detail.seller_name || detail.employee_name || ''
  }));

  const ranked = [...productTotals.values()].filter((item) => item.quantity > 0);
  const byQuantity = [...ranked].sort((a, b) => b.quantity - a.quantity || b.revenue - a.revenue);
  // Sin costo histórico completo no se presenta un ranking de rentabilidad como
  // si incluyera todas las operaciones del período.
  const profitRankingsComplete = !profitEstimated && ranked.every((item) => item.profit !== null);
  const byProfit = profitRankingsComplete ? ranked
    .filter((item): item is RankingItem & { profit: number } => item.profit !== null)
    .sort((a, b) => b.profit - a.profit || b.revenue - a.revenue) : [];
  model.mostSold = byQuantity.slice(0, 5);
  model.leastSold = [...byQuantity].reverse().slice(0, 5);
  model.mostProfitable = byProfit.slice(0, 5);
  model.leastProfitable = [...byProfit].reverse().slice(0, 5);
  model.customers = [...customerTotals.values()].sort((a, b) => b.revenue - a.revenue).slice(0, 5);
  model.employees = [...employeeTotals.values()].sort((a, b) => b.revenue - a.revenue).slice(0, 5);
  return model;
}

export function dashboardContacts(customers: Contact[]): Contact[] {
  return customers.filter((customer) => customer.active && customer.name.trim());
}
