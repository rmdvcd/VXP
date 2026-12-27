import type { StockReservation } from './types';

/** La UI solo ofrece liberar una reserva que el servidor puede aceptar. */
export function canReleaseReservation(
  reservation: Pick<StockReservation, 'status' | 'sale_id' | 'consumed_quantity'>
): boolean {
  return reservation.status === 'active' &&
    !reservation.sale_id &&
    (reservation.consumed_quantity ?? 0) === 0;
}
