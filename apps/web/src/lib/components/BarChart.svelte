<script lang="ts">
  import { formatMoney } from '#lib/format.ts';
  import type { DashboardPoint } from '#lib/dashboard.ts';

  interface Props { data: DashboardPoint[]; label: string }
  let { data, label }: Props = $props();
  const width = 640;
  const height = 220;
  const base = 178;
  let maximum = $derived(Math.max(...data.map((point) => point.value), 1));
  let slot = $derived(data.length ? width / data.length : width);
  function barHeight(value: number): number {
    return Math.max(value > 0 ? 4 : 0, (value / maximum) * 145);
  }
</script>

<div class="bar-chart" role="img" aria-label={label}>
  {#if data.length}
    <svg viewBox={`0 0 ${width} ${height}`} aria-hidden="true">
      <line x1="0" x2={width} y1={base} y2={base} class="chart-axis" />
      {#each data as point, index}
        <rect x={index * slot + slot * 0.18} y={base - barHeight(point.value)} width={slot * 0.64} height={barHeight(point.value)} rx="5" class="chart-bar">
          <title>{point.label}: {formatMoney(point.value)}</title>
        </rect>
        <text x={index * slot + slot / 2} y="204" text-anchor="middle" class="chart-label">{point.label}</text>
      {/each}
    </svg>
  {:else}
    <p class="small muted">Sin ventas en este período</p>
  {/if}
</div>

<style>
  .bar-chart { width: 100%; min-height: 180px; }
  svg { width: 100%; height: auto; overflow: visible; }
  .chart-axis { stroke: var(--chart-grid); stroke-width: 1; }
  .chart-bar { fill: var(--chart); }
  .chart-bar:hover { fill: var(--chart-strong); }
  .chart-label { fill: var(--muted); font-size: 11px; }
</style>
