export type ExportValue = string | number | null | undefined;
export interface TableExportInput {
  title: string;
  headers: string[];
  rows: ExportValue[][];
  filename?: string;
}

function ascii(value: unknown): string {
  return String(value ?? '')
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .replace(/[^\x20-\x7E]/g, '?');
}

function xml(value: unknown): string {
  return ascii(value).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
}

function download(blob: Blob, filename: string): void {
  const url = URL.createObjectURL(blob);
  const anchor = document.createElement('a');
  anchor.href = url;
  anchor.download = filename;
  document.body.appendChild(anchor);
  anchor.click();
  anchor.remove();
  window.setTimeout(() => URL.revokeObjectURL(url), 0);
}

function pdfEscape(value: unknown): string {
  return ascii(value).replace(/\\/g, '\\\\').replace(/\(/g, '\\(').replace(/\)/g, '\\)');
}

function pdfDocument(input: TableExportInput): Blob {
  const rows = input.rows.length ? input.rows : [input.headers.map(() => '—')];
  const pages: ExportValue[][][] = [];
  for (let index = 0; index < rows.length; index += 38) pages.push(rows.slice(index, index + 38));
  if (!pages.length) pages.push([]);

  const objects: string[] = [];
  const pageIds = pages.map((_, index) => 4 + index * 2);
  objects[1] = '<< /Type /Catalog /Pages 2 0 R >>';
  objects[2] = `<< /Type /Pages /Count ${pages.length} /Kids [${pageIds.map((id) => `${id} 0 R`).join(' ')}] >>`;
  objects[3] = '<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>';

  pages.forEach((pageRows, index) => {
    const pageId = 4 + index * 2;
    const contentId = pageId + 1;
    const lines = [
      `BT /F1 16 Tf 36 756 Td (${pdfEscape(input.title)}) Tj`,
      `/F1 9 Tf 0 -24 Td (${pdfEscape(input.headers.join(' | '))}) Tj`,
      ...pageRows.map((row) => `0 -15 Td (${pdfEscape(row.join(' | '))}) Tj`),
      'ET'
    ];
    const stream = lines.join('\n');
    objects[pageId] = `<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 3 0 R >> >> /Contents ${contentId} 0 R >>`;
    objects[contentId] = `<< /Length ${stream.length} >>\nstream\n${stream}\nendstream`;
  });

  let pdf = '%PDF-1.4\n';
  const offsets: number[] = [0];
  for (let id = 1; id < objects.length; id += 1) {
    if (!objects[id]) continue;
    offsets[id] = pdf.length;
    pdf += `${id} 0 obj\n${objects[id]}\nendobj\n`;
  }
  const xref = pdf.length;
  pdf += `xref\n0 ${objects.length}\n0000000000 65535 f \n`;
  for (let id = 1; id < objects.length; id += 1) {
    pdf += `${String(offsets[id] || 0).padStart(10, '0')} 00000 n \n`;
  }
  pdf += `trailer\n<< /Size ${objects.length} /Root 1 0 R >>\nstartxref\n${xref}\n%%EOF`;
  return new Blob([pdf], { type: 'application/pdf' });
}

/** Exporta la tabla visible sin depender de un servicio externo. */
export function exportTablePdf(input: TableExportInput): void {
  const filename = input.filename || `vxp-${Date.now()}.pdf`;
  download(pdfDocument({ ...input, filename: filename.endsWith('.pdf') ? filename : `${filename}.pdf` }), filename.endsWith('.pdf') ? filename : `${filename}.pdf`);
}

/** Excel puede abrir esta hoja SpreadsheetML/HTML sin herramientas adicionales. */
export function exportTableExcel(input: TableExportInput): void {
  const rows = input.rows.length ? input.rows : [input.headers.map(() => '')];
  const html = `<html xmlns:x="urn:schemas-microsoft-com:office:excel"><head><meta charset="utf-8"></head><body><table><thead><tr>${input.headers.map((header) => `<th>${xml(header)}</th>`).join('')}</tr></thead><tbody>${rows.map((row) => `<tr>${input.headers.map((_, index) => `<td>${xml(row[index])}</td>`).join('')}</tr>`).join('')}</tbody></table></body></html>`;
  const filename = input.filename || `vxp-${Date.now()}.xls`;
  const normalized = filename.endsWith('.xls') ? filename : `${filename}.xls`;
  download(new Blob([html], { type: 'application/vnd.ms-excel;charset=utf-8' }), normalized);
}
