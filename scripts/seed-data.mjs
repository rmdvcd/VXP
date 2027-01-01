// Generador determinista de datos de demostración para VXP.
// No contiene credenciales ni escribe archivos; seed-demo.mjs se ocupa de la API.

import { BACKUP_FORMAT_VERSION } from './backup-contract.mjs';

export const DEFAULT_SEED_DAYS = 730;
export const DEFAULT_SECONDARY_COUNT = 5;
export const DEMO_PASSWORD = '1234';

// Capacidades exactas de los roles legacy. Se guardan como override al
// migrar una cuenta a un rol canónico para no alterar su autorización.
export const LEGACY_ROLE_CAPABILITIES = Object.freeze({
  manager: Object.freeze([
    'panel_read', 'inventory_read', 'movements_read', 'products_write', 'products_trash',
    'sales_write', 'stock_adjust', 'movements_write', 'reports_read', 'customers_read',
    'customers_write'
  ]),
  operator: Object.freeze([
    'panel_read', 'inventory_read', 'movements_read', 'sales_write', 'reports_read',
    'customers_read'
  ]),
  reader: Object.freeze([
    'panel_read', 'inventory_read', 'movements_read', 'reports_read', 'customers_read'
  ])
});

const DAY_MS = 86_400_000;
const HOUR_MS = 3_600_000;
const QUANTITY_FACTOR = 1_000;

function milesimas(units) {
  return units * QUANTITY_FACTOR;
}

function subtotalCents(unitPriceCents, quantityMilesimas) {
  const product = BigInt(unitPriceCents) * BigInt(quantityMilesimas);
  const negative = product < 0n;
  const absolute = negative ? -product : product;
  const rounded = (absolute + 500n) / BigInt(QUANTITY_FACTOR);
  return Number(negative ? -rounded : rounded);
}

const catalog = [
  { sku: 'AB-001', name: 'Arroz extra 1 kg', category: 'Abarrotes', price_cents: 480, stock: 400, threshold: 10 },
  { sku: 'AB-002', name: 'Aceite vegetal 1 L', category: 'Abarrotes', price_cents: 850, stock: 400, threshold: 6 },
  { sku: 'AB-003', name: 'Azúcar rubia 1 kg', category: 'Abarrotes', price_cents: 420, stock: 400, threshold: 10 },
  { sku: 'BE-001', name: 'Agua mineral 625 ml', category: 'Bebidas', price_cents: 150, stock: 400, threshold: 24 },
  { sku: 'BE-002', name: 'Gaseosa cola 1.5 L', category: 'Bebidas', price_cents: 600, stock: 400, threshold: 8 },
  { sku: 'BE-003', name: 'Café molido 250 g', category: 'Bebidas', price_cents: 1250, stock: 400, threshold: 5 },
  { sku: 'LI-001', name: 'Detergente líquido 1 L', category: 'Limpieza', price_cents: 990, stock: 400, threshold: 5 },
  { sku: 'LI-002', name: 'Papel higiénico x4', category: 'Limpieza', price_cents: 760, stock: 5, threshold: 8 },
  { sku: 'PA-001', name: 'Pan de molde grande', category: 'Panadería', price_cents: 720, stock: 400, threshold: 4 },
  { sku: 'LA-001', name: 'Leche evaporada 400 g', category: 'Lácteos', price_cents: 470, stock: 400, threshold: 12 },
  { sku: 'LA-002', name: 'Yogur natural 1 L', category: 'Lácteos', price_cents: 680, stock: 400, threshold: 6 },
  { sku: 'SN-001', name: 'Galletas surtidas', category: 'Snacks', price_cents: 310, stock: 400, threshold: 12 },
  { sku: 'SN-002', name: 'Chocolate amargo 90 g', category: 'Snacks', price_cents: 550, stock: 4, threshold: 6 },
  { sku: 'EL-001', name: 'Pilas AA x4', category: 'Electrohogar', price_cents: 890, stock: 400, threshold: 5 }
];

const customerNames = [
  'Bodega La Esquina',
  'Cafetería Central',
  'Minimarket San Martín',
  'Restaurante El Puente',
  'Tienda Los Aromas',
  'Comercial del Sur',
  'Cafetería La Plaza',
  'Mercado El Sol'
];



const paymentMethods = ['efectivo', 'tarjeta', 'transferencia'];
const saleNotes = [
  'Venta de mostrador',
  'Pedido semanal',
  'Reposición de mostrador',
  'Consumo de cocina',
  'Venta para cliente habitual'
];

function randomGenerator(seed) {
  let state = seed >>> 0;
  return () => {
    state += 0x6d2b79f5;
    let value = state;
    value = Math.imul(value ^ (value >>> 15), value | 1);
    value ^= value + Math.imul(value ^ (value >>> 7), value | 61);
    return ((value ^ (value >>> 14)) >>> 0) / 4_294_967_296;
  };
}

function randomInt(random, minimum, maximum) {
  return minimum + Math.floor(random() * (maximum - minimum + 1));
}

function pick(random, values) {
  return values[Math.floor(random() * values.length)];
}

function iso(value) {
  return value.toISOString();
}

function utcDay(value) {
  return Date.UTC(value.getUTCFullYear(), value.getUTCMonth(), value.getUTCDate());
}

function checkedInteger(value, label, minimum = 0) {
  if (!Number.isSafeInteger(value) || value < minimum) {
    throw new Error(`${label} debe ser un entero mayor o igual a ${minimum}`);
  }
  return value;
}

export function makeSecondaryUsers(count = DEFAULT_SECONDARY_COUNT, password = DEMO_PASSWORD) {
  checkedInteger(count, 'El número de secundarias', 0);
  if (count > 50) throw new Error('El número de secundarias no puede ser mayor que 50');
  if (typeof password !== 'string' || !/^\d{4}$/.test(password)) {
    throw new Error('El PIN demo de las secundarias debe tener 4 dígitos');
  }
  return Array.from({ length: count }, (_, index) => ({
    username: `secundaria-${String(index + 1).padStart(2, '0')}`,
    password,
    // Desktop usa primary/secondary para la conexión; el rol comercial nuevo
    // conserva explícitamente las capacidades del antiguo rol operator.
    role: 'vendedor',
    capabilities: [...LEGACY_ROLE_CAPABILITIES.operator]
  }));
}

function makeContacts(end) {
  const customers = customerNames.map((name, index) => ({
    id: `customer-seed-${String(index + 1).padStart(2, '0')}`,
    branch_id: 'main',
    name,
    email: `cliente${index + 1}@example.test`,
    phone: `+51 900 000 ${String(101 + index)}`,
    active: true,
    revision: 1,
    updated_at: iso(new Date(end.getTime() - (index + 2) * 17 * DAY_MS))
  }));
  customers.push({
    id: 'customer-seed-archived',
    branch_id: 'main',
    name: 'Distribuidora Norte',
    email: 'norte@example.test',
    phone: '+51 900 000 105',
    active: false,
    revision: 2,
    updated_at: iso(new Date(end.getTime() - 45 * DAY_MS))
  });
  return { customers };

}

function makeRestocks(random, products, start, end, days) {
  const events = [];
  const restockCount = Math.max(1, Math.ceil(days / 30));
  const restockable = products.filter((product) => product.active && !['LI-002', 'SN-002'].includes(product.sku));

  for (let index = 0; index < restockCount; index += 1) {
    const createdAt = new Date(start.getTime() + index * 30 * DAY_MS + 10 * HOUR_MS);
    if (createdAt >= end) break;
    const receivedAt = new Date(createdAt.getTime() + 2 * DAY_MS);
    const canRestock = receivedAt < end && index % 6 !== 5;
    if (!canRestock) continue;
    const lineCount = randomInt(random, 2, Math.min(4, restockable.length));
    const available = [...restockable];
    const lines = [];
    for (let lineIndex = 0; lineIndex < lineCount; lineIndex += 1) {
      const productIndex = Math.floor(random() * available.length);
      const [product] = available.splice(productIndex, 1);
      const quantity = randomInt(random, 48, 96);
      // Se conserva la misma secuencia determinista del generador anterior,
      // pero el movimiento es un ajuste de inventario, no una compra.
      const unitCost = Math.max(1, Math.round(product.price_cents * 0.65));
      lines.push({
        product_id: product.id,
        quantity: milesimas(quantity),
        unit_cost_cents: unitCost
      });
    }
    events.push({
      at: receivedAt,
      priority: 0,
      kind: 'restock',
      id: `restock-seed-${String(index + 1).padStart(3, '0')}`,
      lines
    });
  }
  return events;
}

function makeSalePlans(random, startDay, end, days) {
  const plans = [];
  for (let dayIndex = 0; dayIndex <= days; dayIndex += 1) {
    const day = startDay + dayIndex * DAY_MS;
    if (day > utcDay(end)) break;
    const date = new Date(day);
    const weekday = date.getUTCDay();
    const count = weekday === 0 ? randomInt(random, 0, 2) : randomInt(random, 1, 4);
    for (let saleIndex = 0; saleIndex < count; saleIndex += 1) {
      let at = day + 13 * HOUR_MS + randomInt(random, 0, 8 * 60) * 60_000;
      if (at >= end.getTime()) at = end.getTime() - (saleIndex + 1) * 60_000;
      if (at < startDay) at = startDay + saleIndex * 60_000;
      plans.push({ at: new Date(at) });
    }
  }
  plans.sort((left, right) => left.at.getTime() - right.at.getTime());
  return plans.map((plan, index) => {
    const number = index + 1;
    const cancelledAt = new Date(plan.at.getTime() + randomInt(random, 1, 4) * DAY_MS);
    const cancelled = number % 113 === 0 && cancelledAt < end;
    return {
      ...plan,
      id: `sale-seed-${String(number).padStart(5, '0')}`,
      number,
      cancelled,
      cancelledAt: cancelled ? cancelledAt : null
    };
  });
}

/**
 * Construye un Backup versión 3 compatible con /api/backup/restore.
 * El stock se simula cronológicamente, incluidos ajustes y cancelaciones.
 */
export function buildSeedBackup({
  now = new Date(),
  days = DEFAULT_SEED_DAYS,
  secondaryCount = DEFAULT_SECONDARY_COUNT,
  demoPassword = DEMO_PASSWORD,
  seed = 20261218
} = {}) {
  checkedInteger(days, 'Los días de historial', 1);
  if (days > 3660) throw new Error('El historial no puede superar 3660 días');
  const end = now instanceof Date ? new Date(now.getTime()) : new Date(now);
  if (!Number.isFinite(end.getTime())) throw new Error('La fecha de referencia no es válida');
  // Alinear el inicio a medianoche evita ventas antes del rango informado.
  const start = new Date(utcDay(new Date(end.getTime() - days * DAY_MS)));
  const startDay = utcDay(start);
  const random = randomGenerator(seed);

  const products = catalog.map((item, index) => ({
    id: `product-seed-${String(index + 1).padStart(2, '0')}`,
    sku: item.sku,
    codigo_barras: `750${String(index + 1).padStart(9, '0')}`,
    name: item.name,
    category: item.category,
    branch_id: 'main',
    price_cents: item.price_cents,
    standard_cost_cents: Math.max(1, Math.round(item.price_cents * 0.65)),
    stock_on_hand_milesimas: milesimas(item.stock),
    stock_reserved_milesimas: 0,
    low_stock_threshold_milesimas: milesimas(item.threshold),
    active: true,
    revision: 1,
    updated_at: iso(start)
  }));
  products.push({
    id: 'product-seed-archived',
    sku: 'EL-002',
    codigo_barras: null,
    name: 'Producto descontinuado',
    category: 'Electrohogar',
    branch_id: 'main',
    price_cents: 300,
    standard_cost_cents: 190,
    stock_on_hand_milesimas: milesimas(2),
    stock_reserved_milesimas: 0,
    low_stock_threshold_milesimas: milesimas(1),
    active: false,
    revision: 2,
    updated_at: iso(new Date(end.getTime() - 30 * DAY_MS))
  });

  const { customers } = makeContacts(end);
  const restockEvents = makeRestocks(random, products, start, end, days);
  const plans = makeSalePlans(random, startDay, end, days);
  const stock = new Map(products.map((product) => [product.id, product.stock_on_hand_milesimas]));
  const productById = new Map(products.map((product) => [product.id, product]));
  const events = [
    ...restockEvents,
    ...plans.map((plan) => ({ at: plan.at, priority: 1, plan, kind: 'sale' })),
    ...plans.filter((plan) => plan.cancelled).map((plan) => ({
      at: plan.cancelledAt,
      priority: 2,
      plan,
      kind: 'cancel'
    }))
  ].sort((left, right) => left.at.getTime() - right.at.getTime() || left.priority - right.priority);

  const sales = [];
  let skippedSales = 0;
  const touch = (product, at) => {
    product.revision += 1;
    product.updated_at = iso(at);
  };
  const saleFloor = (product) => ['LI-002', 'SN-002'].includes(product.sku) ? 0 : milesimas(20);

  for (const event of events) {
    if (event.kind === 'restock') {
      for (const line of event.lines) {
        const product = productById.get(line.product_id);
        stock.set(product.id, stock.get(product.id) + line.quantity);
        touch(product, event.at);
      }
      continue;
    }

    const plan = event.plan;
    if (event.kind === 'sale') {
      const available = products.filter((product) => product.active && stock.get(product.id) > saleFloor(product));
      if (!available.length) {
        plan.skipped = true;
        skippedSales += 1;
        continue;
      }
      const lineCount = Math.min(randomInt(random, 1, 3), available.length);
      const selected = [];
      for (let lineIndex = 0; lineIndex < lineCount; lineIndex += 1) {
        const productIndex = Math.floor(random() * available.length);
        const [product] = available.splice(productIndex, 1);
        const requested = milesimas(randomInt(random, 1, 4)) + (plan.number % 5 === 0 ? 500 : 0);
        const quantity = Math.min(
          requested,
          stock.get(product.id) - saleFloor(product)
        );
        if (quantity > 0) selected.push({ product, quantity });
      }
      if (!selected.length) {
        plan.skipped = true;
        skippedSales += 1;
        continue;
      }
      const lines = selected.map(({ product, quantity }, lineIndex) => {
        stock.set(product.id, stock.get(product.id) - quantity);
        touch(product, plan.at);
        return {
          id: `sale-line-seed-${String(plan.number).padStart(5, '0')}-${lineIndex + 1}`,
          product_id: product.id,
          quantity_milesimas: quantity,
          product_name: product.name,
          product_sku: product.sku,
          product_codigo_barras: product.codigo_barras ?? null,
          unit_price_cents: product.price_cents,
          line_total_cents: subtotalCents(product.price_cents, quantity)
        };
      });
      const subtotal = lines.reduce((sum, line) => sum + line.line_total_cents, 0);
      const discount = random() < 0.18 ? Math.min(subtotal, randomInt(random, 0, Math.max(1, Math.floor(subtotal * 0.08)))) : 0;
      const tax = random() < 0.22 ? Math.round(subtotal * 0.18) : 0;
      const sale = {
        id: plan.id,
        branch_id: 'main',
        lines,
        total_cents: Math.max(0, subtotal + tax - discount),
        revision: 1,
        created_at: iso(plan.at)
      };
      const customer = pick(random, customers.filter((contact) => contact.active));
      const metadata = {
        sale_id: sale.id,
        status: 'completed',
        customer_id: customer.id,
        customer_name: customer.name,
        payment_method: pick(random, paymentMethods),
        notes: pick(random, saleNotes),
        discount_cents: discount,
        tax_cents: tax,
        revision: 1,
        updated_at: iso(plan.at),
        cancelled_at: null,
        cancellation_reason: null
      };
      sales.push({ sale, metadata });
      plan.detail = { sale, metadata };
      continue;
    }

    if (event.kind === 'cancel' && !plan.skipped && plan.detail) {
      const { sale, metadata } = plan.detail;
      for (const line of sale.lines) {
        const product = productById.get(line.product_id);
        stock.set(product.id, stock.get(product.id) + line.quantity_milesimas);
        touch(product, event.at);
      }
      metadata.status = 'cancelled';
      metadata.revision += 1;
      metadata.updated_at = iso(event.at);
      metadata.cancelled_at = iso(event.at);
      metadata.cancellation_reason = 'Error de digitación';
    }
  }

  for (const product of products) {
    if (product.active) product.stock_on_hand_milesimas = stock.get(product.id);
  }

  const backup = {
    format_version: BACKUP_FORMAT_VERSION,
    created_at: iso(end),
    products,
    sales,
    customers,
    settings: { currency: 'PEN', locale: 'es-PE', time_zone: 'America/Lima', utc_offset_minutes: -300 },
    branches: [
      { id: 'main', name: 'Sucursal principal', active: true, created_at: iso(start) },
      { id: 'branch-seed-02', name: 'Sucursal secundaria', active: true, created_at: iso(start) }
    ],
    stock_movements: [],
    reservations: [],
    transfers: [],
    reservation_consumptions: [],
    users: [],
    audit_events: [],
    operation_receipts: []
  };
  const secondaryUsers = makeSecondaryUsers(secondaryCount, demoPassword);
  return {
    backup,
    secondaryUsers,
    stats: {
      from: iso(start),
      to: iso(end),
      days,
      products: products.filter((product) => product.active).length,
      customers: customers.filter((contact) => contact.active).length,
      sales: sales.length,
      cancelledSales: sales.filter((detail) => detail.metadata.status === 'cancelled').length,
      skippedSales,
      branches: backup.branches.length,
      restocks: restockEvents.length,
      secondaryInstances: secondaryCount,
      secondaryUsers: secondaryUsers.length
    }
  };
}
