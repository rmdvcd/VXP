export interface SwipePoints {
  startX: number;
  startY: number;
  endX: number;
  endY: number;
}

export type SwipeAction = 'none' | 'open-menu' | 'close-menu' | 'previous' | 'next';

/** Clasifica gestos horizontales sin ejecutar navegación desde campos o tablas. */
export function classifySwipe(points: SwipePoints, menuOpen: boolean, landscape: boolean): SwipeAction {
  if (!landscape) return 'none';
  const dx = points.endX - points.startX;
  const dy = points.endY - points.startY;
  if (Math.abs(dx) < 60 || Math.abs(dx) < Math.abs(dy) * 1.4) return 'none';
  if (menuOpen && dx < 0) return 'close-menu';
  if (!menuOpen && points.startX <= 64 && dx > 0) return 'open-menu';
  if (menuOpen) return 'none';
  return dx > 0 ? 'previous' : 'next';
}

export function adjacentPath(paths: string[], current: string, direction: 'previous' | 'next'): string | null {
  const index = paths.indexOf(current);
  if (index < 0 || paths.length < 2) return null;
  const next = direction === 'next' ? index + 1 : index - 1;
  if (next < 0 || next >= paths.length) return null;
  return paths[next];
}
