export type Role = 'admin' | 'manager' | 'operator' | 'reader';

export interface User {
  id: string;
  username: string;
  role: Role;
  active: boolean;
  /** Vacío en sesiones legacy; el servidor lo completa en las respuestas nuevas. */
  branch_ids?: string[];
}

export interface UserUpdateInput {
  role?: Role;
  active?: boolean;
  password?: string;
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
  name: string;
  category: string | null;
  price_cents: number;
  standard_cost_cents?: number;
  stock_on_hand: number;
  stock_reserved: number;
  low_stock_threshold: number;
  active: boolean;
  revision: number;
  updated_at: string;
}

export interface ProductInput {
  sku: string;
  name: string;
  category?: string | null;
  price_cents: number;
  standard_cost_cents?: number;
  stock_on_hand: number;
  low_stock_threshold: number;
  expected_revision?: number;
}

export interface StockInput {
  delta: number;
  reason: string;
  expected_revision: number;
}

export interface SaleLineInput {
  product_id: string;
  quantity: number;
  unit_price_cents: number;
}

export interface SaleLine extends SaleLineInput {
  id: string;
  product_name?: string | null;
  product_sku?: string | null;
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
  quantity: number;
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
  quantity: number;
  consumed_quantity?: number;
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
  quantity: number;
  status: 'pending' | 'completed' | string;
  created_at: string;
  completed_at: string | null;
}

export interface SyncChanges {
  products: Product[];
  sales: Sale[];
  server_time_ms: number;
  customers?: Contact[];
  branches?: Branch[];
  reservations?: StockReservation[];
  transfers?: StockTransfer[];
  reservation_consumptions?: Array<{
    reservation_id: string;
    sale_id: string;
    quantity: number;
  }>;
  sale_details?: SaleDetail[];
  settings?: Settings;
  tombstones?: Tombstone[];
}

export interface BackupUser {
  id: string;
  username: string;
  password_hash: string;
  role: string;
  active: boolean;
  created_at: string;
  branch_ids?: string[];
}

export interface Backup {
  format_version: number;
  created_at: string;
  products: Product[];
  sales: SaleDetail[];
  customers: Contact[];
  settings: Settings;
  branches?: Branch[];
  stock_movements?: Array<{
    id: string;
    product_id: string;
    branch_id?: string;
    quantity_delta: number;
    reason: string;
    created_at: string;
  }>;
  reservations?: StockReservation[];
  transfers?: StockTransfer[];
  reservation_consumptions?: Array<{
    reservation_id: string;
    sale_id: string;
    quantity: number;
  }>;
  users?: BackupUser[];
  audit_events?: AuditEvent[];
  operation_receipts?: Array<{
    operation_key: string;
    request_body?: string | null;
    response_body?: string | null;
    created_at: string;
  }>;
}

export interface RestoreResult {
  restored: boolean;
}
