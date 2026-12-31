<script lang="ts">
  import {
    DETAIL_MODES,
    detailMode,
    detailModeLabel,
    selectDetailMode,
    syncDetailMode,
    type DetailMode
  } from '#lib/detailMode.ts';

  interface Props { path?: string }
  let { path = '/' }: Props = $props();

  $effect(() => { syncDetailMode(path); });

  function change(event: Event): void {
    const value = (event.currentTarget as HTMLSelectElement).value;
    if ((DETAIL_MODES as readonly string[]).includes(value)) {
      selectDetailMode(path, value as DetailMode);
    }
  }
</script>

<label class="detail-mode-control">
  <span class="sr-only">Detalle de la pantalla</span>
  <select
    class="detail-mode-select"
    aria-label="Detalle de la pantalla"
    value={$detailMode}
    onchange={change}
  >
    {#each DETAIL_MODES as mode}
      <option value={mode}>{detailModeLabel(mode)}</option>
    {/each}
  </select>
</label>
