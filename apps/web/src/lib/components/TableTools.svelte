<script lang="ts">
  import { exportTableExcel, exportTablePdf, type ExportValue } from '#lib/tableExport.ts';
  import Icon from './Icon.svelte';

  interface Props {
    title: string;
    headers: string[];
    rows: ExportValue[][];
    filename?: string;
    onSort?: () => void;
    onFilter?: () => void;
  }
  let { title, headers, rows, filename, onSort, onFilter }: Props = $props();
</script>

<div class="table-tools" role="toolbar" aria-label={`Herramientas de ${title}`}>
  <button class="icon-button" type="button" aria-label="Ordenar tabla" title="Ordenar" disabled={!onSort} onclick={() => onSort?.()}><Icon name="sort" size={18} /></button>
  <button class="icon-button" type="button" aria-label="Filtrar tabla" title="Filtrar" disabled={!onFilter} onclick={() => onFilter?.()}><Icon name="filter" size={18} /></button>
  <button class="icon-button" type="button" aria-label="Exportar tabla en PDF" title="Exportar PDF" onclick={() => exportTablePdf({ title, headers, rows, filename })}><Icon name="pdf" size={18} /></button>
  <button class="icon-button" type="button" aria-label="Exportar tabla en Excel" title="Exportar Excel" onclick={() => exportTableExcel({ title, headers, rows, filename })}><Icon name="excel" size={18} /></button>
</div>

<style>
  .table-tools { display: inline-flex; align-items: center; gap: .15rem; }
  .table-tools .icon-button { width: 36px; height: 36px; }
</style>
