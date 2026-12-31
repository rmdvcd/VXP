import { cleanup, fireEvent, render } from '@testing-library/svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';
import PermissionPicker from './PermissionPicker.svelte';

describe('PermissionPicker', () => {
  afterEach(() => {
    cleanup();
    window.history.replaceState({}, '', '/');
  });

  it('muestra los cuatro permisos y conserva los valores existentes en PWA y Desktop', async () => {
    const onChange = vi.fn();

    for (const search of ['', '?app=desktop']) {
      window.history.replaceState({}, '', `/${search}`);
      const view = render(PermissionPicker, {
        value: ['sales', 'monitoring'],
        onChange
      });
      const checkboxes = view.container.querySelectorAll('input[type="checkbox"]');

      expect(checkboxes).toHaveLength(4);
      expect(view.getByText('Permisos de módulos')).toBeInTheDocument();
      expect(view.getByText('Gestión')).toBeInTheDocument();
      expect(view.getByText('Ventas')).toBeInTheDocument();
      expect(view.getByText('Monitoreo')).toBeInTheDocument();
      expect(checkboxes[2]).toBeChecked();
      expect(checkboxes[3]).toBeChecked();

      await fireEvent.click(checkboxes[0]);
      expect(onChange).toHaveBeenLastCalledWith(['sales', 'monitoring', 'administration']);
      cleanup();
    }
  });
});
