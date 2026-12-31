import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { downloadPromotionalCard } from '#lib/promotionalCard.ts';
import PromotionalCard from './components/PromotionalCard.svelte';

vi.mock('#lib/promotionalCard.ts', () => ({ downloadPromotionalCard: vi.fn() }));

const download = vi.mocked(downloadPromotionalCard);

describe('componente de tarjeta promocional', () => {
  beforeEach(() => {
    download.mockReset();
    download.mockResolvedValue(undefined);
  });

  afterEach(() => cleanup());

  it('renderiza valores, valores predeterminados y exporta la imagen', async () => {
    const card = render(PromotionalCard, { name: 'Café', price: '$12.50', category: 'Bebidas', sku: 'A-1' });
    expect(screen.getByText('Bebidas')).toBeInTheDocument();
    expect(screen.getByText('A-1')).toBeInTheDocument();
    const button = screen.getByRole('button', { name: 'Exportar Café como imagen' });
    await fireEvent.click(button);
    await waitFor(() => expect(download).toHaveBeenCalledWith({ name: 'Café', price: '$12.50', category: 'Bebidas', sku: 'A-1' }));
    expect(button).toBeEnabled();
    card.unmount();

    render(PromotionalCard, { name: 'Producto', price: '$1' });
    expect(screen.getByText('Producto o servicio')).toBeInTheDocument();
    expect(screen.queryByText('SKU:')).not.toBeInTheDocument();
  });

  it('deshabilita el botón durante la exportación y muestra errores', async () => {
    let reject!: (reason: Error) => void;
    download.mockReturnValue(new Promise<void>((_, rejectPromise) => { reject = rejectPromise; }));
    render(PromotionalCard, { name: 'Producto', price: '$1' });
    const button = screen.getByRole('button');
    await fireEvent.click(button);
    expect(button).toBeDisabled();
    reject(new Error('Canvas no disponible'));
    expect(await screen.findByRole('alert')).toHaveTextContent('Canvas no disponible');
    await waitFor(() => expect(button).toBeEnabled());
  });

  it('ofrece un mensaje genérico para errores no Error', async () => {
    download.mockRejectedValue('fallo');
    render(PromotionalCard, { name: 'Producto', price: '$1' });
    await fireEvent.click(screen.getByRole('button'));
    expect(await screen.findByRole('alert')).toHaveTextContent('No se pudo exportar la tarjeta.');
  });
});
