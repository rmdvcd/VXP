export interface PromotionalCardData {
  name: string;
  price: string;
  category?: string | null;
  sku?: string | null;
}

function wrapText(context: CanvasRenderingContext2D, text: string, maxWidth: number): string[] {
  const words = text.split(/\s+/).filter(Boolean);
  const lines: string[] = [];
  let line = '';
  for (const word of words) {
    const candidate = line ? `${line} ${word}` : word;
    if (line && context.measureText(candidate).width > maxWidth) {
      lines.push(line);
      line = word;
    } else line = candidate;
  }
  if (line) lines.push(line);
  return lines.slice(0, 4);
}

/** Genera una imagen PNG autónoma para compartir un producto o servicio. */
export async function downloadPromotionalCard(data: PromotionalCardData): Promise<void> {
  const canvas = document.createElement('canvas');
  canvas.width = 1080;
  canvas.height = 1350;
  const context = canvas.getContext('2d');
  if (!context) throw new Error('No se pudo crear la imagen de la tarjeta.');

  context.fillStyle = '#f4f5f9';
  context.fillRect(0, 0, canvas.width, canvas.height);
  context.fillStyle = '#005fb3';
  context.fillRect(0, 0, canvas.width, 24);
  context.fillStyle = '#ffffff';
  context.fillRect(64, 80, 952, 1190);
  context.fillStyle = '#005fb3';
  context.font = '700 54px system-ui, sans-serif';
  context.fillText('VXP', 128, 190);
  context.fillStyle = '#62636a';
  context.font = '500 30px system-ui, sans-serif';
  context.fillText((data.category || 'Producto o servicio').toUpperCase(), 128, 260);

  context.fillStyle = '#26262a';
  context.font = '700 66px system-ui, sans-serif';
  const nameLines = wrapText(context, data.name, 824);
  nameLines.forEach((line, index) => context.fillText(line, 128, 390 + index * 82));

  context.fillStyle = '#005fb3';
  context.font = '700 82px system-ui, sans-serif';
  context.fillText(data.price, 128, 850);
  context.fillStyle = '#62636a';
  context.font = '400 30px system-ui, sans-serif';
  if (data.sku) context.fillText(`SKU: ${data.sku}`, 128, 930);
  context.fillText('Precios expresados en la moneda seleccionada.', 128, 1110);
  context.fillStyle = '#08754f';
  context.font = '600 28px system-ui, sans-serif';
  context.fillText('Venta · atención · calidad', 128, 1170);

  const blob = await new Promise<Blob | null>((resolve) => canvas.toBlob(resolve, 'image/png'));
  if (!blob) throw new Error('No se pudo generar la imagen de la tarjeta.');
  const url = URL.createObjectURL(blob);
  const anchor = document.createElement('a');
  anchor.href = url;
  anchor.download = `vxp-card-${data.name.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '') || 'producto'}.png`;
  document.body.appendChild(anchor);
  anchor.click();
  anchor.remove();
  window.setTimeout(() => URL.revokeObjectURL(url), 0);
}
