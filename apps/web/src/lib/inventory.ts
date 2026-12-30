import type { StockReservation } from './types';

/** La UI solo ofrece liberar una reserva que el servidor puede aceptar. */
export function canReleaseReservation(
  reservation: Pick<StockReservation, 'status' | 'sale_id' | 'consumed_quantity_milesimas'>
): boolean {
  return reservation.status === 'active' &&
    !reservation.sale_id &&
    (reservation.consumed_quantity_milesimas ?? 0) === 0;
}
