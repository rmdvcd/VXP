<script lang="ts">
  import { formatMoney } from '#lib/format.ts';

  type Day = { label: string; total: number };
  type Props = { days?: Day[]; chartId?: string };

  let { days = [], chartId = 'revenue' }: Props = $props();

  const width = 720;
  const height = 240;
  const left = 28;
  const right = 28;
  const top = 24;
  const bottom = 42;

  let maxValue = $derived(Math.max(...days.map((day) => day.total), 1));
  let points = $derived(days.map((day, index) => {
    const x = days.length === 1 ? width / 2 : left + (index * (width - left - right)) / (days.length - 1);
    const y = height - bottom - (day.total / maxValue) * (height - top - bottom);
    return { ...day, x, y };
  }));
  let linePath = $derived(smoothPath(points));
  let areaPath = $derived(
    points.length > 0
      ? `${linePath} L ${points[points.length - 1].x} ${height - bottom} L ${points[0].x} ${height - bottom} Z`
      : ''
  );
  let hasRevenue = $derived(days.some((day) => day.total > 0));
  let chartLabel = $derived(
    days.length > 0
      ? `Ingresos de los últimos días: ${days.map((day) => `${day.label}: ${formatMoney(day.total)}`).join(', ')}`
      : 'Sin datos de ventas'
  );

  function smoothPath(pointsToDraw: { x: number; y: number }[]): string {
    if (pointsToDraw.length === 0) return '';
    if (pointsToDraw.length === 1) return `M ${pointsToDraw[0].x} ${pointsToDraw[0].y}`;
    return pointsToDraw.slice(1).reduce((path, point, index) => {
      const previous = pointsToDraw[index];
      const middle = (previous.x + point.x) / 2;
      return `${path} C ${middle} ${previous.y}, ${middle} ${point.y}, ${point.x} ${point.y}`;
    }, `M ${pointsToDraw[0].x} ${pointsToDraw[0].y}`);
  }
</script>

<div class="revenue-chart">
  <svg viewBox={`0 0 ${width} ${height}`} role="img" aria-label={chartLabel}>
    <defs>
      <linearGradient id={`${chartId}-fill`} x1="0" y1="0" x2="0" y2="1">
        <stop offset="0%" stop-color="var(--chart)" stop-opacity=".32" />
        <stop offset="100%" stop-color="var(--chart)" stop-opacity="0" />
      </linearGradient>
    </defs>

    {#each [0.25, 0.5, 0.75] as ratio}
      <line
        class="chart-grid"
        x1={left}
        x2={width - right}
        y1={top + ratio * (height - top - bottom)}
        y2={top + ratio * (height - top - bottom)}
      />
    {/each}

    {#if hasRevenue && points.length > 0}
      <path d={areaPath} fill={`url(#${chartId}-fill)`} />
      <path d={linePath} class="chart-line" vector-effect="non-scaling-stroke" />
      {#each points as point}
        <circle class="chart-point" cx={point.x} cy={point.y} r="4">
          <title>{point.label}: {formatMoney(point.total)}</title>
        </circle>
      {/each}
    {:else}
      <text class="chart-empty" x={width / 2} y={height / 2} text-anchor="middle">Sin ventas en este periodo</text>
    {/if}

    {#each points as point}
      <text class="chart-axis-label" x={point.x} y={height - 12} text-anchor="middle">{point.label}</text>
    {/each}
  </svg>
</div>

<style>
  .revenue-chart { width: 100%; min-height: 220px; }
  .revenue-chart svg { display: block; width: 100%; height: auto; }
  .chart-grid { stroke: var(--chart-grid); stroke-width: 1; }
  .chart-line { fill: none; stroke: var(--chart); stroke-width: 3; stroke-linecap: round; stroke-linejoin: round; }
  .chart-point { fill: var(--surface); stroke: var(--chart); stroke-width: 2; }
  .chart-axis-label, .chart-empty { fill: var(--muted); font-size: 11px; }
  .chart-empty { font-size: 14px; }
</style>
