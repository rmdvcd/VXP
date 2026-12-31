import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const cssPath = path.join(root, 'apps/web/src/app.css');
const css = fs.readFileSync(cssPath, 'utf8');

function tokens(theme) {
  const selector = theme === 'dark'
    ? /:root(?:\[data-theme='dark'\]|,\s*:root\[data-theme='dark'\])\s*\{([\s\S]*?)\}/
    : /:root(?:\[data-theme='light'\]|,\s*:root\[data-theme='light'\])\s*\{([\s\S]*?)\}/;
  const match = css.match(selector);
  if (!match) throw new Error(`No se encontró la paleta ${theme} en ${cssPath}`);
  return Object.fromEntries(
    [...match[1].matchAll(/--([\w-]+):\s*(#[0-9a-fA-F]{6})\s*;/g)]
      .map(([, name, value]) => [name, value.toLowerCase()])
  );
}

const palettes = { dark: tokens('dark'), light: tokens('light') };

// Pares de uso real: texto normal y componentes no textuales. El mínimo de
// 4.5 se aplica al texto; foco y gráficos usan el mínimo UI de 3.0.
const pairs = [
  ['text', 'bg', 'texto', 'Texto principal sobre fondo'],
  ['text', 'surface', 'texto', 'Texto principal sobre tarjetas'],
  ['muted', 'bg', 'texto', 'Texto secundario sobre fondo'],
  ['muted', 'surface', 'texto', 'Texto secundario sobre tarjetas'],
  ['muted', 'surface-alt', 'texto', 'Texto secundario sobre superficies alternas'],
  ['primary', 'bg', 'texto', 'Enlaces sobre fondo'],
  ['primary', 'surface', 'texto', 'Enlaces sobre tarjetas'],
  ['primary', 'primary-soft', 'texto', 'Navegación activa'],
  ['primary-strong', 'bg', 'texto', 'Enlaces en hover'],
  ['on-primary', 'primary', 'texto', 'Texto sobre acción primaria'],
  ['on-primary', 'primary-strong', 'texto', 'Texto sobre acción primaria en hover'],
  ['warning-text', 'warning-bg', 'texto', 'Advertencias'],
  ['danger', 'danger-bg', 'texto', 'Errores'],
  ['success', 'success-bg', 'texto', 'Éxito'],
  ['focus', 'bg', 'ui', 'Indicador de foco'],
  ['chart', 'bg', 'ui', 'Barras del gráfico'],
  ['chart-strong', 'bg', 'ui', 'Barras del gráfico en hover'],
  ['stat-featured-text', 'stat-featured-bg', 'texto', 'Tarjeta destacada'],
  ['stat-featured-muted', 'stat-featured-bg', 'texto', 'Nota de tarjeta destacada'],
  ['selection-text', 'selection-bg', 'texto', 'Texto seleccionado']
];

function luminance(hex) {
  const channels = [1, 3, 5].map((offset) => parseInt(hex.slice(offset, offset + 2), 16) / 255);
  const linear = channels.map((value) => value <= 0.04045
    ? value / 12.92
    : ((value + 0.055) / 1.055) ** 2.4);
  return 0.2126 * linear[0] + 0.7152 * linear[1] + 0.0722 * linear[2];
}

function contrast(foreground, background) {
  const values = [luminance(foreground), luminance(background)].sort((a, b) => b - a);
  return (values[0] + 0.05) / (values[1] + 0.05);
}

const rows = [];
for (const theme of ['dark', 'light']) {
  for (const [foreground, background, kind, label] of pairs) {
    const foregroundColor = palettes[theme][foreground];
    const backgroundColor = palettes[theme][background];
    if (!foregroundColor || !backgroundColor) {
      throw new Error(`Falta el token ${theme}: ${!foregroundColor ? foreground : background}`);
    }
    const ratio = contrast(foregroundColor, backgroundColor);
    const minimum = kind === 'texto' ? 4.5 : 3;
    rows.push({
      theme,
      label,
      foreground,
      background,
      foregroundColor,
      backgroundColor,
      ratio,
      minimum,
      ok: ratio + Number.EPSILON >= minimum
    });
  }
}

const failures = rows.filter((row) => !row.ok);
const lines = [
  '# Reporte de contraste WCAG 2.2 AA',
  '',
  'Generado por `node scripts/check-contrast.mjs --write-report` a partir de `apps/web/src/app.css`.',
  'El registro histórico anterior se conserva en `AGENTE.md`; este archivo describe el árbol actual.',
  '',
  `Resultado: ${rows.length} pares, ${failures.length} FAIL. Texto normal: 4.5:1; componentes no textuales: 3:1.`,
  '',
  '| Tema | Uso | Par | Ratio | Mínimo | Resultado |',
  '|---|---|---|---:|---:|---|'
];
for (const row of rows) {
  lines.push(`| ${row.theme} | ${row.label} | \`${row.foreground}\` sobre \`${row.background}\` (${row.foregroundColor} / ${row.backgroundColor}) | ${row.ratio.toFixed(2)} | ${row.minimum.toFixed(1)} | ${row.ok ? 'OK' : 'FAIL'} |`);
}
lines.push('', failures.length ? 'Hay combinaciones que no cumplen AA.' : 'Todos los pares calculados cumplen el mínimo indicado.', '');
const report = lines.join('\n');

if (process.argv.includes('--write-report')) {
  const reportPath = path.join(root, 'artifacts/contrast-report.md');
  fs.mkdirSync(path.dirname(reportPath), { recursive: true });
  fs.writeFileSync(reportPath, report);
  console.log(`Reporte escrito: ${reportPath}`);
}
console.log(report);
if (failures.length) {
  for (const row of failures) {
    console.error(`FAIL ${row.theme}: ${row.foreground} sobre ${row.background}: ${row.ratio.toFixed(2)} < ${row.minimum}`);
  }
  process.exitCode = 1;
} else {
  console.log(`Contrast OK: ${rows.length} pares, 0 FAIL.`);
}
