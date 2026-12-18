export type Role = 'admin' | 'manager' | 'operator' | 'reader';

export interface User {
  id: string;
  username: string;
  role: Role;
}

export interface Product {
  id: string;
  sku: string;
  name: string;
  category: string | null;
  price_cents: number;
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
  line_total_cents: number;
}

export interface Sale {
  id: string;
  lines: SaleLine[];
  total_cents: number;
  revision: number;
  created_at: string;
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
}

export interface PairingChallenge {
  token: string;
  url: string;
  expires_at: number;
}

export interface Device {
  id: string;
  name: string;
  role: Role;
  created_at: number;
  last_seen_at: number | null;
}

export interface DeviceCredentials {
  id: string;
  name: string;
  role: Role;
  token: string;
}

export interface SyncChanges {
  products: Product[];
  sales: Sale[];
  server_time_ms: number;
}
