export const CANONICAL_ROLES = ['admin', 'jefe', 'supervisor', 'economico', 'contador', 'auditor', 'almacenero', 'vendedor'] as const;
export const DEFAULT_ADMIN_USERNAME = 'admin';
export const DEFAULT_ADMIN_PIN = '910409';
export type CanonicalRole = (typeof CANONICAL_ROLES)[number];
/** Los tres últimos códigos se aceptan solo para sesiones y bases legacy. */
export type Role = CanonicalRole | 'manager' | 'operator' | 'reader';
export const PERMISSIONS = ['administration', 'management', 'sales', 'monitoring'] as const;
export type Permission = (typeof PERMISSIONS)[number];
export const CAPABILITIES = [
  'panel_read', 'inventory_read', 'movements_read', 'products_write', 'products_trash',
  'products_purge', 'stock_write', 'stock_clear', 'sales_write', 'stock_adjust',
  'movements_write', 'movements_purge', 'cash_read', 'cash_write', 'cash_reopen',
  'price_history_read', 'reports_read', 'accounting_read', 'accounting_write', 'fx_manage',
  'customers_read', 'customers_write', 'cost_sheets_read', 'cost_sheets_write', 'users_manage',
  'settings_manage', 'system_health_read', 'audit_read', 'backup_create', 'backup_restore',
  'license_manage', 'license_delete'
] as const;
export type Capability = (typeof CAPABILITIES)[number];

export interface User {
  id: string;
  username: string;
  role: Role;
  active: boolean;
  /** Vacío en sesiones legacy; el servidor lo completa en las respuestas nuevas. */
  branch_ids?: string[];
  /** Ausente en sesiones legacy: se derivan los permisos del rol. */
  permissions?: Permission[];
  /** Capacidades granulares; ausente en sesiones legacy. */
  capabilities?: Capability[];
  permissions_overridden?: boolean;
}

export interface UserUpdateInput {
  role?: Role;
  active?: boolean;
  password?: string;
  /** Omiso o null conservan el override; [] explícito no concede módulos. */
  permissions?: Permission[] | null;
  /** Capacidades granulares; no se combina con permissions. */
  capabilities?: Capability[] | null;
  /** Quita el override y vuelve a heredar los permisos del rol. */
  reset_permissions?: boolean;
}

export interface ListPagination {
  limit?: number;
  offset?: number;
}

export interface PageResult<T> {
  items: T[];
  total: number | null;
  limit: number;
  offset: number;
}

export interface UserInput {
  username: string;
  password: string;
  role: Role;
  /** Omiso o null heredan el rol; [] explícito no concede módulos. */
  permissions?: Permission[] | null;
  /** Capacidades granulares; no se combina con permissions. */
  capabilities?: Capability[] | null;
}

export interface Branch {
  id: string;
  name: string;
  active: boolean;
  created_at: string;
}

export interface BranchListResponse {
  branches: Branch[];
  active_branch_id: string;
}

export interface Product {
  id: string;
  /** Opcional solo para compatibilidad con cachés y fixtures legacy. */
  branch_id?: string;
  sku: string;
  /** Código de barras independiente; null cuando no consta. */
  codigo_barras?: string | null;
  name: string;
  category: string | null;
  price_cents: number;
  standard_cost_cents?: number;
  stock_on_hand_milesimas: number;
  stock_reserved_milesimas: number;
  low_stock_threshold_milesimas: number;
  active: boolean;
  revision: number;
  updated_at: string;
}

export interface ProductInput {
  sku: string;
  codigo_barras?: string | null;
  name: string;
  category?: string | null;
  price_cents: number;
  standard_cost_cents?: number;
  stock_on_hand_milesimas: number;
  low_stock_threshold_milesimas: number;
  expected_revision?: number;
}

export interface StockInput {
  delta_milesimas: number;
  reason: string;
  expected_revision: number;
}

export interface SaleLineInput {
  product_id: string;
  quantity_milesimas: number;
  unit_price_cents: number;
}

export interface SaleLine extends SaleLineInput {
  id: string;
  product_name?: string | null;
  product_sku?: string | null;
  product_codigo_barras?: string | null;
  line_total_cents: number;
}

export interface Sale {
  id: string;
  branch_id?: string;
  lines: SaleLine[];
  total_cents: number;
  revision: number;
  created_at: string;
}

export interface SaleOptions {
  customer_id?: string | null;
  payment_method?: string | null;
  notes?: string | null;
  discount_cents?: number;
  tax_cents?: number;
  discount_basis_points?: number;
  tax_basis_points?: number;
}

export interface SaleMetadata {
  sale_id: string;
  status: 'completed' | 'cancelled' | string;
  customer_id: string | null;
  customer_name?: string | null;
  payment_method: string | null;
  notes: string | null;
  discount_cents: number;
  tax_cents: number;
  revision: number;
  updated_at: string;
  cancelled_at: string | null;
  cancellation_reason: string | null;
}

export interface SaleDetail {
  sale: Sale;
  metadata: SaleMetadata;
}

export interface CancelSaleInput {
  expected_revision: number;
  reason: string;
}

export interface Summary {
  products: number;
  low_stock: number;
  sales_today: number;
  revenue_today_cents: number;
  inventory_value_cents: number;
}

export interface AuthResponse {
  token: string;
  user: User;
  expires_at?: number;
}

export interface AuthStatus {
  needs_setup: boolean;
  /** Opcional para compatibilidad con servidores que aún no lo devuelven. */
  needs_owner_setup?: boolean;
}

export interface OwnerSetupInput {
  admin_username: string;
  admin_password: string;
  username: string;
  password: string;
  password_confirmation?: string;
}

export interface Contact {
  id: string;
  branch_id?: string;
  name: string;
  email: string | null;
  phone: string | null;
  active: boolean;
  revision: number;
  updated_at: string;
}

export interface ContactInput {
  name: string;
  email?: string | null;
  phone?: string | null;
  expected_revision?: number;
}

export interface Settings {
  currency: string;
  locale: string;
  time_zone: string;
  utc_offset_minutes: number;
}

export interface ReportDay {
  day: string;
  sales_count: number;
  total_cents: number;
}

export interface ReportProduct {
  product_id: string;
  product_name: string;
  quantity_milesimas: number;
  total_cents: number;
}

export interface AdvancedReport {
  from_ms: number;
  to_ms: number;
  sales_count: number;
  total_cents: number;
  average_ticket_cents: number;
  days: ReportDay[];
  top_products: ReportProduct[];
}

export interface AuditEvent {
  id: string;
  actor_id: string;
  action: string;
  entity_type: string;
  entity_id: string;
  created_at: string;
}

export interface Tombstone {
  entity_type: string;
  entity_id: string;
}

export interface StockReservation {
  id: string;
  product_id: string;
  branch_id?: string;
  quantity_milesimas: number;
  consumed_quantity_milesimas?: number;
  status: 'active' | 'consumed' | 'released' | string;
  sale_id: string | null;
  created_at: string;
  updated_at: string;
}

export interface StockTransfer {
  id: string;
  product_id: string;
  from_branch_id: string;
  to_branch_id: string;
  quantity_milesimas: number;
  status: 'pending' | 'completed' | string;
  created_at: string;
  completed_at: string | null;
}

export interface StockMovement {
  id: string;
  product_id: string;
  /** Opcional solo al leer cachés o respaldos legacy. */
  branch_id?: string;
  quantity_delta_milesimas: number;
  reason: string;
  created_at: string;
  /** null para movimientos activos; presente al enviarlos a la papelera. */
  deleted_at?: string | null;
}

export type BusinessModule = 'cuadre' | 'contabilidad' | 'monedas' | 'precios' | 'fichas-costo' | 'fiados' | 'licencia' | 'impresiones';
export type BusinessData = Record<string, unknown>;

export interface BusinessRecord {
  module: BusinessModule;
  id: string;
  branch_id: string;
  data: BusinessData;
  revision: number;
  created_at: string;
  updated_at: string;
  deleted_at: string | null;
}

export interface SystemHealth {
  status: string;
  database: string;
  active_users: number;
  active_branches: number;
  business_records: number;
  time: string;
}

export interface ReservationConsumption {
  reservation_id: string;
  sale_id: string;
  quantity_milesimas: number;
}

export interface OperationReceipt {
  operation_key: string;
  request_body: string | null;
  response_body: string | null;
  created_at: string;
}

/** forma básica/legacy; el endpoint actual devuelve ExtendedSyncChanges. */
export interface SyncChanges {
  products: Product[];
  sales: Sale[];
  server_time_ms: number;
  customers?: Contact[];
  branches?: Branch[];
  reservations?: StockReservation[];
  transfers?: StockTransfer[];
  reservation_consumptions?: ReservationConsumption[];
  sale_details?: SaleDetail[];
  stock_movements?: StockMovement[];
  business_records?: BusinessRecord[];
  settings?: Settings;
  tombstones?: Tombstone[];
}

/** DTO completo serializado por ExtendedSyncChanges en el servidor Rust. */
export interface ExtendedSyncChanges extends SyncChanges {
  customers: Contact[];
  branches: Branch[];
  reservations: StockReservation[];
  transfers: StockTransfer[];
  reservation_consumptions: ReservationConsumption[];
  sale_details: SaleDetail[];
  stock_movements: StockMovement[];
  business_records: BusinessRecord[];
  settings: Settings;
  tombstones: Tombstone[];
}

export interface BackupUser {
  id: string;
  username: string;
  password_hash: string;
  role: string;
  active: boolean;
  created_at: string;
  branch_ids: string[];
  /** null hereda el rol; una cadena JSON conserva el override del respaldo. */
  permission_overrides: string | null;
}

/*
 * Los tipos de entrada reflejan los defaults de serde al deserializar. No
 * deben reutilizarse para la respuesta de GET /api/backup, donde Serde sí
 * serializa todos los campos, incluidos los arrays y los null.
 *
 * v3 usa milésimas. v1/v2 son un contrato separado: sus campos legacy son
 * unidades enteras y se convierten explícitamente en el servidor/importador.
 */
export type ProductBackupInput = Omit<Product, 'branch_id' | 'codigo_barras' | 'category' | 'standard_cost_cents'> &
  Partial<Pick<Product, 'branch_id' | 'codigo_barras' | 'category' | 'standard_cost_cents'>>;

export type SaleLineBackupInput = Omit<SaleLine, 'product_name' | 'product_sku' | 'product_codigo_barras'> &
  Partial<Pick<SaleLine, 'product_name' | 'product_sku' | 'product_codigo_barras'>>;

export type SaleBackupInput = Omit<Sale, 'lines'> & { lines: SaleLineBackupInput[] };

export type SaleMetadataBackupInput = Pick<SaleMetadata, 'sale_id' | 'status' | 'revision' | 'updated_at'> &
  Partial<Omit<SaleMetadata, 'sale_id' | 'status' | 'revision' | 'updated_at'>>;

export interface SaleDetailBackupInput {
  sale: SaleBackupInput;
  metadata: SaleMetadataBackupInput;
}

export type ContactBackupInput = Omit<Contact, 'branch_id' | 'email' | 'phone'> &
  Partial<Pick<Contact, 'branch_id' | 'email' | 'phone'>>;

export type StockMovementBackupInput = Omit<StockMovement, 'branch_id'> &
  Partial<Pick<StockMovement, 'branch_id'>>;

export type StockReservationBackupInput = Omit<StockReservation, 'branch_id' | 'consumed_quantity_milesimas' | 'sale_id'> &
  Partial<Pick<StockReservation, 'branch_id' | 'consumed_quantity_milesimas' | 'sale_id'>>;

export type StockTransferBackupInput = Omit<StockTransfer, 'completed_at'> &
  Partial<Pick<StockTransfer, 'completed_at'>>;

export type BackupUserBackupInput = Omit<BackupUser, 'branch_ids' | 'permission_overrides'> &
  Partial<Pick<BackupUser, 'branch_ids' | 'permission_overrides'>>;

/** Registros operativos aceptados en backups; serde permite omitir deleted_at. */
export type BusinessRecordBackupInput = Omit<BusinessRecord, 'deleted_at'> & {
  deleted_at?: string | null;
};

export type OperationReceiptBackupInput = Omit<OperationReceipt, 'request_body' | 'response_body'> &
  Partial<Pick<OperationReceipt, 'request_body' | 'response_body'>>;

/** Backup v3 emitido por el servidor y aceptado sin conversión. */
export interface BackupV3Input {
  format_version: 3;
  created_at: string;
  products: ProductBackupInput[];
  sales: SaleDetailBackupInput[];
  customers: ContactBackupInput[];
  settings: Settings;
  branches?: Branch[];
  business_records?: BusinessRecordBackupInput[];
  stock_movements?: StockMovementBackupInput[];
  reservations?: StockReservationBackupInput[];
  transfers?: StockTransferBackupInput[];
  reservation_consumptions?: ReservationConsumption[];
  users?: BackupUserBackupInput[];
  audit_events?: AuditEvent[];
  operation_receipts?: OperationReceiptBackupInput[];
}

export type LegacyProductBackupInput = Omit<
  Product,
  'stock_on_hand_milesimas' | 'stock_reserved_milesimas' | 'low_stock_threshold_milesimas' | 'codigo_barras'
> & {
  stock_on_hand: number;
  stock_reserved: number;
  low_stock_threshold: number;
  /** No se mezcla con el identificador nuevo en un respaldo legacy. */
  codigo_barras?: never;
};

export type LegacySaleLineBackupInput = Omit<SaleLine, 'quantity_milesimas' | 'product_codigo_barras'> & {
  quantity: number;
  product_codigo_barras?: never;
};

export type LegacySaleBackupInput = Omit<Sale, 'lines'> & { lines: LegacySaleLineBackupInput[] };

export interface LegacySaleDetailBackupInput {
  sale: LegacySaleBackupInput;
  metadata: SaleMetadataBackupInput;
}

export type LegacyStockMovementBackupInput = Omit<StockMovement, 'quantity_delta_milesimas'> & {
  quantity_delta: number;
  quantity_delta_milesimas?: never;
};

export type LegacyStockReservationBackupInput = Omit<
  StockReservation,
  'quantity_milesimas' | 'consumed_quantity_milesimas'
> & {
  quantity: number;
  consumed_quantity?: number;
  quantity_milesimas?: never;
  consumed_quantity_milesimas?: never;
};

export type LegacyReservationConsumption = Omit<ReservationConsumption, 'quantity_milesimas'> & {
  quantity: number;
  quantity_milesimas?: never;
};

export type LegacyStockTransferBackupInput = Omit<StockTransfer, 'quantity_milesimas'> & {
  quantity: number;
  quantity_milesimas?: never;
};

/** Backup legacy v1/v2; la conversión a milésimas es explícita en restore. */
export interface LegacyBackupInput {
  format_version: 1 | 2;
  created_at: string;
  products: LegacyProductBackupInput[];
  sales: LegacySaleDetailBackupInput[];
  customers: ContactBackupInput[];
  settings: Settings;
  branches?: Branch[];
  business_records?: BusinessRecordBackupInput[];
  stock_movements?: LegacyStockMovementBackupInput[];
  reservations?: LegacyStockReservationBackupInput[];
  transfers?: LegacyStockTransferBackupInput[];
  reservation_consumptions?: LegacyReservationConsumption[];
  users?: BackupUserBackupInput[];
  audit_events?: AuditEvent[];
  operation_receipts?: OperationReceiptBackupInput[];
}

/** Respaldo aceptado por POST /api/backup/restore. */
export type BackupInput = BackupV3Input | LegacyBackupInput;

/** Instantánea completa devuelta por GET /api/backup. */
export interface Backup {
  format_version: 3;
  created_at: string;
  products: Product[];
  sales: SaleDetail[];
  customers: Contact[];
  settings: Settings;
  branches: Branch[];
  business_records: BusinessRecord[];
  stock_movements: StockMovement[];
  reservations: StockReservation[];
  transfers: StockTransfer[];
  reservation_consumptions: ReservationConsumption[];
  users: BackupUser[];
  audit_events: AuditEvent[];
  operation_receipts: OperationReceipt[];
}

export interface RestoreResult {
  restored: boolean;
}
