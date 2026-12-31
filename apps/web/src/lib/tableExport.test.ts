import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { exportTableExcel, exportTablePdf } from './tableExport.ts';

interface CapturedDownload {
  blob: Blob;
  filename: string;
  clicked: boolean;
  removed: boolean;
}

const downloads: CapturedDownload[] = [];

beforeEach(() => {
  downloads.length = 0;
  vi.spyOn(URL, 'createObjectURL').mockImplementation((blob) => {
    const download = { blob, filename: '', clicked: false, removed: false } as CapturedDownload;
    downloads.push(download);
    return `blob:test-${downloads.length}`;
  });
  vi.spyOn(URL, 'revokeObjectURL').mockImplementation(() => undefined);
  vi.spyOn(HTMLAnchorElement.prototype, 'click').mockImplementation(() => {
    downloads.at(-1)!.clicked = true;
  });
  vi.spyOn(HTMLAnchorElement.prototype, 'remove').mockImplementation(() => {
    downloads.at(-1)!.removed = true;
  });
  vi.spyOn(document.body, 'appendChild').mockImplementation((node) => {
    downloads.at(-1)!.filename = (node as HTMLAnchorElement).download;
    return node;
  });
});

afterEach(() => {
  vi.restoreAllMocks();
  vi.useRealTimers();
});

describe('exportación de tablas', () => {
  it('exporta PDF con nombre normalizado, escape y descarga revocable', async () => {
    vi.useFakeTimers();
    vi.spyOn(Date, 'now').mockReturnValue(1234);
    const input = { title: 'Reporte (diario)', headers: ['Producto', 'Total'], rows: [[String.raw`A\\B (uno)`, 12.5]] };

    exportTablePdf(input);

    expect(downloads).toHaveLength(1);
    expect(downloads[0].filename).toBe('vxp-1234.pdf');
    expect(downloads[0].clicked).toBe(true);
    expect(downloads[0].removed).toBe(true);
    expect(downloads[0].blob.type).toBe('application/pdf');
    const pdf = await downloads[0].blob.text();
    expect(pdf).toContain('Reporte \\(diario\\)');
    expect(pdf).toContain(String.raw`A\\\\B \(uno\) | 12.5`);
    expect(pdf).toContain('xref');
    vi.runAllTimers();
    expect(URL.revokeObjectURL).toHaveBeenCalledWith('blob:test-1');
  });

  it('mantiene extensión PDF y paginación de 38 filas', async () => {
    const rows = Array.from({ length: 40 }, (_, index) => [`Fila ${index + 1}`, index]);
    exportTablePdf({ title: 'Paginación', headers: ['Fila', 'Valor'], rows, filename: 'ventas.pdf' });

    expect(downloads[0].filename).toBe('ventas.pdf');
    const pdf = await downloads[0].blob.text();
    expect(pdf).toContain('/Count 2');
    expect(pdf).toContain('Fila 38 | 37');
    expect(pdf).toContain('Fila 40 | 39');
  });

  it('genera un PDF vacío con guiones y valores nulos vacíos', async () => {
    exportTablePdf({ title: 'Sin datos', headers: ['A', 'B'], rows: [], filename: 'empty.pdf' });
    expect(await downloads[0].blob.text()).toContain('? | ?');

    exportTableExcel({ title: 'Vacío', headers: ['A', 'B'], rows: [[null, undefined]], filename: 'empty.xls' });
    expect(await downloads[1].blob.text()).toContain('<td></td><td></td>');
  });

  it('exporta SpreadsheetML con escape XML y celdas alineadas', async () => {
    exportTableExcel({
      title: 'Excel',
      headers: ['Descripción & <tipo>', 'Valor'],
      rows: [['Café "A" & té', 7], ['Sin valor', null]],
      filename: 'reporte'
    });

    expect(downloads[0].filename).toBe('reporte.xls');
    expect(downloads[0].blob.type).toBe('application/vnd.ms-excel;charset=utf-8');
    const html = await downloads[0].blob.text();
    expect(html).toContain('Descripcion &amp; &lt;tipo&gt;');
    expect(html).toContain('Cafe &quot;A&quot; &amp; te');
    expect(html).toContain('<td>Sin valor</td><td></td>');
  });

  it('usa nombre predeterminado XLS y fila vacía cuando no hay datos', async () => {
    vi.spyOn(Date, 'now').mockReturnValue(99);
    exportTableExcel({ title: 'Excel', headers: ['A'], rows: [] });

    expect(downloads[0].filename).toBe('vxp-99.xls');
    expect(await downloads[0].blob.text()).toContain('<tbody><tr><td></td></tr></tbody>');
  });
});
