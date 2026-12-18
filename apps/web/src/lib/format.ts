const money = new Intl.NumberFormat('es-ES', {
  style: 'currency',
  currency: 'USD',
  minimumFractionDigits: 2
});

const date = new Intl.DateTimeFormat('es', {
  dateStyle: 'medium',
  timeStyle: 'short'
});

export function formatMoney(cents: number): string {
  return money.format(cents / 100);
}

export function formatDate(value: string | number): string {
  const parsed = typeof value === 'number' ? value : Date.parse(value);
  return Number.isNaN(parsed) ? '—' : date.format(new Date(parsed));
}

export function availableStock(product: { stock_on_hand: number; stock_reserved: number }): number {
  return product.stock_on_hand - product.stock_reserved;
}

export function isLowStock(product: { stock_on_hand: number; stock_reserved: number; low_stock_threshold: number }): boolean {
  return availableStock(product) <= product.low_stock_threshold;
}

export function errorMessage(error: unknown): string {
  return error instanceof Error ? error.message : 'Ocurrió un error inesperado';
}
