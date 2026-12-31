import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { designTokens } from './designTokens.ts';
import { downloadPromotionalCard } from './promotionalCard.ts';

type CanvasContext = Pick<CanvasRenderingContext2D, 'fillRect' | 'fillText' | 'measureText'> & {
  fillStyle: string;
  font: string;
};

describe('tarjeta promocional', () => {
  let context: CanvasContext;
  let blob: Blob | null;
  let anchorClick: ReturnType<typeof vi.spyOn>;

  beforeEach(() => {
    context = {
      fillStyle: '', font: '', fillRect: vi.fn(), fillText: vi.fn(),
      measureText: vi.fn((text: string) => ({ width: text.length * 20 } as TextMetrics))
    };
    blob = new Blob(['png'], { type: 'image/png' });
    vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue(context as unknown as CanvasRenderingContext2D);
    vi.spyOn(HTMLCanvasElement.prototype, 'toBlob').mockImplementation((callback) => callback(blob));
    vi.spyOn(URL, 'createObjectURL').mockReturnValue('blob:vxp-card');
    vi.spyOn(URL, 'revokeObjectURL').mockImplementation(() => undefined);
    anchorClick = vi.spyOn(HTMLAnchorElement.prototype, 'click').mockImplementation(() => undefined);
  });

  afterEach(() => {
    vi.restoreAllMocks();
  });

  it('dibuja con la paleta canónica y descarga un nombre seguro', async () => {
    await downloadPromotionalCard({
      name: 'Café con leche', price: '$12.50', category: 'Bebidas', sku: 'A-1'
    });
    expect(context.fillStyle).toBe(designTokens.light.success);
    expect(context.fillRect).toHaveBeenCalledWith(0, 0, 1080, 1350);
    expect(context.fillText).toHaveBeenCalledWith('SKU: A-1', 128, 930);
    expect(anchorClick).toHaveBeenCalledOnce();
    expect(URL.createObjectURL).toHaveBeenCalledWith(blob);
  });

  it('usa el nombre genérico, limita el texto y informa si no hay blob', async () => {
    await downloadPromotionalCard({ name: 'Producto', price: '$1' });
    expect(context.fillText).toHaveBeenCalledWith('PRODUCTO O SERVICIO', 128, 260);
    blob = null;
    await expect(downloadPromotionalCard({ name: 'Producto', price: '$1' })).rejects.toThrow('No se pudo generar');
  });

  it('informa cuando el canvas no está disponible', async () => {
    vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue(null);
    await expect(downloadPromotionalCard({ name: 'Producto', price: '$1' })).rejects.toThrow('No se pudo crear');
  });
});
