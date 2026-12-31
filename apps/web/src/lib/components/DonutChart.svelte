<script lang="ts">
  import { formatMoney } from '#lib/format.ts';
  import { formatQuantity } from '#lib/format.ts';
  import type { DashboardSlice } from '#lib/dashboard.ts';

  interface Props {
    slices: DashboardSlice[];
    label: string;
    valueKind?: 'money' | 'quantity';
    centerLabel?: string;
  }
  let { slices, label, valueKind = 'money', centerLabel = '' }: Props = $props();
  const radius = 54;
  const circumference = 2 * Math.PI * radius;
  // Barras y líneas usan acento/hover; las categorías de la dona necesitan
  // colores semánticos distinguibles entre segmentos adyacentes.
  const colors = ['var(--chart)', 'var(--success)', 'var(--warning-text)', 'var(--info)', 'var(--danger)'];

  function valueText(value: number): string {
    return valueKind === 'money' ? formatMoney(value) : formatQuantity(value * 1000);
  }
  function offset(index: number): number {
    return slices.slice(0, index).reduce((sum, slice) => sum + slice.percent * circumference, 0);
  }
</script>

<div class="donut-chart">
  <svg viewBox="0 0 140 140" role="img" aria-label={label}>
    <circle cx="70" cy="70" r={radius} fill="none" stroke="var(--surface-alt)" stroke-width="18" />
    {#each slices as slice, index}
      <circle
        cx="70" cy="70" r={radius} fill="none"
        stroke={colors[index % colors.length]} stroke-width="18"
        stroke-dasharray={`${slice.percent * circumference} ${circumference}`}
        stroke-dashoffset={-offset(index)}
        transform="rotate(-90 70 70)"
      ><title>{slice.label}: {valueText(slice.value)} ({Math.round(slice.percent * 100)}%)</title></circle>
    {/each}
    {#if centerLabel}<text x="70" y="75" text-anchor="middle" class="donut-center">{centerLabel}</text>{/if}
  </svg>
  <ul class="donut-legend">
    {#each slices as slice, index}
      <li><span class="legend-dot" style={`background:${colors[index % colors.length]}`}></span><span>{slice.label}</span><strong>{valueText(slice.value)} · {Math.round(slice.percent * 100)}%</strong></li>
    {/each}
  </ul>
</div>

<style>
  .donut-chart { display: grid; grid-template-columns: minmax(120px, 160px) minmax(0, 1fr); align-items: center; gap: 1rem; }
  svg { width: 100%; max-height: 170px; }
  .donut-center { fill: var(--text); font-size: 12px; font-weight: 700; }
  .donut-legend { display: grid; gap: .45rem; margin: 0; padding: 0; list-style: none; }
  .donut-legend li { display: grid; grid-template-columns: auto minmax(0, 1fr) auto; align-items: center; gap: .4rem; font-size: .76rem; }
  .donut-legend strong { color: var(--text); font-weight: 700; text-align: right; }
  .legend-dot { width: 9px; height: 9px; border-radius: 50%; }
  @media (max-width: 480px) { .donut-chart { grid-template-columns: 1fr; justify-items: center; } .donut-legend { width: 100%; } }
</style>
