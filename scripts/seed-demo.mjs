#!/usr/bin/env node
// Seed completo de demostración para VXP.
// Uso: VXP_API_URL=http://127.0.0.1:18787 VXP_SEED_TOKEN=... node scripts/seed-demo.mjs
// Variables opcionales: VXP_SEED_USER (admin), VXP_SEED_PASSWORD (VxpDemo-2026!).

const BASE = (process.env.VXP_API_URL || 'http://127.0.0.1:18787').replace(/\/$/, '');
const ADMIN_USER = process.env.VXP_SEED_USER || 'admin';
const ADMIN_PASSWORD = process.env.VXP_SEED_PASSWORD || 'VxpDemo-2026!';
const DEMO_PASSWORD = 'VxpDemo-2026!';
let token = '';

async function call(method, path, body, options = {}) {
  const headers = { 'Content-Type': 'application/json' };
  const auth = options.token !== undefined ? options.token : token;
  if (auth) headers.Authorization = `Bearer ${auth}`;
  if (options.key) headers['Idempotency-Key'] = options.key;
  const response = await fetch(`${BASE}${path}`, {
    method,
    headers,
    body: body === undefined ? undefined : JSON.stringify(body)
  });
  if (response.status === 204) return null;
  const text = await response.text();
  let data = text;
  try {
    data = text ? JSON.parse(text) : null;
  } catch {
    // Respuesta no JSON; se conserva el texto.
  }
  if (!response.ok) {
    throw new Error(`${method} ${path} -> ${response.status}: ${text}`);
  }
  return data;
}

async function ensureAdminToken() {
  const status = await call('GET', '/api/auth/status', undefined, { token: '' });
  if (status.needs_setup) {
    const created = await call('POST', '/api/auth/setup', { username: ADMIN_USER, password: ADMIN_PASSWORD }, { token: '' });
    return created.token;
  }
  try {
    const logged = await call('POST', '/api/auth/login', { username: ADMIN_USER, password: ADMIN_PASSWORD }, { token: '' });
    return logged.token;
  } catch (error) {
    const bootstrap = process.env.VXP_SEED_TOKEN;
    if (!bootstrap) {
      throw new Error(`No se pudo iniciar sesión como ${ADMIN_USER}. Define VXP_SEED_TOKEN de un administrador para crear la cuenta de seed.`);
    }
    const users = await call('GET', '/api/users', undefined, { token: bootstrap });
    if (!users.some((user) => user.username === ADMIN_USER)) {
      await call('POST', '/api/users', { username: ADMIN_USER, password: ADMIN_PASSWORD, role: 'admin' }, { token: bootstrap });
    }
    const logged = await call('POST', '/api/auth/login', { username: ADMIN_USER, password: ADMIN_PASSWORD }, { token: '' });
    return logged.token;
  }
}

const users = [
  { username: 'gerente', password: DEMO_PASSWORD, role: 'manager' },
  { username: 'operador', password: DEMO_PASSWORD, role: 'operator' },
  { username: 'lector', password: DEMO_PASSWORD, role: 'reader' }
];

const customers = [
  { name: 'Bodega La Esquina', email: 'bodega@example.test', phone: '+51 900 000 101' },
  { name: 'Cafetería Central', email: 'cafeteria@example.test', phone: '+51 900 000 102' },
  { name: 'Minimarket San Martín', email: 'minimarket@example.test', phone: '+51 900 000 103' },
  { name: 'Restaurante El Puente', email: 'restaurante@example.test', phone: '+51 900 000 104' }
];

const archivedCustomer = { name: 'Distribuidora Norte', email: 'norte@example.test', phone: '+51 900 000 105' };

const suppliers = [
  { name: 'Distribuidora Andina', email: 'andina@example.test', phone: '+51 900 000 201' },
  { name: 'Lácteos del Valle', email: 'lacteos@example.test', phone: '+51 900 000 202' },
  { name: 'Importaciones Pacífico', email: 'pacifico@example.test', phone: '+51 900 000 203' }
];

const products = [
  { sku: 'AB-001', name: 'Arroz extra 1 kg', category: 'Abarrotes', price_cents: 480, stock_on_hand: 40, low_stock_threshold: 10 },
  { sku: 'AB-002', name: 'Aceite vegetal 1 L', category: 'Abarrotes', price_cents: 850, stock_on_hand: 18, low_stock_threshold: 6 },
  { sku: 'AB-003', name: 'Azúcar rubia 1 kg', category: 'Abarrotes', price_cents: 420, stock_on_hand: 8, low_stock_threshold: 10 },
  { sku: 'BE-001', name: 'Agua mineral 625 ml', category: 'Bebidas', price_cents: 150, stock_on_hand: 72, low_stock_threshold: 24 },
  { sku: 'BE-002', name: 'Gaseosa cola 1.5 L', category: 'Bebidas', price_cents: 600, stock_on_hand: 25, low_stock_threshold: 8 },
  { sku: 'BE-003', name: 'Café molido 250 g', category: 'Bebidas', price_cents: 1250, stock_on_hand: 6, low_stock_threshold: 5 },
  { sku: 'LI-001', name: 'Detergente líquido 1 L', category: 'Limpieza', price_cents: 990, stock_on_hand: 15, low_stock_threshold: 5 },
  { sku: 'LI-002', name: 'Papel higiénico x4', category: 'Limpieza', price_cents: 760, stock_on_hand: 5, low_stock_threshold: 8 },
  { sku: 'PA-001', name: 'Pan de molde grande', category: 'Panadería', price_cents: 720, stock_on_hand: 10, low_stock_threshold: 4 },
  { sku: 'LA-001', name: 'Leche evaporada 400 g', category: 'Lácteos', price_cents: 470, stock_on_hand: 36, low_stock_threshold: 12 },
  { sku: 'LA-002', name: 'Yogur natural 1 L', category: 'Lácteos', price_cents: 680, stock_on_hand: 7, low_stock_threshold: 6 },
  { sku: 'SN-001', name: 'Galletas surtidas', category: 'Snacks', price_cents: 310, stock_on_hand: 48, low_stock_threshold: 12 },
  { sku: 'SN-002', name: 'Chocolate amargo 90 g', category: 'Snacks', price_cents: 550, stock_on_hand: 4, low_stock_threshold: 6 },
  { sku: 'EL-001', name: 'Pilas AA x4', category: 'Electrohogar', price_cents: 890, stock_on_hand: 20, low_stock_threshold: 5 }
];

const archivedProduct = { sku: 'EL-002', name: 'Producto descontinuado', category: 'Electrohogar', price_cents: 300, stock_on_hand: 2, low_stock_threshold: 1 };

const stockAdjustments = [
  { sku: 'AB-001', delta: 12, reason: 'Compra de reposición' },
  { sku: 'AB-002', delta: -3, reason: 'Merma por vencimiento' },
  { sku: 'BE-001', delta: 24, reason: 'Conteo físico' },
  { sku: 'LI-002', delta: 10, reason: 'Reposición urgente' },
  { sku: 'LA-002', delta: -2, reason: 'Producto dañado' }
];

const sales = [
  {
    key: 'seed-sale-1',
    customer: 'Bodega La Esquina',
    payment_method: 'efectivo',
    notes: 'Venta de mostrador',
    discount_cents: 100,
    tax_cents: 200,
    lines: [['AB-001', 2, 480], ['BE-001', 4, 150], ['LA-001', 2, 470]]
  },
  {
    key: 'seed-sale-2',
    customer: 'Cafetería Central',
    payment_method: 'transferencia',
    notes: 'Pedido semanal',
    lines: [['LA-001', 6, 470], ['PA-001', 2, 720], ['BE-003', 2, 1250]]
  },
  {
    key: 'seed-sale-3',
    customer: 'Minimarket San Martín',
    payment_method: 'tarjeta',
    notes: 'Reposición de limpieza',
    discount_cents: 300,
    lines: [['LI-001', 3, 990], ['LI-002', 2, 760], ['SN-001', 4, 310]]
  },
  {
    key: 'seed-sale-4',
    customer: 'Restaurante El Puente',
    payment_method: 'efectivo',
    notes: 'Consumo de cocina',
    lines: [['AB-002', 2, 850], ['AB-003', 1, 420], ['LA-001', 4, 470]]
  },
  {
    key: 'seed-sale-5',
    customer: 'Bodega La Esquina',
    payment_method: 'efectivo',
    notes: 'Venta para demostrar cancelación',
    lines: [['BE-002', 2, 600]]
  },
  {
    key: 'seed-sale-6',
    customer: 'Cafetería Central',
    payment_method: 'tarjeta',
    notes: 'Venta de snacks',
    lines: [['BE-003', 1, 1250], ['SN-001', 2, 310], ['SN-002', 1, 550]]
  }
];

const purchaseOrders = [
  {
    key: 'seed-po-1',
    supplier: 'Distribuidora Andina',
    notes: 'Reposición mensual de abarrotes y bebidas',
    receive: true,
    lines: [['AB-001', 24, 320], ['AB-002', 12, 590], ['BE-001', 48, 100]]
  },
  {
    key: 'seed-po-2',
    supplier: 'Lácteos del Valle',
    notes: 'Pedido pendiente de recepción',
    receive: false,
    lines: [['LA-001', 36, 300], ['LA-002', 12, 450]]
  }
];

const settings = { currency: 'PEN', locale: 'es-PE', time_zone: 'America/Lima', utc_offset_minutes: -300 };

async function ensureContact(kind, data, key, archive = false) {
  const list = await call('GET', `/api/${kind}?include_inactive=true`);
  let found = list.find((item) => item.name === data.name);
  if (!found) {
    found = await call('POST', `/api/${kind}`, data, { key });
  }
  if (archive && found.active) {
    await call('DELETE', `/api/${kind}/${found.id}?expected_revision=${found.revision}`, undefined, { key: `${key}-archive` });
  }
  return found;
}

async function main() {
  token = await ensureAdminToken();
  const report = {
    api: BASE,
    credentials: { admin: ADMIN_USER, demoPassword: DEMO_PASSWORD },
    created: { users: 0, customers: 0, suppliers: 0, products: 0, stockAdjustments: 0, purchaseOrders: 0, sales: 0 }
  };

  const existingUsers = await call('GET', '/api/users');
  for (const user of users) {
    if (!existingUsers.some((item) => item.username === user.username)) {
      await call('POST', '/api/users', user);
      report.created.users += 1;
    }
  }

  for (let index = 0; index < customers.length; index += 1) {
    const before = (await call('GET', '/api/customers?include_inactive=true')).some((item) => item.name === customers[index].name);
    await ensureContact('customers', customers[index], `seed-customer-${index + 1}`);
    if (!before) report.created.customers += 1;
  }
  const archivedCustomerBefore = (await call('GET', '/api/customers?include_inactive=true')).some((item) => item.name === archivedCustomer.name);
  await ensureContact('customers', archivedCustomer, 'seed-customer-archived', true);
  if (!archivedCustomerBefore) report.created.customers += 1;

  for (let index = 0; index < suppliers.length; index += 1) {
    const before = (await call('GET', '/api/suppliers?include_inactive=true')).some((item) => item.name === suppliers[index].name);
    await ensureContact('suppliers', suppliers[index], `seed-supplier-${index + 1}`);
    if (!before) report.created.suppliers += 1;
  }

  const syncBefore = await call('GET', '/api/sync/changes?all_now=true');
  const existingSkus = new Set((syncBefore.products || []).map((product) => product.sku));
  const newlyCreatedSkus = new Set();
  for (let index = 0; index < products.length; index += 1) {
    const product = products[index];
    if (!existingSkus.has(product.sku)) {
      await call('POST', '/api/products', product, { key: `seed-product-${index + 1}` });
      newlyCreatedSkus.add(product.sku);
      report.created.products += 1;
    }
  }
  if (!existingSkus.has(archivedProduct.sku)) {
    const created = await call('POST', '/api/products', archivedProduct, { key: 'seed-product-archived' });
    await call('DELETE', `/api/products/${created.id}?expected_revision=${created.revision}`, undefined, { key: 'seed-product-archived-delete' });
    report.created.products += 1;
  }

  const sync = await call('GET', '/api/sync/changes?all_now=true');
  const productBySku = new Map((sync.products || []).map((product) => [product.sku, product]));
  const activeProducts = await call('GET', '/api/products');

  for (let index = 0; index < stockAdjustments.length; index += 1) {
    const adjustment = stockAdjustments[index];
    if (!newlyCreatedSkus.has(adjustment.sku)) continue;
    const product = activeProducts.find((item) => item.sku === adjustment.sku);
    if (!product) continue;
    await call('POST', `/api/products/${product.id}/stock`, {
      delta: adjustment.delta,
      reason: adjustment.reason,
      expected_revision: product.revision
    }, { key: `seed-stock-${index + 1}` });
    report.created.stockAdjustments += 1;
  }

  const contacts = await call('GET', '/api/customers?include_inactive=true');
  const customerByName = new Map(contacts.map((contact) => [contact.name, contact.id]));

  for (const order of purchaseOrders) {
    const supplierList = await call('GET', '/api/suppliers?include_inactive=true');
    const supplier = supplierList.find((item) => item.name === order.supplier);
    const existingOrders = await call('GET', '/api/purchase-orders');
    const hadOrder = existingOrders.some((item) => item.notes === order.notes);
    const createdOrder = await call('POST', '/api/purchase-orders', {
      supplier_id: supplier.id,
      notes: order.notes,
      lines: order.lines.map(([sku, quantity, unit_price_cents]) => ({
        product_id: productBySku.get(sku).id,
        quantity,
        unit_price_cents
      }))
    }, { key: order.key });
    if (!hadOrder) report.created.purchaseOrders += 1;
    if (order.receive) {
      const current = await call('GET', `/api/purchase-orders/${createdOrder.id}`);
      if (current.status !== 'received') {
        await call('POST', `/api/purchase-orders/${current.id}/receive`, { expected_revision: current.revision }, { key: `${order.key}-receive` });
      }
    }
  }

  const existingSales = await call('GET', '/api/sales');
  for (const sale of sales) {
    const body = {
      lines: sale.lines.map(([sku, quantity, unit_price_cents]) => ({
        product_id: productBySku.get(sku).id,
        quantity,
        unit_price_cents
      })),
      customer_id: customerByName.get(sale.customer) || null,
      payment_method: sale.payment_method,
      notes: sale.notes,
      discount_cents: sale.discount_cents || 0,
      tax_cents: sale.tax_cents || 0
    };
    const createdSale = await call('POST', '/api/sales', body, { key: sale.key });
    if (!existingSales.some((item) => item.id === createdSale.id)) report.created.sales += 1;
    if (sale.key === 'seed-sale-5') {
      const detail = await call('GET', `/api/sales/${createdSale.id}`);
      if (detail.metadata.status !== 'cancelled') {
        await call('POST', `/api/sales/${createdSale.id}/cancel`, {
          expected_revision: detail.metadata.revision,
          reason: 'Error de digitación'
        }, { key: 'seed-sale-5-cancel' });
      }
    }
  }

  await call('PUT', '/api/settings', settings, { key: 'seed-settings' });

  const [finalProducts, lowStock, finalUsers, customersList, suppliersList, finalSales, finalOrders, audit, summary] = await Promise.all([
    call('GET', '/api/products'),
    call('GET', '/api/reports/low-stock'),
    call('GET', '/api/users'),
    call('GET', '/api/customers?include_inactive=true'),
    call('GET', '/api/suppliers?include_inactive=true'),
    call('GET', '/api/sales'),
    call('GET', '/api/purchase-orders'),
    call('GET', '/api/audit'),
    call('GET', '/api/reports/summary')
  ]);

  report.totals = {
    users: finalUsers.length,
    productsActive: finalProducts.length,
    lowStock: lowStock.length,
    customers: customersList.length,
    customersInactive: customersList.filter((item) => !item.active).length,
    suppliers: suppliersList.length,
    purchaseOrders: finalOrders.length,
    purchaseOrdersReceived: finalOrders.filter((item) => item.status === 'received').length,
    sales: finalSales.length,
    auditEvents: audit.length,
    summary
  };
  report.settings = await call('GET', '/api/settings');

  console.log(JSON.stringify(report, null, 2));
}

main().catch((error) => {
  console.error(error instanceof Error ? error.message : error);
  process.exit(1);
});
