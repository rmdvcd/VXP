/** Descarga un Blob y libera su URL después de que el navegador la consuma. */
export function downloadBlob(blob: Blob, filename: string): void {
  const url = URL.createObjectURL(blob);
  const anchor = document.createElement('a');
  anchor.href = url;
  anchor.download = filename;
  try {
    document.body.appendChild(anchor);
    anchor.click();
  } finally {
    anchor.remove();
    // Revocar en el mismo turno puede cancelar la descarga en algunos
    // navegadores; el temporizador conserva el comportamiento de las tablas.
    window.setTimeout(() => URL.revokeObjectURL(url), 0);
  }
}
