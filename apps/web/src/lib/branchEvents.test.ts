import { afterEach, describe, expect, it, vi } from 'vitest';
import { BRANCH_CHANGE_EVENT, announceBranchChange, onBranchChange } from './branchEvents';

describe('eventos de sucursal', () => {
  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it('publica el cambio y cancela la suscripción al desmontar', () => {
    const callback = vi.fn();
    const listener = vi.fn();
    const unsubscribe = onBranchChange(callback);
    window.addEventListener(BRANCH_CHANGE_EVENT, listener);

    announceBranchChange('branch-a');

    expect(callback).toHaveBeenCalledOnce();
    expect(listener).toHaveBeenCalledOnce();
    const event = listener.mock.calls[0][0] as CustomEvent<string>;
    expect(event).toBeInstanceOf(CustomEvent);
    expect(event.detail).toBe('branch-a');

    unsubscribe();
    window.removeEventListener(BRANCH_CHANGE_EVENT, listener);
    announceBranchChange('branch-b');
    expect(callback).toHaveBeenCalledOnce();
    expect(listener).toHaveBeenCalledOnce();
  });

  it('no falla durante el renderizado en el servidor', () => {
    vi.stubGlobal('window', undefined);
    const callback = vi.fn();

    expect(() => announceBranchChange('branch-a')).not.toThrow();
    const unsubscribe = onBranchChange(callback);
    unsubscribe();
    expect(callback).not.toHaveBeenCalled();
  });
});
