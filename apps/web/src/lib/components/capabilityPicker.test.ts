import { cleanup, fireEvent, render, screen } from '@testing-library/svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';
import CapabilityPicker from './CapabilityPicker.svelte';

describe('CapabilityPicker', () => {
  afterEach(() => cleanup());

  it('agrega y retira capacidades sin alterar las demás', async () => {
    const onChange = vi.fn();
    const view = render(CapabilityPicker, {
      value: ['panel_read'],
      onChange
    });

    await fireEvent.click(screen.getByRole('checkbox', { name: 'Panel y consulta general' }));
    expect(onChange).toHaveBeenLastCalledWith([]);
    view.unmount();

    const add = vi.fn();
    render(CapabilityPicker, { value: [], onChange: add });
    await fireEvent.click(screen.getByRole('checkbox', { name: 'Crear y editar productos' }));
    expect(add).toHaveBeenLastCalledWith(['products_write']);
  });

  it('impide delegar capacidades reservadas a Admin', async () => {
    const onChange = vi.fn();
    render(CapabilityPicker, { value: [], onChange, developerOnly: true });

    const reopen = screen.getByRole('checkbox', { name: /Reabrir un día cerrado/ });
    const removeLicense = screen.getByRole('checkbox', { name: /Licencia: eliminar/ });
    expect(reopen).toBeDisabled();
    expect(removeLicense).toBeDisabled();
    await fireEvent.click(reopen);
    expect(onChange).not.toHaveBeenCalled();
  });

  it('permite retirar una capacidad reservada ya asignada a Admin', async () => {
    const onChange = vi.fn();
    render(CapabilityPicker, {
      value: ['cash_reopen'],
      onChange,
      developerOnly: true
    });

    const reopen = screen.getByRole('checkbox', { name: /Reabrir un día cerrado/ });
    expect(reopen).toBeEnabled();
    await fireEvent.click(reopen);
    expect(onChange).toHaveBeenLastCalledWith([]);
  });
});
